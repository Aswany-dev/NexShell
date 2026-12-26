use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use chrono::Utc;
use nexshell_updater::{
    embedded_public_key_b64, generate_ed25519_keypair, sha256_file, sign_ed25519_manifest,
    verify_ed25519_signature, ChangelogNotes, FileEntry, UpdateManifest, MANIFEST_SCHEMA_VERSION,
};

/// Release engineering CLI for generating, signing, and verifying incremental update manifests.
///
/// Modes:
///   Generate:
///     nexshell-manifest-gen --dir <input_dir> --version <semver> --platform <win-x64|linux-x64>
///                           --base-url <url> --out <out_dir> [--repo <owner/repo>] [--require-signature]
///   Keygen:
///     nexshell-manifest-gen --keygen
///   Verify:
///     nexshell-manifest-gen --verify --manifest <path> --sig <path> [--pubkey <b64>] [--files-dir <dir>]
fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let get = |flag: &str| -> Option<String> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };

    if has("--keygen") {
        let (priv_b64, pub_b64) = generate_ed25519_keypair();
        println!("NEXSHELL_SIGNING_KEY={}", priv_b64);
        println!("NEXSHELL_PUBLIC_KEY={}", pub_b64);
        return ExitCode::SUCCESS;
    }

    if has("--verify") {
        return run_verify(&get);
    }

    let Some(input_dir) = get("--dir").map(PathBuf::from) else {
        eprintln!("missing --dir");
        return ExitCode::FAILURE;
    };
    let Some(version) = get("--version") else {
        eprintln!("missing --version");
        return ExitCode::FAILURE;
    };
    let clean_ver = version.trim_start_matches('v').to_string();
    let platform = get("--platform").unwrap_or_else(|| "windows-x64".to_string());
    let Some(base_url) = get("--base-url") else {
        eprintln!("missing --base-url");
        return ExitCode::FAILURE;
    };
    let Some(out_dir) = get("--out").map(PathBuf::from) else {
        eprintln!("missing --out");
        return ExitCode::FAILURE;
    };
    let repo = get("--repo").unwrap_or_else(|| "Aswany-dev/NexShell".to_string());
    let require_sig = has("--require-signature");
    let release_notes = get("--notes-file")
        .and_then(|p| fs::read_to_string(p).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            format!(
                "NexShell v{} release with signed incremental file-level update manifest.",
                clean_ver
            )
        });
    let min_incremental_version = get("--min-incremental-version")
        .map(|s| s.trim().trim_start_matches('v').to_string())
        .filter(|s| !s.is_empty());

    let assets_dir = out_dir.join("files");
    fs::create_dir_all(&assets_dir).expect("create assets out dir");

    let mut entries = Vec::new();
    let mut sums = Vec::new();
    collect_files(
        &input_dir,
        &input_dir,
        &assets_dir,
        &base_url,
        &mut entries,
        &mut sums,
    );
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    sums.sort();

    let manifest = UpdateManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        version: clean_ver.clone(),
        platform,
        release_url: format!("https://github.com/{}/releases/tag/v{}", repo, clean_ver),
        published_at: Utc::now().to_rfc3339(),
        release_notes,
        changelog: ChangelogNotes::default(),
        min_incremental_version,
        fallback_installer: None,
        files: entries,
    };

    if let Err(e) = manifest.validate() {
        eprintln!("ERROR: generated manifest failed validation: {}", e);
        return ExitCode::FAILURE;
    }
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).expect("serialize manifest");
    fs::write(out_dir.join("update-manifest.json"), &manifest_bytes).expect("write manifest");

    let priv_opt = env::var("NEXSHELL_SIGNING_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty());
    match priv_opt {
        Some(priv_b64) => {
            let sig = match sign_ed25519_manifest(&manifest_bytes, &priv_b64) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("ERROR: failed signing manifest: {}", e);
                    return ExitCode::FAILURE;
                }
            };
            fs::write(out_dir.join("update-manifest.json.sig"), sig).expect("write sig");
        }
        None if require_sig => {
            eprintln!("ERROR: --require-signature set, but NEXSHELL_SIGNING_KEY is unset or empty");
            return ExitCode::FAILURE;
        }
        None => {}
    }

    fs::write(
        out_dir.join("SHA256SUMS.txt"),
        format!("{}\n", sums.join("\n")),
    )
    .expect("write SHA256SUMS.txt");
    println!(
        "Generated update-manifest.json ({} files) in {}",
        manifest.files.len(),
        out_dir.display()
    );
    ExitCode::SUCCESS
}

fn run_verify(get: &impl Fn(&str) -> Option<String>) -> ExitCode {
    let Some(manifest_path) = get("--manifest").map(PathBuf::from) else {
        eprintln!("--verify requires --manifest <path>");
        return ExitCode::FAILURE;
    };
    let Some(sig_path) = get("--sig").map(PathBuf::from) else {
        eprintln!("--verify requires --sig <path>");
        return ExitCode::FAILURE;
    };
    let pubkey = get("--pubkey").unwrap_or_else(|| embedded_public_key_b64().to_string());

    let raw = match fs::read(&manifest_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!(
                "ERROR: failed reading manifest {}: {}",
                manifest_path.display(),
                e
            );
            return ExitCode::FAILURE;
        }
    };
    let sig_str = match fs::read_to_string(&sig_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "ERROR: failed reading signature {}: {}",
                sig_path.display(),
                e
            );
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = verify_ed25519_signature(&raw, &sig_str, &pubkey) {
        eprintln!("ERROR: signature verification failed: {}", e);
        return ExitCode::FAILURE;
    }
    let manifest: UpdateManifest = match serde_json::from_slice(&raw) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("ERROR: invalid manifest JSON: {}", e);
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = manifest.validate() {
        eprintln!("ERROR: manifest validation failed: {}", e);
        return ExitCode::FAILURE;
    }

    if let Some(files_dir) = get("--files-dir").map(PathBuf::from) {
        for entry in &manifest.files {
            let asset_name = format!("inc__{}", entry.path.replace('/', "__"));
            let direct_path = files_dir.join(&entry.path);
            let flat_path = files_dir.join(&asset_name);
            let target = if direct_path.exists() {
                direct_path
            } else if flat_path.exists() {
                flat_path
            } else {
                eprintln!(
                    "ERROR: missing referenced file '{}' (checked direct path and {})",
                    entry.path, asset_name
                );
                return ExitCode::FAILURE;
            };
            let actual_size = match fs::metadata(&target) {
                Ok(m) => m.len(),
                Err(e) => {
                    eprintln!("ERROR: stat failed for '{}': {}", target.display(), e);
                    return ExitCode::FAILURE;
                }
            };
            if actual_size != entry.size {
                eprintln!(
                    "ERROR: size mismatch for '{}': expected {}, got {}",
                    entry.path, entry.size, actual_size
                );
                return ExitCode::FAILURE;
            }
            let actual_hash = match sha256_file(&target) {
                Ok(h) => h,
                Err(e) => {
                    eprintln!("ERROR: hash failed for '{}': {}", target.display(), e);
                    return ExitCode::FAILURE;
                }
            };
            if !actual_hash.eq_ignore_ascii_case(&entry.sha256) {
                eprintln!(
                    "ERROR: SHA-256 mismatch for '{}': expected {}, got {}",
                    entry.path, entry.sha256, actual_hash
                );
                return ExitCode::FAILURE;
            }
        }
    }

    println!(
        "Verified update manifest v{} ({} files, Ed25519 signature valid).",
        manifest.version,
        manifest.files.len()
    );
    ExitCode::SUCCESS
}

fn collect_files(
    root: &Path,
    dir: &Path,
    assets_dir: &Path,
    base_url: &str,
    out: &mut Vec<FileEntry>,
    sums: &mut Vec<String>,
) {
    let rd = fs::read_dir(dir).expect("read input dir");
    for item in rd.flatten() {
        let p = item.path();
        if p.is_dir() {
            collect_files(root, &p, assets_dir, base_url, out, sums);
        } else if p.is_file() {
            let rel = p
                .strip_prefix(root)
                .expect("strip prefix")
                .to_string_lossy()
                .replace('\\', "/");
            let hash = sha256_file(&p).expect("hash file");
            let size = fs::metadata(&p).expect("stat file").len();
            // GitHub release asset names flatten slashes to `__`
            let asset_name = format!("inc__{}", rel.replace('/', "__"));
            fs::copy(&p, assets_dir.join(&asset_name)).expect("copy release asset");
            let url = format!("{}/{}", base_url.trim_end_matches('/'), asset_name);
            let executable = rel.ends_with(".exe") || rel == "nexshell";
            sums.push(format!("{}  {}", hash, rel));
            out.push(FileEntry {
                path: rel,
                sha256: hash,
                size,
                download_url: url,
                executable,
            });
        }
    }
}
