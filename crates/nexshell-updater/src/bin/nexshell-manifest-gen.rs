use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use nexshell_updater::{
    sha256_file, sign_ed25519_manifest, ChangelogNotes, FileEntry, UpdateManifest,
    MANIFEST_SCHEMA_VERSION,
};

/// Release engineering CLI: walks a build staging directory, emits `update-manifest.json`,
/// optional `update-manifest.json.sig`, `SHA256SUMS.txt`, and flattened uploadable per-file assets.
///
/// Usage:
///   nexshell-manifest-gen --dir <input_dir> --version <semver> --platform <win-x64|linux-x64>
///                         --base-url <https://github.com/.../releases/download/vX.Y.Z>
///                         --out <out_dir> [--repo <owner/repo>]
fn main() {
    let args: Vec<String> = env::args().collect();
    let get = |flag: &str| -> Option<String> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };

    let input_dir = PathBuf::from(get("--dir").expect("missing --dir"));
    let version = get("--version").expect("missing --version");
    let clean_ver = version.trim_start_matches('v').to_string();
    let platform = get("--platform").unwrap_or_else(|| "windows-x64".to_string());
    let base_url = get("--base-url").expect("missing --base-url");
    let out_dir = PathBuf::from(get("--out").expect("missing --out"));
    let repo = get("--repo").unwrap_or_else(|| "Aswany-dev/NexShell".to_string());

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
        published_at: "2026-12-25T00:00:00Z".to_string(),
        release_notes: format!(
            "NexShell v{} release with incremental file-level update manifest.",
            clean_ver
        ),
        changelog: ChangelogNotes::default(),
        min_incremental_version: None,
        fallback_installer: None,
        files: entries,
    };

    manifest
        .validate()
        .expect("generated manifest must validate");
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).expect("serialize manifest");
    fs::write(out_dir.join("update-manifest.json"), &manifest_bytes).expect("write manifest");

    if let Ok(priv_b64) = env::var("NEXSHELL_SIGNING_KEY") {
        if !priv_b64.trim().is_empty() {
            let sig = sign_ed25519_manifest(&manifest_bytes, &priv_b64)
                .expect("sign manifest with NEXSHELL_SIGNING_KEY");
            fs::write(out_dir.join("update-manifest.json.sig"), sig).expect("write sig");
        }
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
