# NexShell Incremental Update System

Unlike traditional desktop updaters that force users to re-download the entire installer on every patch, **NexShell** ships a hardened, **file-level incremental GitHub updater** (`crates/nexshell-updater`).

## Manifest Schema (v1)

Every GitHub Release publishes platform-specific incremental manifests (`update-manifest.json` for Windows x64, `update-manifest-linux-x64.json` for Linux x64) paired with mandatory detached Ed25519 signatures (`.sig`):

```json
{
  "schema_version": 1,
  "version": "1.1.0",
  "platform": "windows-x64",
  "release_url": "https://github.com/Aswany-dev/NexShell/releases/tag/v1.1.0",
  "published_at": "2026-12-26T00:00:00Z",
  "release_notes": "Added new networking labs and awk improvements.",
  "changelog": { "added": [], "improved": [], "fixed": [], "breaking": [], "security": [] },
  "min_incremental_version": null,
  "fallback_installer": null,
  "files": [
    {
      "path": "resources/content/level5_advanced.json",
      "sha256": "<64 lowercase hex chars>",
      "size": 14820,
      "download_url": "https://github.com/Aswany-dev/NexShell/releases/download/v1.1.0/inc__resources__content__level5_advanced.json",
      "executable": false
    }
  ]
}
```

## Transactional Update Flow

```mermaid
flowchart TD
    A["Startup / Manual Check"] --> B["Fetch latest GitHub Release JSON (HTTPS enforced)"]
    B --> C["Download update-manifest.json + mandatory .sig"]
    C --> D{"Verify Ed25519 sig BEFORE JSON parse"}
    D -->|"Missing / Invalid"| ERR["Reject & Log (No files touched)"]
    D -->|"Verified"| V{"Validate schema, unique paths, sizes, URLs"}
    V -->|"Invalid"| ERR
    V -->|"Valid"| E{"Current < min_incremental_version?"}
    E -->|"Yes"| FB["Show Full Fallback Installer + Reason"]
    E -->|"No"| F["Re-hash local files on disk via SHA-256"]
    F --> G["Compute added, modified, deleted, unchanged"]
    G --> H["Download ONLY added + modified files to .nexshell-update-staging/"]
    H --> I{"Verify exact byte size, SHA-256 & no unexpected files"}
    I -->|"Mismatch / Extra file"| ERR
    I -->|"Pass"| J["Guard symlinks & backup modified/deleted files"]
    J --> K["Apply changes (rename-swap for executables)"]
    K --> L{"Post-apply size & SHA-256 check"}
    L -->|"Fail"| RB["Full Rollback + restore renamed exe + log RolledBack"]
    L -->|"Pass"| M["Write installed-manifest.json atomically & log Applied"]
```

## Security Guarantees

1. **Mandatory Ed25519 verification in production**: `UpdaterConfig::default()` sets `allow_unsigned = false`, `require_https = true`, and loads the embedded 32-byte verifying public key (`DEFAULT_EMBEDDED_PUBLIC_KEY_B64`, overridable at compile time via `NEXSHELL_PUBLIC_KEY`). Unsigned manifests, missing `.sig` assets, and tampered payloads are rejected before JSON parsing or staging.
2. **HTTPS-only transport**: Plain `http://` URLs are rejected unconditionally in production (`UpdaterConfig::for_testing` permits loopback `127.0.0.1` / `localhost` only for automated tests). Embedded URL credentials and control characters are always rejected.
3. **Path traversal, symlink & reserved-path guards**: `validate_relative_path()` rejects empty paths, null/control bytes, `\`, leading `/`, Windows drive prefixes (`C:`), `.`/`..`, reserved updater paths (`.nexshell-update-staging`, `.nexshell-backup`, `installed-manifest.json`, `update-install.log`), and user-data paths (`progress.json`, `settings.json`, `session_*.json`, `custom_challenges.json`, `vfs_*.json`, `pkgs_*.json`, `snapshots/`, `plugins/`). Apply-time symlink checks prevent escaping `install_dir`.
4. **Duplicate paths, size limits & unexpected files**: Manifests reject duplicate relative paths and files exceeding `MAX_UPDATE_FILE_BYTES` (256 MiB). Every downloaded and staged file must match its exact declared byte size and SHA-256 digest. Staging is recursively audited to reject any unexpected extra file or symlink before commit.
5. **Safe staging & full automatic rollback**: Modified and deleted files are backed up prior to mutation. Newly created file paths are tracked before copy so partial writes are cleaned up, and executable rename-swaps are restored verbatim if any step or post-apply hash check fails.
6. **Persistent audit log**: Every update attempt (`applied`, `rolled_back`, `rejected`, `failed`) appends a JSON-lines record to `update-install.log` inside the user data directory.
7. **Zero execution of downloaded payloads**: The updater never spawns or executes staged files during update verification or application.
8. **Strict user data separation**: `progress.json`, `settings.json`, `session_*.json`, `snapshots/`, `plugins/`, `custom_challenges.json`, `vfs_*.json`, and `pkgs_*.json` live inside the OS user data directory (`%APPDATA%/NexShell` or `~/.local/share/nexshell`) and are never touched by the updater.
9. **Platform manifest selection**: On Linux, the updater client requests `update-manifest-linux-x64.json` (plus matching `.sig`) with fallback to `update-manifest.json` so platform-specific bundles resolve accurately.

See [docs/INCREMENTAL_UPDATE_VERIFICATION.md](INCREMENTAL_UPDATE_VERIFICATION.md) for measured end-to-end `v1.0.0 → v1.0.1` 3-file download, SHA-256 integrity, rollback, and user-data preservation test results.

## Key Management & Rotation

Release CI signs manifests using the private GitHub Actions secret `NEXSHELL_SIGNING_KEY` (base64 32-byte Ed25519 seed) and may override the embedded verifying key via repository variable `NEXSHELL_PUBLIC_KEY`. No private key is ever committed to source control.

```bash
# Generate a fresh Ed25519 keypair (store private key ONLY in GitHub Secrets)
cargo run --bin nexshell-manifest-gen -- --keygen

# Generate and require a valid Ed25519 signature for a release directory
NEXSHELL_SIGNING_KEY="<base64-seed>" cargo run --bin nexshell-manifest-gen -- \
  --dir dist-stage \
  --version 1.1.0 \
  --platform windows-x64 \
  --base-url https://github.com/Aswany-dev/NexShell/releases/download/v1.1.0 \
  --out release-out \
  --require-signature

# Verify manifest signature, schema, and every referenced file's size & SHA-256
cargo run --bin nexshell-manifest-gen -- --verify \
  --manifest release-out/update-manifest.json \
  --sig release-out/update-manifest.json.sig \
  --files-dir release-out/files \
  --pubkey "<base64-pubkey>"
```
