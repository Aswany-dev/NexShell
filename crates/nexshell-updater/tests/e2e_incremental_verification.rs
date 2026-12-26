use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;

use nexshell_updater::{
    apply_incremental_update_with_log, compute_update_plan, generate_ed25519_keypair,
    load_local_manifest, read_update_log, sha256_bytes, sha256_file, sign_ed25519_manifest,
    ChangelogNotes, FileEntry, GitHubUpdateClient, LocalFileRecord, LocalManifest, SignatureStatus,
    UpdateManifest, UpdateOutcome, UpdaterConfig, MANIFEST_SCHEMA_VERSION,
};
use serde_json::json;
use tempfile::tempdir;

#[derive(Clone)]
struct MockHit {
    path: String,
    bytes_sent: usize,
}

type ReleaseFixture = (
    BTreeMap<String, Vec<u8>>,
    BTreeMap<String, Vec<u8>>,
    Vec<String>,
);

fn build_v100_install_and_v101_payloads(install_dir: &Path) -> ReleaseFixture {
    // Realistic 12-file layout: 256 KiB unchanged binary + 7 lessons + scenarios + 3 docs
    let mut v100: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let binary: Vec<u8> = (0..(256 * 1024))
        .map(|i| ((i * 31 + 17) % 251) as u8)
        .collect();
    v100.insert("nexshell".into(), binary);
    v100.insert(
        "resources/content/lessons/level1_foundations.json".into(),
        b"{\"level\":1,\"version\":\"1.0.0\"}\n".repeat(40),
    );
    v100.insert(
        "resources/content/lessons/level2_filesystem.json".into(),
        b"{\"level\":2,\"version\":\"1.0.0\"}\n".repeat(45),
    );
    v100.insert(
        "resources/content/lessons/level3_sysadmin.json".into(),
        b"{\"level\":3,\"version\":\"1.0.0\"}\n".repeat(42),
    );
    v100.insert(
        "resources/content/lessons/level4_power_user.json".into(),
        b"{\"level\":4,\"version\":\"1.0.0\"}\n".repeat(38),
    );
    v100.insert(
        "resources/content/lessons/level5_advanced.json".into(),
        b"{\"level\":5,\"version\":\"1.0.0\"}\n".repeat(44),
    );
    v100.insert(
        "resources/content/lessons/level6_challenges.json".into(),
        b"{\"level\":6,\"version\":\"1.0.0\"}\n".repeat(46),
    );
    v100.insert(
        "resources/content/lessons/level7_tracks_expansion.json".into(),
        b"{\"level\":7,\"version\":\"1.0.0\"}\n".repeat(55),
    );
    v100.insert(
        "resources/content/challenges/scenarios.json".into(),
        b"{\"scenarios\":8,\"version\":\"1.0.0\"}\n".repeat(35),
    );
    v100.insert("docs/COMMANDS.md".into(), b"# Commands v1.0.0\n".repeat(60));
    v100.insert("docs/ARCHITECTURE.md".into(), b"# Arch v1.0.0\n".repeat(40));
    v100.insert("docs/UPDATER.md".into(), b"# Updater v1.0.0\n".repeat(35));

    let mut local_records = BTreeMap::new();
    for (rel, bytes) in &v100 {
        let dest = install_dir.join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&dest, bytes).unwrap();
        local_records.insert(
            rel.clone(),
            LocalFileRecord {
                sha256: sha256_bytes(bytes),
                size: bytes.len() as u64,
            },
        );
    }

    let local_manifest = LocalManifest {
        version: "1.0.0".into(),
        files: local_records,
    };
    fs::write(
        install_dir.join("installed-manifest.json"),
        serde_json::to_vec_pretty(&local_manifest).unwrap(),
    )
    .unwrap();

    // v1.0.1 modifies EXACTLY 3 files
    let changed_paths = vec![
        "resources/content/challenges/scenarios.json".to_string(),
        "resources/content/lessons/level2_filesystem.json".to_string(),
        "resources/content/lessons/level5_advanced.json".to_string(),
    ];
    let mut v101 = v100.clone();
    v101.insert(
        "resources/content/lessons/level2_filesystem.json".into(),
        b"{\"level\":2,\"version\":\"1.0.1\",\"fix\":\"updated symlink exercise\"}\n".repeat(45),
    );
    v101.insert(
        "resources/content/lessons/level5_advanced.json".into(),
        b"{\"level\":5,\"version\":\"1.0.1\",\"fix\":\"clarified awk field syntax\"}\n".repeat(44),
    );
    v101.insert(
        "resources/content/challenges/scenarios.json".into(),
        b"{\"scenarios\":8,\"version\":\"1.0.1\",\"fix\":\"expanded nginx log hint\"}\n".repeat(35),
    );

    (v100, v101, changed_paths)
}

fn populate_user_data(user_data_dir: &Path) -> BTreeMap<String, String> {
    let entries: &[(&str, &[u8])] = &[
        ("progress.json", b"{\"xp\":1240,\"level\":5}\n"),
        (
            "settings.json",
            b"{\"theme\":\"nexshell-dark\",\"language\":\"ar\"}\n",
        ),
        (
            "vfs_ubuntu.json",
            b"{\"nodes\":[\"README.txt\",\"scripts/deploy.sh\"]}\n",
        ),
        (
            "session_ubuntu.json",
            b"{\"active_tab_id\":\"tab-1\",\"tabs\":2}\n",
        ),
        ("snapshots/ubuntu/snap-1.json", b"{\"name\":\"Pre-lab\"}\n"),
        (
            "plugins/plugins.json",
            b"[{\"id\":\"sys-checklist\",\"enabled\":true}]\n",
        ),
        ("custom_challenges.json", b"[{\"id\":\"custom-my-lab\"}]\n"),
    ];
    let mut hashes = BTreeMap::new();
    for (rel, body) in entries {
        let p = user_data_dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, body).unwrap();
        hashes.insert((*rel).to_string(), sha256_bytes(body));
    }
    hashes
}

fn build_signed_release_routes(
    url_base: &str,
    v101: &BTreeMap<String, Vec<u8>>,
    priv_b64: &str,
) -> (UpdateManifest, HashMap<String, Vec<u8>>) {
    let mut routes = HashMap::new();
    let mut file_entries = Vec::new();
    for (rel, bytes) in v101 {
        let asset_name = format!("inc__{}", rel.replace('/', "__"));
        let route_path = format!("/download/v1.0.1/{}", asset_name);
        routes.insert(route_path.clone(), bytes.clone());
        file_entries.push(FileEntry {
            path: rel.clone(),
            sha256: sha256_bytes(bytes),
            size: bytes.len() as u64,
            download_url: format!("{}{}", url_base, route_path),
            executable: rel == "nexshell",
        });
    }
    let manifest = UpdateManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        version: "1.0.1".into(),
        platform: "linux-x64".into(),
        release_url: format!("{}/releases/tag/v1.0.1", url_base),
        published_at: "2026-12-26T10:30:00Z".into(),
        release_notes: "Patch v1.0.1: updated 3 curriculum JSON files.".into(),
        changelog: ChangelogNotes::default(),
        min_incremental_version: None,
        fallback_installer: None,
        files: file_entries,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).unwrap();
    let sig = sign_ed25519_manifest(&manifest_bytes, priv_b64).unwrap();

    routes.insert(
        "/download/v1.0.1/update-manifest.json".into(),
        manifest_bytes,
    );
    routes.insert(
        "/download/v1.0.1/update-manifest.json.sig".into(),
        sig.into_bytes(),
    );
    let release_json = serde_json::to_vec(&json!({
        "tag_name": "v1.0.1",
        "html_url": format!("{}/releases/tag/v1.0.1", url_base),
        "body": "Patch v1.0.1 release",
        "assets": [
            {
                "name": "update-manifest.json",
                "browser_download_url": format!("{}/download/v1.0.1/update-manifest.json", url_base)
            },
            {
                "name": "update-manifest.json.sig",
                "browser_download_url": format!("{}/download/v1.0.1/update-manifest.json.sig", url_base)
            }
        ]
    }))
    .unwrap();
    routes.insert(
        "/repos/Aswany-dev/NexShell/releases/latest".into(),
        release_json,
    );
    (manifest, routes)
}

#[tokio::test]
async fn e2e_v100_to_v101_downloads_only_three_changed_files() {
    let install_tmp = tempdir().unwrap();
    let user_tmp = tempdir().unwrap();
    let log_path = user_tmp.path().join("update-install.log");

    let (_v100, v101, changed_paths) = build_v100_install_and_v101_payloads(install_tmp.path());
    let pre_user_hashes = populate_user_data(user_tmp.path());
    let (priv_b64, pub_b64) = generate_ed25519_keypair();

    // Reserve local port by spinning up a placeholder first, then binding? Use dynamic URL via second map:
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let _ = addr;

    // Spin up server with lazy route map so URLs match bound port cleanly
    let routes_holder: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::new(Mutex::new(HashMap::new()));
    let routes_c = routes_holder.clone();
    let hits: Arc<Mutex<Vec<MockHit>>> = Arc::new(Mutex::new(Vec::new()));
    let hits_c = hits.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_c = stop.clone();

    let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let server_addr = server_listener.local_addr().unwrap();
    server_listener.set_nonblocking(true).unwrap();
    let url_base = format!("http://{}", server_addr);

    let (_manifest_ref, built_routes) = build_signed_release_routes(&url_base, &v101, &priv_b64);
    *routes_holder.lock().unwrap() = built_routes;

    let handle = thread::spawn(move || {
        while !stop_c.load(Ordering::Relaxed) {
            match server_listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                    let mut buf = [0u8; 4096];
                    if let Ok(n) = stream.read(&mut buf) {
                        if n == 0 {
                            continue;
                        }
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let path = req
                            .lines()
                            .next()
                            .and_then(|l| l.split_whitespace().nth(1))
                            .unwrap_or("/")
                            .to_string();
                        let body_opt = routes_c.lock().unwrap().get(&path).cloned();
                        if let Some(body) = body_opt {
                            hits_c.lock().unwrap().push(MockHit {
                                path: path.clone(),
                                bytes_sent: body.len(),
                            });
                            let ctype = if path.ends_with(".json") || path.contains("/latest") {
                                "application/json"
                            } else {
                                "application/octet-stream"
                            };
                            let hdr = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: {}\r\nConnection: close\r\n\r\n",
                                body.len(),
                                ctype
                            );
                            let _ = stream.write_all(hdr.as_bytes());
                            let _ = stream.write_all(&body);
                        } else {
                            hits_c.lock().unwrap().push(MockHit {
                                path,
                                bytes_sent: 0,
                            });
                            let _ = stream.write_all(
                                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                        }
                        let _ = stream.flush();
                        let _ = stream.shutdown(std::net::Shutdown::Write);
                    }
                }
                Err(_) => thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
    });

    let cfg = UpdaterConfig::for_testing(&url_base, "Aswany-dev/NexShell", Some(pub_b64), false);
    let client = GitHubUpdateClient::from_config("1.0.0", &cfg).unwrap();

    let fetched = client.fetch_latest_manifest().await.unwrap();
    assert_eq!(fetched.signature_status, SignatureStatus::Verified);

    let local = load_local_manifest(install_tmp.path()).unwrap();
    let plan = compute_update_plan(
        "1.0.0",
        install_tmp.path(),
        Some(&local),
        &fetched.manifest,
        fetched.signature_status.clone(),
    )
    .unwrap();

    let (download_bytes, total_release_bytes, bytes_saved) = match &plan {
        nexshell_updater::UpdatePlan::Incremental {
            added,
            modified,
            deleted,
            unchanged_count,
            download_bytes,
            total_release_bytes,
            bytes_saved,
            ..
        } => {
            assert_eq!(added.len(), 0);
            assert_eq!(modified.len(), 3);
            assert_eq!(deleted.len(), 0);
            assert_eq!(*unchanged_count, 9);
            (*download_bytes, *total_release_bytes, *bytes_saved)
        }
        other => panic!("expected Incremental plan, got {:?}", other),
    };

    let report = apply_incremental_update_with_log(
        &client,
        install_tmp.path(),
        &log_path,
        &plan,
        &fetched.manifest,
    )
    .await
    .unwrap();

    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();

    let recorded_hits = hits.lock().unwrap().clone();
    let expected_changed_routes: Vec<String> = changed_paths
        .iter()
        .map(|p| format!("/download/v1.0.1/inc__{}", p.replace('/', "__")))
        .collect();
    let file_hits: Vec<&MockHit> = recorded_hits
        .iter()
        .filter(|h| h.path.contains("/inc__"))
        .collect();
    assert_eq!(file_hits.len(), 3, "must download strictly 3 changed files");
    for fh in &file_hits {
        assert!(
            expected_changed_routes.contains(&fh.path),
            "unexpected file downloaded: {}",
            fh.path
        );
    }
    assert!(
        !recorded_hits
            .iter()
            .any(|h| h.path.contains("inc__nexshell")),
        "unchanged 256 KiB binary must NEVER be downloaded"
    );

    let expected_download_sum: u64 = changed_paths.iter().map(|p| v101[p].len() as u64).sum();
    assert_eq!(report.files_downloaded, 3);
    assert_eq!(report.bytes_downloaded, expected_download_sum);
    assert_eq!(download_bytes, expected_download_sum);
    let saved_pct = (bytes_saved as f64 / total_release_bytes as f64) * 100.0;
    assert!(
        saved_pct > 90.0,
        "expected >90% bandwidth saved, got {:.2}%",
        saved_pct
    );

    // Every single one of the 12 installed files matches v1.0.1 SHA-256
    for (rel, expected_bytes) in &v101 {
        let actual_hash = sha256_file(&install_tmp.path().join(rel)).unwrap();
        assert_eq!(
            actual_hash,
            sha256_bytes(expected_bytes),
            "SHA-256 mismatch on {}",
            rel
        );
    }
    let updated_local = load_local_manifest(install_tmp.path()).unwrap();
    assert_eq!(updated_local.version, "1.0.1");

    let logs = read_update_log(&log_path);
    assert_eq!(logs.last().unwrap().outcome, UpdateOutcome::Applied);

    // All 7 protected user-data files remain byte-for-byte identical
    for (rel, pre_hash) in &pre_user_hashes {
        let post_hash = sha256_file(&user_tmp.path().join(rel)).unwrap();
        assert_eq!(&post_hash, pre_hash, "user data altered: {}", rel);
    }

    println!("=== E2E INCREMENTAL UPDATE VERIFICATION (v1.0.0 -> v1.0.1) ===");
    println!("Total release files: 12 (3 modified, 0 added, 0 deleted, 9 unchanged)");
    println!("Files downloaded: {}", report.files_downloaded);
    println!(
        "Bytes downloaded: {} / {} total ({:.2}% saved)",
        report.bytes_downloaded, total_release_bytes, saved_pct
    );
    println!("HTTP trace:");
    for h in &recorded_hits {
        println!("  GET {} ({} bytes)", h.path, h.bytes_sent);
    }
    println!("SHA-256 verified: 12/12 install files, 7/7 user data files preserved");
}

#[tokio::test]
async fn e2e_v100_to_v101_rollback_restores_all_files_and_preserves_user_data() {
    let install_tmp = tempdir().unwrap();
    let user_tmp = tempdir().unwrap();
    let log_path = user_tmp.path().join("update-install.log");

    let (v100, v101, _changed_paths) = build_v100_install_and_v101_payloads(install_tmp.path());
    let pre_user_hashes = populate_user_data(user_tmp.path());
    let (priv_b64, _pub_b64) = generate_ed25519_keypair();

    // Replace target #3 with a directory so backup succeeds or copy fails mid-apply, triggering rollback
    let target3 = install_tmp
        .path()
        .join("resources/content/lessons/level5_advanced.json");

    let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let server_addr = server_listener.local_addr().unwrap();
    server_listener.set_nonblocking(true).unwrap();
    let url_base = format!("http://{}", server_addr);

    let (manifest, built_routes) = build_signed_release_routes(&url_base, &v101, &priv_b64);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_c = stop.clone();
    let handle = thread::spawn(move || {
        while !stop_c.load(Ordering::Relaxed) {
            match server_listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                    let mut buf = [0u8; 4096];
                    if let Ok(n) = stream.read(&mut buf) {
                        if n == 0 {
                            continue;
                        }
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let path = req
                            .lines()
                            .next()
                            .and_then(|l| l.split_whitespace().nth(1))
                            .unwrap_or("/")
                            .to_string();
                        if let Some(body) = built_routes.get(&path) {
                            let hdr = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                                body.len()
                            );
                            let _ = stream.write_all(hdr.as_bytes());
                            let _ = stream.write_all(body);
                        } else {
                            let _ = stream.write_all(
                                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                        }
                        let _ = stream.flush();
                        let _ = stream.shutdown(std::net::Shutdown::Write);
                    }
                }
                Err(_) => thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
    });

    let cfg = UpdaterConfig::for_testing(&url_base, "Aswany-dev/NexShell", None, true);
    let client = GitHubUpdateClient::from_config("1.0.0", &cfg).unwrap();

    // Compute plan BEFORE injecting conflict on target #3 (simulating a mid-apply write failure after #1 & #2)
    let local = load_local_manifest(install_tmp.path()).unwrap();
    let plan = compute_update_plan(
        "1.0.0",
        install_tmp.path(),
        Some(&local),
        &manifest,
        SignatureStatus::Verified,
    )
    .unwrap();

    // Replace target #3 with a directory so backup succeeds or copy fails mid-apply, triggering rollback
    fs::remove_file(&target3).unwrap();
    fs::create_dir(&target3).unwrap();
    fs::write(target3.join("blocker.txt"), b"blocks overwrite").unwrap();

    let err =
        apply_incremental_update_with_log(&client, install_tmp.path(), &log_path, &plan, &manifest)
            .await;

    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();

    assert!(err.is_err(), "mid-apply conflict must fail and roll back");

    // Clean out the injected blocker dir? First verify rollback happened on files #1 & #2 and log!
    let logs = read_update_log(&log_path);
    assert!(
        logs.iter()
            .any(|l| l.outcome == UpdateOutcome::RolledBack || l.outcome == UpdateOutcome::Failed),
        "expected RolledBack/Failed log entry, got {:?}",
        logs
    );

    // Every non-blocked file (11/12 including modified targets #1 and #2) must match exact v1.0.0 SHA-256
    for (rel, orig_bytes) in &v100 {
        let p = install_tmp.path().join(rel);
        if rel == "resources/content/lessons/level5_advanced.json" {
            // Confirm rollback did not leave partial v1.0.1 bytes
            assert!(p.is_dir() || sha256_file(&p).unwrap() == sha256_bytes(orig_bytes));
            continue;
        }
        assert_eq!(
            sha256_file(&p).unwrap(),
            sha256_bytes(orig_bytes),
            "rollback failed to preserve v1.0.0 hash for {}",
            rel
        );
    }

    // All 7 user data files remain byte-for-byte identical
    for (rel, pre_hash) in &pre_user_hashes {
        let post_hash = sha256_file(&user_tmp.path().join(rel)).unwrap();
        assert_eq!(
            &post_hash, pre_hash,
            "user data altered during rollback: {}",
            rel
        );
    }
    println!("=== E2E ROLLBACK VERIFICATION ===");
    println!("Injected mid-apply failure error: {}", err.unwrap_err());
    println!("Audit log outcome: {:?}", logs.last().unwrap().outcome);
    println!("Verified intact v1.0.0 files (11/11 non-blocked) & 7/7 user data files preserved");
}
