use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;

use nexshell_updater::apply::reject_unexpected_staged_files;
use nexshell_updater::{
    apply_incremental_update_with_log, compute_update_plan, embedded_public_key_b64,
    generate_ed25519_keypair, load_local_manifest, read_update_log, sha256_bytes,
    sign_ed25519_manifest, validate_relative_path, ChangelogNotes, FileEntry, GitHubUpdateClient,
    LocalFileRecord, LocalManifest, SignatureStatus, UpdateError, UpdateManifest, UpdateOutcome,
    UpdatePlan, UpdaterConfig, MANIFEST_SCHEMA_VERSION,
};
use tempfile::tempdir;

#[derive(Clone)]
enum MockResp {
    Ok(Vec<u8>),
    Truncated {
        declared_len: usize,
        actual: Vec<u8>,
    },
    NotFound,
}

type MockServer = (
    String,
    Arc<Mutex<Vec<String>>>,
    Arc<AtomicBool>,
    thread::JoinHandle<()>,
);

fn spawn_mock_server(routes: HashMap<String, MockResp>) -> MockServer {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();

    let hits = Arc::new(Mutex::new(Vec::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let hits_c = hits.clone();
    let stop_c = stop.clone();

    let handle = thread::spawn(move || {
        while !stop_c.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    // Explicit blocking mode for Windows Winsock compatibility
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
                        hits_c.lock().unwrap().push(path.clone());
                        match routes.get(&path) {
                            Some(MockResp::Ok(body)) => {
                                let hdr = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                                    body.len()
                                );
                                let _ = stream.write_all(hdr.as_bytes());
                                let _ = stream.write_all(body);
                            }
                            Some(MockResp::Truncated {
                                declared_len,
                                actual,
                            }) => {
                                let hdr = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                                    declared_len
                                );
                                let _ = stream.write_all(hdr.as_bytes());
                                let _ = stream.write_all(actual);
                            }
                            Some(MockResp::NotFound) | None => {
                                let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                            }
                        }
                        let _ = stream.flush();
                        let _ = stream.shutdown(std::net::Shutdown::Write);
                    }
                }
                Err(_) => thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
    });

    (format!("http://{}", addr), hits, stop, handle)
}

fn make_manifest(
    version: &str,
    url_base: &str,
    files: Vec<FileEntry>,
    min_incremental_version: Option<&str>,
) -> UpdateManifest {
    UpdateManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        version: version.into(),
        platform: "linux-x64".into(),
        release_url: format!("{}/release/{}", url_base, version),
        published_at: "2026-12-26T00:00:00Z".into(),
        release_notes: format!("Release {}", version),
        changelog: ChangelogNotes::default(),
        min_incremental_version: min_incremental_version.map(String::from),
        fallback_installer: None,
        files,
    }
}

#[test]
fn production_default_config_enforces_ed25519_and_https() {
    let cfg = UpdaterConfig::default();
    assert!(!cfg.allow_unsigned);
    assert!(cfg.require_https);
    assert_eq!(
        cfg.public_key_b64.as_deref(),
        Some(embedded_public_key_b64())
    );
    assert!(!embedded_public_key_b64().is_empty());
}

#[test]
fn path_traversal_reserved_and_user_data_paths_are_blocked() {
    assert!(validate_relative_path("resources/content/level1.json").is_ok());
    assert!(validate_relative_path("../evil.exe").is_err());
    assert!(validate_relative_path("a/../../b").is_err());
    assert!(validate_relative_path("/etc/passwd").is_err());
    assert!(validate_relative_path("C:/Windows/System32/x.dll").is_err());
    assert!(validate_relative_path("a\\b.txt").is_err());
    assert!(validate_relative_path("foo\0bar").is_err());
    assert!(validate_relative_path("foo\nbar").is_err());
    assert!(validate_relative_path(".nexshell-update-staging/x").is_err());
    assert!(validate_relative_path(".nexshell-backup/x").is_err());
    assert!(validate_relative_path("installed-manifest.json").is_err());
    assert!(validate_relative_path("update-install.log").is_err());
    assert!(validate_relative_path("progress.json").is_err());
    assert!(validate_relative_path("data/settings.json").is_err());
    assert!(validate_relative_path("vfs_ubuntu.json").is_err());
    assert!(validate_relative_path("pkgs_arch.json").is_err());
    assert!(validate_relative_path("session_ubuntu.json").is_err());
    assert!(validate_relative_path("snapshots/ubuntu/snap.json").is_err());
    assert!(validate_relative_path("plugins/plugins.json").is_err());
    assert!(validate_relative_path("custom_challenges.json").is_err());
}

#[test]
fn duplicate_paths_and_unexpected_staging_files_are_rejected() {
    let dup = make_manifest(
        "1.0.1",
        "https://example.com",
        vec![
            FileEntry {
                path: "a.txt".into(),
                sha256: sha256_bytes(b"a"),
                size: 1,
                download_url: "https://example.com/a".into(),
                executable: false,
            },
            FileEntry {
                path: "a.txt".into(),
                sha256: sha256_bytes(b"b"),
                size: 1,
                download_url: "https://example.com/b".into(),
                executable: false,
            },
        ],
        None,
    );
    assert!(matches!(
        dup.validate(),
        Err(UpdateError::DuplicatePath { .. })
    ));

    let staging = tempdir().unwrap();
    fs::write(staging.path().join("allowed.txt"), b"ok").unwrap();
    fs::write(staging.path().join("rogue.sh"), b"evil").unwrap();
    let expected: BTreeSet<String> = ["allowed.txt".to_string()].into_iter().collect();
    assert!(matches!(
        reject_unexpected_staged_files(staging.path(), &expected),
        Err(UpdateError::UnexpectedFile { .. })
    ));
}

#[tokio::test]
async fn scenario_1_normal_signed_incremental_update_and_log() {
    let install_dir = tempdir().unwrap();
    let user_data_dir = tempdir().unwrap();
    let log_path = user_data_dir.path().join("update-install.log");
    let progress_path = user_data_dir.path().join("progress.json");
    fs::write(&progress_path, b"{\"xp\":999}").unwrap();

    let unchanged_bytes = b"BIG UNCHANGED CORE BINARY DATA".to_vec();
    let old_lesson = b"lesson v1".to_vec();
    let obsolete_bytes = b"remove me".to_vec();
    let new_lesson1 = b"lesson v2 updated".to_vec();
    let new_lesson2 = b"brand new lesson".to_vec();

    fs::create_dir_all(install_dir.path().join("content")).unwrap();
    fs::write(install_dir.path().join("core.bin"), &unchanged_bytes).unwrap();
    fs::write(install_dir.path().join("content/l1.json"), &old_lesson).unwrap();
    fs::write(install_dir.path().join("obsolete.txt"), &obsolete_bytes).unwrap();

    let mut local_files = BTreeMap::new();
    local_files.insert(
        "core.bin".into(),
        LocalFileRecord {
            sha256: sha256_bytes(&unchanged_bytes),
            size: unchanged_bytes.len() as u64,
        },
    );
    local_files.insert(
        "content/l1.json".into(),
        LocalFileRecord {
            sha256: sha256_bytes(&old_lesson),
            size: old_lesson.len() as u64,
        },
    );
    local_files.insert(
        "obsolete.txt".into(),
        LocalFileRecord {
            sha256: sha256_bytes(&obsolete_bytes),
            size: obsolete_bytes.len() as u64,
        },
    );
    let local_manifest = LocalManifest {
        version: "1.0.0".into(),
        files: local_files,
    };

    let (sk_b64, pk_b64) = generate_ed25519_keypair();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url_base = format!("http://{}", listener.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();

    let manifest = make_manifest(
        "1.1.0",
        &url_base,
        vec![
            FileEntry {
                path: "core.bin".into(),
                sha256: sha256_bytes(&unchanged_bytes),
                size: unchanged_bytes.len() as u64,
                download_url: format!("{}/assets/core.bin", url_base),
                executable: false,
            },
            FileEntry {
                path: "content/l1.json".into(),
                sha256: sha256_bytes(&new_lesson1),
                size: new_lesson1.len() as u64,
                download_url: format!("{}/assets/l1.json", url_base),
                executable: false,
            },
            FileEntry {
                path: "content/l2.json".into(),
                sha256: sha256_bytes(&new_lesson2),
                size: new_lesson2.len() as u64,
                download_url: format!("{}/assets/l2.json", url_base),
                executable: false,
            },
        ],
        None,
    );
    let manifest_bytes = serde_json::to_vec(&manifest).unwrap();
    let sig_b64 = sign_ed25519_manifest(&manifest_bytes, &sk_b64).unwrap();
    let release_json = serde_json::json!({
        "tag_name": "v1.1.0",
        "body": "Notes",
        "html_url": format!("{}/release", url_base),
        "assets": [
            { "name": "update-manifest.json", "browser_download_url": format!("{}/update-manifest.json", url_base) },
            { "name": "update-manifest.json.sig", "browser_download_url": format!("{}/update-manifest.json.sig", url_base) }
        ]
    });

    let mut routes: HashMap<String, Vec<u8>> = HashMap::new();
    routes.insert(
        "/repos/Aswany-dev/NexShell/releases/latest".into(),
        serde_json::to_vec(&release_json).unwrap(),
    );
    routes.insert("/update-manifest.json".into(), manifest_bytes);
    routes.insert("/update-manifest.json.sig".into(), sig_b64.into_bytes());
    routes.insert("/assets/core.bin".into(), unchanged_bytes);
    routes.insert("/assets/l1.json".into(), new_lesson1.clone());
    routes.insert("/assets/l2.json".into(), new_lesson2.clone());

    let hits = Arc::new(Mutex::new(Vec::<String>::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let (h2, s2) = (hits.clone(), stop.clone());
    let handle = thread::spawn(move || {
        while !s2.load(Ordering::Relaxed) {
            if let Ok((mut stream, _)) = listener.accept() {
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
                    h2.lock().unwrap().push(path.clone());
                    if let Some(body) = routes.get(&path) {
                        let hdr = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(hdr.as_bytes());
                        let _ = stream.write_all(body);
                    } else {
                        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                    let _ = stream.flush();
                    let _ = stream.shutdown(std::net::Shutdown::Write);
                }
            } else {
                thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    });

    let cfg = UpdaterConfig::for_testing(&url_base, "Aswany-dev/NexShell", Some(pk_b64), false);
    let client = GitHubUpdateClient::from_config("1.0.0", &cfg).unwrap();
    let fetched = client.fetch_latest_manifest().await.unwrap();
    assert_eq!(fetched.signature_status, SignatureStatus::Verified);

    let plan = compute_update_plan(
        "1.0.0",
        install_dir.path(),
        Some(&local_manifest),
        &fetched.manifest,
        fetched.signature_status,
    )
    .unwrap();
    let report = apply_incremental_update_with_log(
        &client,
        install_dir.path(),
        &log_path,
        &plan,
        &fetched.manifest,
    )
    .await
    .unwrap();

    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();

    let logged = hits.lock().unwrap();
    assert!(
        !logged.iter().any(|p| p == "/assets/core.bin"),
        "unchanged file re-downloaded!"
    );
    assert_eq!(report.files_downloaded, 2);
    assert_eq!(report.files_removed, 1);
    assert_eq!(
        fs::read(install_dir.path().join("content/l1.json")).unwrap(),
        new_lesson1
    );
    assert_eq!(
        fs::read(install_dir.path().join("content/l2.json")).unwrap(),
        new_lesson2
    );
    assert!(!install_dir.path().join("obsolete.txt").exists());
    assert_eq!(fs::read(&progress_path).unwrap(), b"{\"xp\":999}");

    let entries = read_update_log(&log_path);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].outcome, UpdateOutcome::Applied);
}

#[tokio::test]
async fn scenario_2_interrupted_truncated_download_is_rejected() {
    let install_dir = tempdir().unwrap();
    let log_path = install_dir.path().join("update-install.log");
    fs::write(install_dir.path().join("app.txt"), b"ORIGINAL").unwrap();

    let mut routes = HashMap::new();
    routes.insert(
        "/assets/app.txt".into(),
        MockResp::Truncated {
            declared_len: 100,
            actual: b"PART".to_vec(),
        },
    );
    let (url_base, _, stop, handle) = spawn_mock_server(routes);
    let expected = b"FULL_EXPECTED_CONTENT";
    let manifest = make_manifest(
        "1.0.1",
        &url_base,
        vec![FileEntry {
            path: "app.txt".into(),
            sha256: sha256_bytes(expected),
            size: expected.len() as u64,
            download_url: format!("{}/assets/app.txt", url_base),
            executable: false,
        }],
        None,
    );
    let plan = compute_update_plan(
        "1.0.0",
        install_dir.path(),
        None,
        &manifest,
        SignatureStatus::UnsignedNotConfigured,
    )
    .unwrap();
    let cfg = UpdaterConfig::for_testing(&url_base, "Aswany-dev/NexShell", None, true);
    let client = GitHubUpdateClient::from_config("1.0.0", &cfg).unwrap();
    let res =
        apply_incremental_update_with_log(&client, install_dir.path(), &log_path, &plan, &manifest)
            .await;
    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();

    assert!(res.is_err());
    assert_eq!(
        fs::read(install_dir.path().join("app.txt")).unwrap(),
        b"ORIGINAL"
    );
    assert!(!install_dir
        .path()
        .join(".nexshell-update-staging/1.0.1")
        .exists());
}

#[tokio::test]
async fn scenario_3_corrupted_file_size_and_same_len_hash_mismatch() {
    let install_dir = tempdir().unwrap();
    let log_path = install_dir.path().join("update-install.log");
    fs::write(install_dir.path().join("app.txt"), b"ORIGINAL").unwrap();

    let expected = b"AAAA";
    let mut routes = HashMap::new();
    routes.insert(
        "/assets/bad_hash.txt".into(),
        MockResp::Ok(b"BBBB".to_vec()),
    );
    routes.insert("/assets/bad_size.txt".into(), MockResp::Ok(b"BB".to_vec()));
    let (url_base, _, stop, handle) = spawn_mock_server(routes);
    let cfg = UpdaterConfig::for_testing(&url_base, "Aswany-dev/NexShell", None, true);
    let client = GitHubUpdateClient::from_config("1.0.0", &cfg).unwrap();

    // Same-length tampered file -> HashMismatch
    let m1 = make_manifest(
        "1.0.1",
        &url_base,
        vec![FileEntry {
            path: "app.txt".into(),
            sha256: sha256_bytes(expected),
            size: 4,
            download_url: format!("{}/assets/bad_hash.txt", url_base),
            executable: false,
        }],
        None,
    );
    let p1 = compute_update_plan(
        "1.0.0",
        install_dir.path(),
        None,
        &m1,
        SignatureStatus::UnsignedNotConfigured,
    )
    .unwrap();
    let e1 =
        apply_incremental_update_with_log(&client, install_dir.path(), &log_path, &p1, &m1).await;
    assert!(matches!(e1, Err(UpdateError::HashMismatch { .. })));

    // Wrong-length file -> SizeMismatch
    let m2 = make_manifest(
        "1.0.2",
        &url_base,
        vec![FileEntry {
            path: "app.txt".into(),
            sha256: sha256_bytes(expected),
            size: 4,
            download_url: format!("{}/assets/bad_size.txt", url_base),
            executable: false,
        }],
        None,
    );
    let p2 = compute_update_plan(
        "1.0.0",
        install_dir.path(),
        None,
        &m2,
        SignatureStatus::UnsignedNotConfigured,
    )
    .unwrap();
    let e2 =
        apply_incremental_update_with_log(&client, install_dir.path(), &log_path, &p2, &m2).await;
    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();

    assert!(matches!(e2, Err(UpdateError::SizeMismatch { .. })));
    assert_eq!(
        fs::read(install_dir.path().join("app.txt")).unwrap(),
        b"ORIGINAL"
    );
}

#[tokio::test]
async fn scenario_4_invalid_signature_missing_sig_and_https_enforcement() {
    let (sk_b64, pk_b64) = generate_ed25519_keypair();
    let (_, wrong_pk_b64) = generate_ed25519_keypair();

    let mut routes: HashMap<String, MockResp> = HashMap::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url_base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);

    let manifest = make_manifest("1.1.0", &url_base, vec![], None);
    let raw = serde_json::to_vec(&manifest).unwrap();
    let good_sig = sign_ed25519_manifest(&raw, &sk_b64).unwrap();
    let release_no_sig = serde_json::json!({
        "tag_name": "v1.1.0",
        "assets": [{ "name": "update-manifest.json", "browser_download_url": format!("{}/m.json", "PLACEHOLDER") }]
    });
    let _ = release_no_sig;

    // Spin up server serving unsigned release
    let (base, _, stop, handle) = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let b = format!("http://{}", l.local_addr().unwrap());
        l.set_nonblocking(true).unwrap();
        let rel = serde_json::json!({
            "tag_name": "v1.1.0",
            "assets": [{ "name": "update-manifest.json", "browser_download_url": format!("{}/m.json", b) }]
        });
        let rel_signed = serde_json::json!({
            "tag_name": "v1.1.0",
            "assets": [
                { "name": "update-manifest.json", "browser_download_url": format!("{}/m.json", b) },
                { "name": "update-manifest.json.sig", "browser_download_url": format!("{}/m.sig", b) }
            ]
        });
        routes.insert(
            "/repos/Aswany-dev/NexShell/releases/latest".into(),
            MockResp::Ok(serde_json::to_vec(&rel).unwrap()),
        );
        routes.insert(
            "/repos/Aswany-dev/Signed/releases/latest".into(),
            MockResp::Ok(serde_json::to_vec(&rel_signed).unwrap()),
        );
        routes.insert("/m.json".into(), MockResp::Ok(raw.clone()));
        routes.insert("/m.sig".into(), MockResp::Ok(good_sig.into_bytes()));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let sc = stop_flag.clone();
        let h = thread::spawn(move || {
            while !sc.load(Ordering::Relaxed) {
                if let Ok((mut stream, _)) = l.accept() {
                    let _ = stream.set_nonblocking(false);
                    let mut buf = [0u8; 4096];
                    if let Ok(n) = stream.read(&mut buf) {
                        if n == 0 {
                            continue;
                        }
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let path = req
                            .lines()
                            .next()
                            .and_then(|ln| ln.split_whitespace().nth(1))
                            .unwrap_or("/")
                            .to_string();
                        if let Some(MockResp::Ok(body)) = routes.get(&path) {
                            let hdr = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                            let _ = stream.write_all(hdr.as_bytes());
                            let _ = stream.write_all(body);
                        }
                        let _ = stream.flush();
                        let _ = stream.shutdown(std::net::Shutdown::Write);
                    }
                } else {
                    thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        });
        (b, Arc::new(Mutex::new(Vec::<String>::new())), stop_flag, h)
    };

    // Missing .sig rejected when allow_unsigned = false
    let c_unsigned = GitHubUpdateClient::from_config(
        "1.0.0",
        &UpdaterConfig::for_testing(&base, "Aswany-dev/NexShell", Some(pk_b64.clone()), false),
    )
    .unwrap();
    assert!(matches!(
        c_unsigned.fetch_latest_manifest().await,
        Err(UpdateError::InvalidSignature(_))
    ));

    // Wrong public key rejected
    let c_wrong_pk = GitHubUpdateClient::from_config(
        "1.0.0",
        &UpdaterConfig::for_testing(&base, "Aswany-dev/Signed", Some(wrong_pk_b64), false),
    )
    .unwrap();
    assert!(matches!(
        c_wrong_pk.fetch_latest_manifest().await,
        Err(UpdateError::InvalidSignature(_))
    ));

    // Apply rejects unsigned plan when client disallows unsigned
    let dir = tempdir().unwrap();
    let log_path = dir.path().join("update-install.log");
    let plan = compute_update_plan(
        "1.0.0",
        dir.path(),
        None,
        &manifest,
        SignatureStatus::UnsignedNotConfigured,
    )
    .unwrap();
    assert!(matches!(
        apply_incremental_update_with_log(&c_unsigned, dir.path(), &log_path, &plan, &manifest)
            .await,
        Err(UpdateError::InvalidSignature(_))
    ));
    assert_eq!(
        read_update_log(&log_path)[0].outcome,
        UpdateOutcome::Rejected
    );

    // Production require_https rejects http://
    let c_prod = GitHubUpdateClient::from_config(
        "1.0.0",
        &UpdaterConfig {
            api_base: base.clone(),
            ..UpdaterConfig::default()
        },
    )
    .unwrap();
    assert!(matches!(
        c_prod.fetch_latest_manifest().await,
        Err(UpdateError::UnsafeUrl { .. })
    ));

    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();
}

#[tokio::test]
async fn scenario_5_missing_remote_file_404() {
    let install_dir = tempdir().unwrap();
    let log_path = install_dir.path().join("update-install.log");
    let mut routes = HashMap::new();
    routes.insert("/assets/missing.txt".into(), MockResp::NotFound);
    let (url_base, _, stop, handle) = spawn_mock_server(routes);
    let manifest = make_manifest(
        "1.0.1",
        &url_base,
        vec![FileEntry {
            path: "missing.txt".into(),
            sha256: sha256_bytes(b"abc"),
            size: 3,
            download_url: format!("{}/assets/missing.txt", url_base),
            executable: false,
        }],
        None,
    );
    let plan = compute_update_plan(
        "1.0.0",
        install_dir.path(),
        None,
        &manifest,
        SignatureStatus::UnsignedNotConfigured,
    )
    .unwrap();
    let client = GitHubUpdateClient::from_config(
        "1.0.0",
        &UpdaterConfig::for_testing(&url_base, "Aswany-dev/NexShell", None, true),
    )
    .unwrap();
    let res =
        apply_incremental_update_with_log(&client, install_dir.path(), &log_path, &plan, &manifest)
            .await;
    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();

    assert!(matches!(res, Err(UpdateError::Network(_))));
    assert!(!install_dir.path().join("missing.txt").exists());
    assert_eq!(read_update_log(&log_path)[0].outcome, UpdateOutcome::Failed);
}

#[tokio::test]
async fn scenario_6_and_7_failed_install_triggers_full_rollback_including_executable_swap() {
    let install_dir = tempdir().unwrap();
    let log_path = install_dir.path().join("update-install.log");
    let orig_exe = b"OLD_BINARY".to_vec();
    let new_exe = b"NEW_BINARY".to_vec();
    let blocked_payload = b"NEW_BLOCKED".to_vec();

    fs::write(install_dir.path().join("nexshell"), &orig_exe).unwrap();
    // Pre-create blocked/file.txt as a directory so fs::copy fails AFTER exe rename-swap
    fs::create_dir_all(install_dir.path().join("blocked").join("file.txt")).unwrap();

    let mut routes = HashMap::new();
    routes.insert("/assets/nexshell".into(), MockResp::Ok(new_exe.clone()));
    routes.insert(
        "/assets/blocked.txt".into(),
        MockResp::Ok(blocked_payload.clone()),
    );
    let (url_base, _, stop, handle) = spawn_mock_server(routes);

    let manifest = make_manifest(
        "1.0.1",
        &url_base,
        vec![
            FileEntry {
                path: "nexshell".into(),
                sha256: sha256_bytes(&new_exe),
                size: new_exe.len() as u64,
                download_url: format!("{}/assets/nexshell", url_base),
                executable: true,
            },
            FileEntry {
                path: "blocked/file.txt".into(),
                sha256: sha256_bytes(&blocked_payload),
                size: blocked_payload.len() as u64,
                download_url: format!("{}/assets/blocked.txt", url_base),
                executable: false,
            },
        ],
        None,
    );
    let plan = UpdatePlan::Incremental {
        from_version: "1.0.0".into(),
        to_version: "1.0.1".into(),
        release_url: url_base.clone(),
        release_notes: "Rollback test".into(),
        changelog: ChangelogNotes::default(),
        signature_status: SignatureStatus::UnsignedNotConfigured,
        added: vec![manifest.files[1].clone()],
        modified: vec![manifest.files[0].clone()],
        deleted: vec![],
        unchanged_count: 0,
        download_bytes: (new_exe.len() + blocked_payload.len()) as u64,
        total_release_bytes: (new_exe.len() + blocked_payload.len()) as u64,
        bytes_saved: 0,
    };

    let client = GitHubUpdateClient::from_config(
        "1.0.0",
        &UpdaterConfig::for_testing(&url_base, "Aswany-dev/NexShell", None, true),
    )
    .unwrap();
    let res =
        apply_incremental_update_with_log(&client, install_dir.path(), &log_path, &plan, &manifest)
            .await;
    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();

    assert!(res.is_err());
    assert_eq!(
        fs::read(install_dir.path().join("nexshell")).unwrap(),
        orig_exe
    );
    assert!(!install_dir.path().join("nexshell.nexshell-old").exists());
    assert!(load_local_manifest(install_dir.path()).is_none());
    assert_eq!(
        read_update_log(&log_path)[0].outcome,
        UpdateOutcome::RolledBack
    );
}

#[tokio::test]
async fn scenario_8_multi_version_sequential_updates_and_fallback() {
    let install_dir = tempdir().unwrap();
    let log_path = install_dir.path().join("update-install.log");

    let v1_core = b"CORE_STABLE".to_vec();
    let v1_doc = b"DOC_V1".to_vec();
    let v2_doc = b"DOC_V2".to_vec();
    let v3_extra = b"EXTRA_V3".to_vec();

    fs::write(install_dir.path().join("core.bin"), &v1_core).unwrap();
    fs::write(install_dir.path().join("doc.txt"), &v1_doc).unwrap();

    let mut routes = HashMap::new();
    routes.insert("/core.bin".into(), MockResp::Ok(v1_core.clone()));
    routes.insert("/doc_v2.txt".into(), MockResp::Ok(v2_doc.clone()));
    routes.insert("/extra_v3.txt".into(), MockResp::Ok(v3_extra.clone()));
    let (url_base, hits, stop, handle) = spawn_mock_server(routes);
    let client = GitHubUpdateClient::from_config(
        "1.0.0",
        &UpdaterConfig::for_testing(&url_base, "Aswany-dev/NexShell", None, true),
    )
    .unwrap();

    // v1.0.0 -> v1.0.1 (updates doc.txt only)
    let m101 = make_manifest(
        "1.0.1",
        &url_base,
        vec![
            FileEntry {
                path: "core.bin".into(),
                sha256: sha256_bytes(&v1_core),
                size: v1_core.len() as u64,
                download_url: format!("{}/core.bin", url_base),
                executable: false,
            },
            FileEntry {
                path: "doc.txt".into(),
                sha256: sha256_bytes(&v2_doc),
                size: v2_doc.len() as u64,
                download_url: format!("{}/doc_v2.txt", url_base),
                executable: false,
            },
        ],
        None,
    );
    let p101 = compute_update_plan(
        "1.0.0",
        install_dir.path(),
        None,
        &m101,
        SignatureStatus::Verified,
    )
    .unwrap();
    let r101 =
        apply_incremental_update_with_log(&client, install_dir.path(), &log_path, &p101, &m101)
            .await
            .unwrap();
    assert_eq!(r101.files_downloaded, 1);

    // v1.0.1 -> v1.1.0 (adds extra.txt only)
    let local_101 = load_local_manifest(install_dir.path()).unwrap();
    let m110 = make_manifest(
        "1.1.0",
        &url_base,
        vec![
            FileEntry {
                path: "core.bin".into(),
                sha256: sha256_bytes(&v1_core),
                size: v1_core.len() as u64,
                download_url: format!("{}/core.bin", url_base),
                executable: false,
            },
            FileEntry {
                path: "doc.txt".into(),
                sha256: sha256_bytes(&v2_doc),
                size: v2_doc.len() as u64,
                download_url: format!("{}/doc_v2.txt", url_base),
                executable: false,
            },
            FileEntry {
                path: "extra.txt".into(),
                sha256: sha256_bytes(&v3_extra),
                size: v3_extra.len() as u64,
                download_url: format!("{}/extra_v3.txt", url_base),
                executable: false,
            },
        ],
        None,
    );
    let p110 = compute_update_plan(
        "1.0.1",
        install_dir.path(),
        Some(&local_101),
        &m110,
        SignatureStatus::Verified,
    )
    .unwrap();
    let r110 =
        apply_incremental_update_with_log(&client, install_dir.path(), &log_path, &p110, &m110)
            .await
            .unwrap();
    assert_eq!(r110.files_downloaded, 1);

    // v1.1.0 -> v2.0.0 requires full fallback installer when min_incremental_version = 1.5.0
    let m200 = make_manifest("2.0.0", &url_base, vec![], Some("1.5.0"));
    let p200 = compute_update_plan(
        "1.1.0",
        install_dir.path(),
        Some(&local_101),
        &m200,
        SignatureStatus::Verified,
    )
    .unwrap();
    assert!(matches!(p200, UpdatePlan::FullFallbackRequired { .. }));

    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();

    assert!(!hits.lock().unwrap().iter().any(|p| p == "/core.bin"));
    assert_eq!(read_update_log(&log_path).len(), 2);
}
