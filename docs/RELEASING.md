# NexShell Release & Versioning Guide

NexShell follows strict **Semantic Versioning (`MAJOR.MINOR.PATCH`)** and ships signed, verifiable, file-level incremental releases for Windows x64 and Linux x64 via GitHub Actions (`.github/workflows/release.yml`).

## Versioning Strategy

| Example Tag | Meaning | Incremental Update Behavior |
| ----------- | ------- | --------------------------- |
| `v1.0.0` | Initial flagship desktop release | Baseline manifest & full installers |
| `v1.0.1` | Bug fixes, lesson typo fixes, docs polish | Downloads **only** changed files |
| `v1.1.0` | Backwards-compatible new commands, tracks, or plugins | Downloads **only** changed/added files |
| `v1.2.0` / `v1.3.0` | Further feature expansions (compatible user data) | Downloads **only** changed/added files |
| `v2.0.0` | Breaking schema/storage changes or incompatible runtime | Set `--min-incremental-version 2.0.0` to prompt full installer fallback |

### Version Synchronization Files

Every release must update **all 4 locations** identically (enforced automatically by `scripts/validate_changelog.py --tag vX.Y.Z`):

1. `Cargo.toml` → `[workspace.package].version`
2. `frontend/package.json` → `"version"`
3. `src-tauri/tauri.conf.json` → `"version"`
4. `CHANGELOG.md` → move items from `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD`

## Published Release Assets

Each tagged GitHub Release contains:

- `NexShell-vX.Y.Z-windows-x64-setup.exe` — NSIS per-user Windows installer
- `NexShell-vX.Y.Z-windows-x64-portable.zip` — Portable Windows executable + `resources/content/{lessons,challenges}`
- `NexShell-vX.Y.Z-linux-x64.tar.gz` — Linux x64 portable binary + `resources/content/{lessons,challenges}`
- `update-manifest.json` + `update-manifest.json.sig` — Signed Windows x64 incremental manifest
- `update-manifest-linux-x64.json` + `update-manifest-linux-x64.json.sig` — Signed Linux x64 incremental manifest
- `inc__*` — Individual file-level update assets referenced by the manifests
- `SHA256SUMS.txt` & `SHA256SUMS-linux.txt` — Checksum files verified during CI publication

## Ed25519 Signing Key Management

Release manifests are signed with Ed25519 and **must** verify against the embedded public key (`DEFAULT_EMBEDDED_PUBLIC_KEY_B64` in `crates/nexshell-updater`, overridable at build time via `NEXSHELL_PUBLIC_KEY`):

```bash
# Generate a fresh Ed25519 keypair (never commit NEXSHELL_SIGNING_KEY)
cargo run -p nexshell-updater --bin nexshell-manifest-gen -- --keygen
```

Configure in GitHub repository settings:

- **Repository Secret**: `NEXSHELL_SIGNING_KEY` (base64-encoded 32-byte Ed25519 seed)
- **Repository Variable** (optional rotation override): `NEXSHELL_PUBLIC_KEY` (base64-encoded 32-byte public key)

## Release Checklist

1. Run `cargo run -p nexshell-shell --bin nexshell-docgen -- --check` (or regenerate `docs/COMMANDS.md`).
2. Bump versions in `Cargo.toml`, `frontend/package.json`, `src-tauri/tauri.conf.json`, and finalize `CHANGELOG.md`.
3. Run the local pre-release gate:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   npm --prefix frontend run lint
   npm --prefix frontend run typecheck
   npm --prefix frontend run build
   python3 scripts/validate_changelog.py --tag vX.Y.Z
   ```
4. Tag and push `vX.Y.Z` (or dispatch `.github/workflows/release.yml` manually with `tag=vX.Y.Z`).
5. CI runs the **Mandatory Release Validation Gate** (`validate`) before building Windows/Linux artifacts; `publish` verifies all required artifacts, Ed25519 signatures, SHA-256 digests, and extracted release notes before creating the GitHub Release.
6. Confirm incremental download size and rollback safety using `docs/INCREMENTAL_UPDATE_VERIFICATION.md`.

## Optional `nexshell-manifest-gen` Flags

- `--notes-file <path>` — Embed release notes (e.g. extracted from `CHANGELOG.md`) inside the manifest.
- `--min-incremental-version <semver>` — Require clients older than `<semver>` to use the full fallback installer instead of incremental patching.
- `--require-signature` — Fail immediately if `NEXSHELL_SIGNING_KEY` is missing or empty.
