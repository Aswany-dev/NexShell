use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use ed25519_dalek::SigningKey;
use nexshell_updater::{
    apply_incremental_update, compute_update_plan, sha256_bytes, sign_ed25519_manifest,
    validate_relative_path, ChangelogNotes, FileEntry, GitHubUpdateClient, LocalFileRecord,
    LocalManifest, SignatureStatus, UpdateManifest, UpdatePlan, MANIFEST_SCHEMA_VERSION,
};
use tempfile::tempdir;

fn spawn_mock_server(
    routes: HashMap<String, Vec<u8>>,
) -> (String, Arc<Mutex<Vec<String>>>, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();

    let hits = Arc::new(Mutex::new(Vec::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let hits_c = hits.clone();
    let stop_c = stop.clone();

    thread::spawn(move || {
        while !stop_c.load(Ordering::Relaxed) {
            match listener.accept() {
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
                        hits_c.lock().unwrap().push(path.clone());
                        if let Some(body) = routes.get(&path) {
                            let hdr = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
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
                }
                Err(_) => thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
    });

    (format!("http://{}", addr), hits, stop)
}

#[test]
fn path_traversal_validation_blocks_unsafe_paths() {
    assert!(validate_relative_path("resources/content/level1.json").is_ok());
    assert!(validate_relative_path("../evil.exe").is_err());
    assert!(validate_relative_path("a/../../b").is_err());
    assert!(validate_relative_path("/etc/passwd").is_err());
    assert!(validate_relative_path("C:/Windows/System32/x.dll").is_err());
    assert!(validate_relative_path("a\\b.txt").is_err());
    assert!(validate_relative_path("foo\0bar").is_err());
}

#[tokio::test]
async fn incremental_update_skips_unchanged_and_preserves_user_data() {
    let install_dir = tempdir().unwrap();
    let user_data_dir = tempdir().unwrap();

    // User data MUST remain untouched
    let progress_path = user_data_dir.path().join("progress.json");
    fs::write(&progress_path, b"{\"xp\":999}").unwrap();

    // Initial v1.0.0 install
    let unchanged_bytes = b"BIG UNCHANGED CORE BINARY DATA".to_vec();
    let old_lesson = b"lesson v1".to_vec();
    let obsolete_bytes = b"remove me".to_vec();

    fs::create_dir_all(install_dir.path().join("content")).unwrap();
    fs::write(install_dir.path().join("core.bin"), &unchanged_bytes).unwrap();
    fs::write(install_dir.path().join("content/l1.json"), &old_lesson).unwrap();
    fs::write(install_dir.path().join("obsolete.txt"), &obsolete_bytes).unwrap();

    let mut local_files = std::collections::BTreeMap::new();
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

    // Remote v1.1.0 changes l1.json, adds l2.json, removes obsolete.txt, keeps core.bin identical
    let new_lesson1 = b"lesson v2 updated".to_vec();
    let new_lesson2 = b"brand new lesson".to_vec();

    // Generate real Ed25519 keypair to test manifest signing
    let seed = [7u8; 32];
    let sk = SigningKey::from_bytes(&seed);
    let pk_b64 = BASE64.encode(sk.verifying_key().to_bytes());
    let sk_b64 = BASE64.encode(seed);

    let mut routes: HashMap<String, Vec<u8>> = HashMap::new();
    routes.insert("/assets/core.bin".into(), unchanged_bytes.clone());
    routes.insert("/assets/l1.json".into(), new_lesson1.clone());
    routes.insert("/assets/l2.json".into(), new_lesson2.clone());

    let (base_url, hits, stop) = spawn_mock_server(HashMap::new());
    stop.store(true, Ordering::Relaxed);
    drop(hits);

    // Start real server with manifest pointing at itself
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let url_base = format!("http://{}", addr);

    let manifest = UpdateManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        version: "1.1.0".into(),
        platform: "linux-x64".into(),
        release_url: format!("{}/release", url_base),
        published_at: "2026-12-25T12:00:00Z".into(),
        release_notes: "Incremental test release".into(),
        changelog: ChangelogNotes::default(),
        min_incremental_version: None,
        fallback_installer: None,
        files: vec![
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
    };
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

    routes.insert(
        "/repos/Aswany-dev/NexShell/releases/latest".into(),
        serde_json::to_vec(&release_json).unwrap(),
    );
    routes.insert("/update-manifest.json".into(), manifest_bytes);
    routes.insert("/update-manifest.json.sig".into(), sig_b64.into_bytes());

    listener.set_nonblocking(true).unwrap();
    let req_hits = Arc::new(Mutex::new(Vec::<String>::new()));
    let stop2 = Arc::new(AtomicBool::new(false));
    let h2 = req_hits.clone();
    let s2 = stop2.clone();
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
                        let hdr = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n", body.len());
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

    let _ = base_url;
    let client = GitHubUpdateClient::new(
        "1.0.0",
        &url_base,
        "Aswany-dev/NexShell",
        Some(pk_b64),
        false,
    )
    .unwrap();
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
    let report = apply_incremental_update(&client, install_dir.path(), &plan, &fetched.manifest)
        .await
        .unwrap();

    stop2.store(true, Ordering::Relaxed);
    let _ = handle.join();

    // Unchanged core.bin must NEVER be downloaded!
    let logged = req_hits.lock().unwrap();
    assert!(
        !logged.iter().any(|p| p == "/assets/core.bin"),
        "unchanged file was re-downloaded! hits: {:?}",
        *logged
    );
    assert!(logged.iter().any(|p| p == "/assets/l1.json"));
    assert!(logged.iter().any(|p| p == "/assets/l2.json"));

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
    // User data untouched
    assert_eq!(fs::read(&progress_path).unwrap(), b"{\"xp\":999}");
}

#[tokio::test]
async fn corrupted_download_is_rejected_without_touching_live_files() {
    let install_dir = tempdir().unwrap();
    fs::write(install_dir.path().join("app.txt"), b"ORIGINAL").unwrap();

    let mut routes = HashMap::new();
    routes.insert("/assets/app.txt".into(), b"CORRUPTED_BYTES".to_vec());
    let (url_base, _, stop) = spawn_mock_server(routes);

    let manifest = UpdateManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        version: "1.0.1".into(),
        platform: "linux-x64".into(),
        release_url: url_base.clone(),
        published_at: "2026-12-25T12:00:00Z".into(),
        release_notes: String::new(),
        changelog: ChangelogNotes::default(),
        min_incremental_version: None,
        fallback_installer: None,
        files: vec![FileEntry {
            path: "app.txt".into(),
            sha256: sha256_bytes(b"EXPECTED_DIFFERENT"),
            size: 18,
            download_url: format!("{}/assets/app.txt", url_base),
            executable: false,
        }],
    };
    let plan = compute_update_plan(
        "1.0.0",
        install_dir.path(),
        None,
        &manifest,
        SignatureStatus::UnsignedNotConfigured,
    )
    .unwrap();
    let client =
        GitHubUpdateClient::new("1.0.0", &url_base, "Aswany-dev/NexShell", None, true).unwrap();
    let err = apply_incremental_update(&client, install_dir.path(), &plan, &manifest).await;
    stop.store(true, Ordering::Relaxed);

    assert!(err.is_err());
    assert_eq!(
        fs::read(install_dir.path().join("app.txt")).unwrap(),
        b"ORIGINAL"
    );
}

#[test]
fn min_incremental_version_triggers_fallback_installer() {
    let dir = tempdir().unwrap();
    let manifest = UpdateManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        version: "2.0.0".into(),
        platform: "windows-x64".into(),
        release_url: "https://github.com/Aswany-dev/NexShell/releases/tag/v2.0.0".into(),
        published_at: "2027-01-01T00:00:00Z".into(),
        release_notes: "Major v2".into(),
        changelog: ChangelogNotes::default(),
        min_incremental_version: Some("1.5.0".into()),
        fallback_installer: None,
        files: vec![],
    };
    let plan = compute_update_plan(
        "1.0.0",
        dir.path(),
        None,
        &manifest,
        SignatureStatus::Verified,
    )
    .unwrap();
    assert!(matches!(plan, UpdatePlan::FullFallbackRequired { .. }));
}

#[tokio::test]
async fn rollback_restores_original_files_on_apply_error() {
    let install_dir = tempdir().unwrap();
    let orig_a = b"ORIGINAL_A".to_vec();
    let new_a = b"NEW_A".to_vec();
    let blocked_payload = b"NEW_BLOCKED".to_vec();

    fs::write(install_dir.path().join("a.txt"), &orig_a).unwrap();
    // Pre-create blocked/file.txt as a directory so fs::copy fails mid-apply AFTER a.txt is overwritten.
    fs::create_dir_all(install_dir.path().join("blocked").join("file.txt")).unwrap();

    let mut routes = HashMap::new();
    routes.insert("/assets/a.txt".into(), new_a.clone());
    routes.insert("/assets/blocked.txt".into(), blocked_payload.clone());
    let (url_base, _, stop) = spawn_mock_server(routes);

    let manifest = UpdateManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        version: "1.0.1".into(),
        platform: "linux-x64".into(),
        release_url: url_base.clone(),
        published_at: "2026-12-25T12:00:00Z".into(),
        release_notes: "Rollback test".into(),
        changelog: ChangelogNotes::default(),
        min_incremental_version: None,
        fallback_installer: None,
        files: vec![
            FileEntry {
                path: "a.txt".into(),
                sha256: sha256_bytes(&new_a),
                size: new_a.len() as u64,
                download_url: format!("{}/assets/a.txt", url_base),
                executable: false,
            },
            FileEntry {
                path: "blocked/file.txt".into(),
                sha256: sha256_bytes(&blocked_payload),
                size: blocked_payload.len() as u64,
                download_url: format!("{}/assets/blocked.txt", url_base),
                executable: false,
            },
        ],
    };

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
        download_bytes: (new_a.len() + blocked_payload.len()) as u64,
        total_release_bytes: (new_a.len() + blocked_payload.len()) as u64,
        bytes_saved: 0,
    };

    let client =
        GitHubUpdateClient::new("1.0.0", &url_base, "Aswany-dev/NexShell", None, true).unwrap();
    let res = apply_incremental_update(&client, install_dir.path(), &plan, &manifest).await;
    stop.store(true, Ordering::Relaxed);

    assert!(res.is_err(), "apply should fail when copy hits a directory");
    assert_eq!(
        fs::read(install_dir.path().join("a.txt")).unwrap(),
        orig_a,
        "a.txt must be rolled back bit-for-bit to ORIGINAL_A"
    );
}
