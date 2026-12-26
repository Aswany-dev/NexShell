# End-to-End Incremental Update Verification (`v1.0.0 → v1.0.1`)

This report documents automated end-to-end verification of NexShell's hardened file-level incremental updater (`crates/nexshell-updater/tests/e2e_incremental_verification.rs`).

## Test Scenario

- **Installed baseline (`v1.0.0`)**: 12 files (`279,014` bytes total for `v1.0.1` release)
  - 1 unchanged simulated desktop binary (`nexshell`, `262,144` bytes / `256 KiB`)
  - 7 lesson JSON packs under `resources/content/lessons/`
  - 1 realistic challenges pack (`resources/content/challenges/scenarios.json`)
  - 3 documentation files under `docs/`
- **Changed in `v1.0.1`** (strictly **3 files**):
  1. `resources/content/challenges/scenarios.json` (`2,310` bytes)
  2. `resources/content/lessons/level2_filesystem.json` (`2,835` bytes)
  3. `resources/content/lessons/level5_advanced.json` (`2,860` bytes)
- **Protected user data (`user_data_dir`, 7 files)**:
  - `progress.json`
  - `settings.json`
  - `vfs_ubuntu.json`
  - `session_ubuntu.json`
  - `snapshots/ubuntu/snap-1.json`
  - `plugins/plugins.json`
  - `custom_challenges.json`
- **Security**: Fresh Ed25519 keypair generated per run; `update-manifest.json` signed with detached `update-manifest.json.sig`; `allow_unsigned = false`.

## Measured Results (`2026-12-26`)

| Metric | Measured Value |
| ------ | -------------- |
| Signature verification | `SignatureStatus::Verified` (Ed25519) |
| Release files | `12` (`0` added, `3` modified, `0` deleted, `9` unchanged) |
| File payloads downloaded | **`3`** (zero requests for unchanged files or `nexshell` binary) |
| Payload bytes downloaded | **`8,005` bytes** of `279,014` bytes total |
| Bandwidth saved | **`97.13%`** |
| Post-apply SHA-256 verification | **`12 / 12`** installed files match `v1.0.1` digests |
| Local manifest version after apply | `1.0.1` (`installed-manifest.json`) |
| Audit log outcome (`apply`) | `UpdateOutcome::Applied` (`update-install.log`) |
| User data preservation (`apply`) | **`7 / 7`** files byte-for-byte identical (SHA-256) |
| Mid-apply failure injection & rollback | `UpdateOutcome::RolledBack` — **`11 / 11`** non-blocked `v1.0.0` files restored |
| User data preservation (`rollback`) | **`7 / 7`** files byte-for-byte identical (SHA-256) |
| Total test runtime | `0.07s` |

## Recorded HTTP Request Trace (`v1.0.0 → v1.0.1`)

Every single HTTP request made by `GitHubUpdateClient` during the full check + apply cycle was recorded by the loopback server:

```text
GET /repos/Aswany-dev/NexShell/releases/latest (360 bytes)
GET /download/v1.0.1/update-manifest.json (4148 bytes)
GET /download/v1.0.1/update-manifest.json.sig (88 bytes)
GET /download/v1.0.1/inc__resources__content__challenges__scenarios.json (2310 bytes)
GET /download/v1.0.1/inc__resources__content__lessons__level2_filesystem.json (2835 bytes)
GET /download/v1.0.1/inc__resources__content__lessons__level5_advanced.json (2860 bytes)
```

Notice: `inc__nexshell` (`262,144` bytes) and all other 8 unchanged files were **never requested**.

## Rollback Verification

In `e2e_v100_to_v101_rollback_restores_all_files_and_preserves_user_data`, after the plan was computed, the 3rd modified target (`resources/content/lessons/level5_advanced.json`) was replaced with a directory to force a deterministic mid-apply failure after backing up and processing files #1 and #2:

- Result: `Err("update error: update failed and was rolled back safely: I/O error: the source path is neither a regular file nor a symlink to a regular file")`
- Audit log entry: `RolledBack`
- Integrity: all `11 / 11` non-blocked `v1.0.0` files (including targets #1 and #2 that had already been staged/applied) matched their exact pre-update SHA-256 hashes, and all `7 / 7` user data files remained untouched.

## Reproducing Locally

```bash
cargo test -p nexshell-updater --test e2e_incremental_verification -- --nocapture
```
