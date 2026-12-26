# NexShell Incremental Update System

Unlike traditional desktop updaters that force users to re-download the entire installer on every patch, **NexShell** ships a secure, **file-level incremental GitHub updater** (`crates/nexshell-updater`).

## Manifest Schema (v1)

Every GitHub Release publishes `update-manifest.json` (plus optional detached Ed25519 signature `update-manifest.json.sig`):

```json
{
  "schema_version": 1,
  "version": "1.1.0",
  "platform": "windows-x64",
  "release_url": "https://github.com/Aswany-dev/NexShell/releases/tag/v1.1.0",
  "published_at": "2026-12-25T00:00:00Z",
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
    A["Startup / Manual Check"] --> B["Fetch latest GitHub Release JSON"]
    B --> C["Download update-manifest.json (+ .sig if present)"]
    C --> D{"Verify Ed25519 sig & schema & relative paths"}
    D -->|"Invalid"| ERR["Reject Update (No files touched)"]
    D -->|"Valid"| E{"Current < min_incremental_version?"}
    E -->|"Yes"| FB["Show Full Fallback Installer + Reason"]
    E -->|"No"| F["Re-hash local files on disk via SHA-256"]
    F --> G["Compute added, modified, deleted, unchanged"]
    G --> H["Download ONLY added + modified files to .nexshell-update-staging/"]
    H --> I{"Verify EVERY staged file SHA-256"}
    I -->|"Mismatch"| ERR
    I -->|"Match"| J["Backup modified + deleted files to .nexshell-backup/"]
    J --> K["Apply changes (rename-aside for running .exe on Windows)"]
    K --> L{"Post-apply SHA-256 check"}
    L -->|"Fail"| RB["Automatic Full Rollback from Backup"]
    L -->|"Pass"| M["Write installed-manifest.json atomically"]
```

## Security Guarantees

1. **Path traversal prevention**: `validate_relative_path()` rejects empty strings, null bytes, backslashes (`\`), leading `/`, Windows drive prefixes (`C:`), `.`, and `..` segments.
2. **Pre-apply verification**: Every downloaded file is hashed in staging before any live file is modified.
3. **Optional Ed25519 manifest signing**: Release CI reads `NEXSHELL_SIGNING_KEY` (base64 32-byte seed) to emit `update-manifest.json.sig`. Clients configured with a pinned `public_key_b64` reject unsigned or tampered manifests.
4. **Strict user data separation**: `progress.json`, `settings.json`, `vfs_*.json`, and `pkgs_*.json` live inside the OS user data directory (`%APPDATA%/NexShell` or `~/.local/share/nexshell`) and are never touched by the updater.
5. **Fallback installer support**: Breaking architecture upgrades can specify `min_incremental_version` and `fallback_installer`, prompting users cleanly with a clear explanation instead of attempting an unsafe partial patch.

## Release Manifest CLI

```bash
cargo run --bin nexshell-manifest-gen -- \
  --dir dist-stage \
  --version 1.0.0 \
  --platform windows-x64 \
  --base-url https://github.com/Aswany-dev/NexShell/releases/download/v1.0.0 \
  --out release-out
```
