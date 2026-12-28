# NexShell Release, Versioning & Main Branch Workflow

NexShell follows strict **Semantic Versioning (`MAJOR.MINOR.PATCH`)**, lands verified changes directly on `main`, and ships Ed25519-signed, file-level incremental releases for Windows x64 and Linux x64 via GitHub Actions (`.github/workflows/release.yml`).

## Main Branch Workflow

1. Pull the latest `main` branch.
2. Implement the requested changes and add targeted tests.
3. Run the full verification suite:
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
   - `npm --prefix frontend run lint`
   - `npm --prefix frontend run typecheck`
   - `npm --prefix frontend run build`
   - `cargo run -p nexshell-shell --bin nexshell-docgen -- --check`
   - `python3 scripts/version_manager.py check`
   - `python3 scripts/validate_changelog.py`
   - `python3 -m unittest discover -s scripts -p "test_*.py" -v`
4. Commit completed changes to `main` and push to GitHub (never force-push to `main` and never push untested code).
5. If branch protection requires pull requests or reviews, open a PR from a short-lived branch and merge cleanly once checks pass.

## Semantic Versioning Policy

NexShell uses `MAJOR.MINOR.PATCH` strictly based on impact — never based on commit or file count:

| Increment | Example | When to Use | Incremental Update Behavior |
| --------- | ------- | ----------- | --------------------------- |
| **PATCH** | `1.0.0 → 1.0.1` | Bug fixes, minor UI corrections, performance improvements, internal refactors, non-breaking security fixes | Downloads **only** changed files |
| **MINOR** | `1.0.3 → 1.1.0` | New features, learning modules, commands, educational functionality, backward-compatible capabilities (resets PATCH to `0`) | Downloads **only** changed/added files |
| **MAJOR** | `1.2.0 → 2.0.0` | Breaking changes, architecture migrations, incompatible settings or data formats (resets MINOR & PATCH to `0`) | Set `--min-incremental-version 2.0.0` to prompt full installer fallback |

Documentation-only changes (such as `README.md`, `docs/`, or issue templates) do **not** trigger a new release unless explicitly requested.

## Authoritative Version Synchronization

`scripts/version_manager.py` is the single authoritative CLI for reading, checking, and bumping the project version across all manifests simultaneously:

1. `Cargo.toml` → `[workspace.package].version` (propagated automatically to all Rust crates, `src-tauri` metadata, in-app About display, plugin compatibility checks, and updater `APP_VERSION` via `env!("CARGO_PKG_VERSION")`)
2. `frontend/package.json` → `"version"`
3. `frontend/package-lock.json` → `"version"` and `packages[""]."version"`
4. `src-tauri/tauri.conf.json` → `"version"`
5. `CHANGELOG.md` → `## [Unreleased]` promoted into `## [X.Y.Z] - YYYY-MM-DD`

### Common Commands

```bash
# Inspect current synchronized version
python3 scripts/version_manager.py current

# Verify 4-way manifest synchronization (and optional release tag match)
python3 scripts/version_manager.py check
python3 scripts/version_manager.py check --tag v1.1.0

# Preview or apply a SemVer bump and finalize CHANGELOG.md
python3 scripts/version_manager.py bump patch --finalize-changelog --dry-run
python3 scripts/version_manager.py bump minor --finalize-changelog
python3 scripts/version_manager.py bump major --finalize-changelog

# Verify whether a set of changed files is documentation-only
python3 scripts/version_manager.py is-docs-only README.md docs/RELEASING.md
```

## Published Release Assets (Minimal & Clean Policy)

Each tagged GitHub Release (`vX.Y.Z`) uploads **only 8 essential files** (strictly enforced by `scripts/verify_release.py --dir final-assets` before publication and again after publication):

**User Downloads**
- `NexShell-vX.Y.Z-windows-x64-setup.exe` — Primary Windows x64 NSIS installer
- `NexShell-vX.Y.Z-linux-x64.tar.gz` — Primary Linux x64 package

**Required Updater Files**
- `update-manifest.json` & `update-manifest.json.sig` — Ed25519-signed Windows x64 incremental manifest
- `inc__nexshell.exe` — Windows x64 incremental binary payload
- `update-manifest-linux-x64.json` & `update-manifest-linux-x64.json.sig` — Ed25519-signed Linux x64 incremental manifest
- `inc__nexshell` — Linux x64 incremental binary payload

Individual lesson/challenge JSON files (already compiled into the binaries), duplicate packages, debug symbols, temporary artifacts, and auxiliary files are excluded automatically. Release notes are generated concisely via `scripts/generate_release_notes.py` (**What's New**, **Improvements**, **Bug Fixes**, and **Downloads**).

## Ed25519 Signing Key Management

Release manifests are signed with Ed25519 and **must** verify against the embedded public key (`DEFAULT_EMBEDDED_PUBLIC_KEY_B64` in `crates/nexshell-updater`, overridable at build time via `NEXSHELL_PUBLIC_KEY`). Update signature verification is never bypassed.

```bash
# Generate a fresh Ed25519 keypair (never commit NEXSHELL_SIGNING_KEY)
cargo run -p nexshell-updater --bin nexshell-manifest-gen -- --keygen
```

Configure in GitHub repository settings (**Settings → Secrets and variables → Actions**):

- **Repository Secret**: `NEXSHELL_SIGNING_KEY` (base64-encoded 32-byte Ed25519 seed)
- **Repository Variable** (optional rotation override): `NEXSHELL_PUBLIC_KEY` (base64-encoded 32-byte public key)

## Publishing a Release (Fully Automated)

NexShell enforces a permanent automatic release policy (see [`AGENTS.md`](../AGENTS.md)):

1. Ensure `CHANGELOG.md` has accurate entries under `## [Unreleased]`.
2. Run `python3 scripts/version_manager.py bump <patch|minor|major> --finalize-changelog`.
3. Run the full verification suite locally (including `cargo test --workspace`, `python3 scripts/version_manager.py check --tag vX.Y.Z`, and `python3 scripts/validate_changelog.py --tag vX.Y.Z`).
4. Commit the version bump, `Cargo.lock`, and `CHANGELOG.md` update to `main` and push.
5. **Automatic GitHub Actions Release**: Pushing a finalized, unreleased version to `main` automatically triggers `.github/workflows/release.yml`:
   - `plan`: Checks whether `vX.Y.Z` is finalized in `CHANGELOG.md` and does not already exist on GitHub Releases (preventing duplicate releases on retries or docs-only commits).
   - `validate`: Runs frontend lint/typecheck/build, `cargo fmt`, `cargo clippy`, `cargo test --workspace`, `nexshell-docgen --check`, SemVer/changelog validation, Python tests, and verifies `NEXSHELL_SIGNING_KEY` is configured.
   - `build-windows` & `build-linux`: Build the Windows NSIS installer, Windows portable zip, Linux tarball, incremental `inc__*` payloads, and Ed25519-signed manifests.
   - `publish`: Verifies every artifact, signature, and checksum, creates the annotated `vX.Y.Z` Git tag if not already present, and publishes a non-draft GitHub Release.
   - `verify-release`: Runs `python3 scripts/verify_release.py --tag vX.Y.Z` against the live GitHub Release and downloads the published manifests to confirm updater discoverability.

### Verifying a Live Release Locally

```bash
python3 scripts/verify_release.py --tag v1.1.0 --repo Aswany-dev/NexShell
```

### Testing the Release Workflow Safely (Dry Run)

To test the release build and verification pipeline without publishing a production GitHub Release:

- Trigger **Actions → Release → Run workflow** with `tag=vX.Y.Z` (or leave empty for the current repo version) and `dry_run=true`.
- All validation, cross-platform builds, signature checks, and checksum checks run normally, and Git tagging + GitHub Release publication are skipped.

## Optional `nexshell-manifest-gen` Flags

- `--notes-file <path>` — Embed release notes (extracted from `CHANGELOG.md`) inside the manifest.
- `--min-incremental-version <semver>` — Require clients older than `<semver>` to use the full fallback installer instead of incremental patching.
- `--require-signature` — Fail immediately if `NEXSHELL_SIGNING_KEY` is missing or empty.
