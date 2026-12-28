# NexShell — Permanent Repository Rules & Automatic Release Management Policy

Repository: `https://github.com/Aswany-dev/NexShell`

This file defines **permanent project rules** that every contributor and AI coding agent must follow automatically in every session without needing reminders.

---

## 1. Complete Release Lifecycle on Every Meaningful Update

Whenever you implement a new feature, fix a bug, improve the UI, modify functionality, refactor production code, or update runtime dependencies:

1. Finish the implementation cleanly on the latest `main` branch.
2. Run the required verification suite:
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
   - `cargo run -p nexshell-shell --bin nexshell-docgen -- --check`
   - `npm --prefix frontend run lint`
   - `npm --prefix frontend run typecheck`
   - `npm --prefix frontend run build`
   - `python3 -m unittest discover -s scripts -p "test_*.py" -v`
3. Fix any regressions before publishing.
4. Determine the appropriate Semantic Versioning increment (`patch`, `minor`, or `major`).
5. Synchronize every version reference using `scripts/version_manager.py`:
   - `Cargo.toml` (`[workspace.package].version`)
   - `Cargo.lock` (refreshed via `cargo test` / `cargo check`)
   - `frontend/package.json`
   - `frontend/package-lock.json`
   - `src-tauri/tauri.conf.json`
   - `CHANGELOG.md` (finalized `## [X.Y.Z] - YYYY-MM-DD` section while keeping `## [Unreleased]`)
   - In-app About section & updater (`CARGO_PKG_VERSION`, derived automatically from `Cargo.toml`)
6. Validate version and changelog consistency:
   - `python3 scripts/version_manager.py check --tag vX.Y.Z`
   - `python3 scripts/validate_changelog.py --tag vX.Y.Z`
7. Commit and push the completed changes to `main` (following branch protection rules; never force-push).
8. Trigger and monitor the automated GitHub Release workflow (`.github/workflows/release.yml`, which runs automatically on `push` to `main` whenever a new finalized version is ready, or on `vX.Y.Z` tag push).
9. Verify the published GitHub Release (`isDraft == false`), its downloadable Windows/Linux artifacts, signed incremental updater manifests (`update-manifest.json` + `.sig`, `update-manifest-linux-x64.json` + `.sig`), and checksums via `scripts/verify_release.py --tag vX.Y.Z`.
10. Verify in-app updater compatibility (discoverability, Ed25519 signature verification, incremental diffing, user-data preservation, and rollback safety).

**Never stop after pushing code to `main` for a release-worthy update. Publishing and verifying the GitHub Release is part of completing the task.**

---

## 2. Semantic Versioning Rules (`MAJOR.MINOR.PATCH`)

| Change Type | Bump | Example |
|---|---|---|
| Bug fixes, minor UI corrections, performance or internal maintenance, non-breaking security fixes | `patch` | `1.0.0 → 1.0.1` |
| New backward-compatible features, lessons, commands, or capabilities | `minor` | `1.0.2 → 1.1.0` |
| Breaking changes, incompatible settings/data formats, major architecture changes | `major` | `1.2.0 → 2.0.0` |

Rules:
- Incrementing `MINOR` resets `PATCH` to `0`. Incrementing `MAJOR` resets `MINOR` and `PATCH` to `0`.
- Never reuse an existing Git tag or GitHub Release version.
- Never create duplicate releases.
- Do not bump the version for docs-only edits, temporary experiments, or unfinished work.
- If the current version on `main` has not been published to GitHub Releases yet, do not artificially bump it again before releasing it.

---

## 3. Security, Signing & Safety Rules

- **Never force-push to `main`** or overwrite unrelated user changes.
- **Never publish failing, incomplete, or unsigned releases.**
- **Never bypass Ed25519 signature verification** or hardcode signing keys/tokens in the repository.
- Required GitHub Actions secret for signed releases:
  - `NEXSHELL_SIGNING_KEY` (base64-encoded Ed25519 private signing key matching the embedded verifying key or `NEXSHELL_PUBLIC_KEY` repository variable).
- If signing credentials or repository permissions block publishing, complete all safe preparation steps, report the exact blocker, and mark the final status as `CODE PUSHED — RELEASE BLOCKED`.

---

## 4. Minimal Release Notes & Clean Release Assets Policy (Permanent)

Every GitHub Release must stay short, scannable (readable in under 30 seconds), and limited to essential files:

- **Concise Release Notes** (`scripts/generate_release_notes.py`):
  - Include only **What's New**, **Improvements**, **Bug Fixes** (omitting empty sections), and **Downloads**.
  - Prioritize user-visible changes in plain language; exclude file paths, internal refactors, essays, and filler text.
- **Minimal Release Assets** (enforced automatically by `scripts/verify_release.py` before and after publication):
  - **Windows**: `NexShell-vX.Y.Z-windows-x64-setup.exe`
  - **Linux**: `NexShell-vX.Y.Z-linux-x64.tar.gz`
  - **Required Updater Files**: `update-manifest.json`, `update-manifest.json.sig`, `inc__nexshell.exe`, `update-manifest-linux-x64.json`, `update-manifest-linux-x64.json.sig`, `inc__nexshell`
  - **Never upload** individual lesson/challenge JSON files (embedded in the binaries), duplicate installers/portable zips, debug symbols, source archives, temporary build files, or extra docs/checksum clutter.

---

## 5. Required Final Response Format

After every completed update, include:

- **Status**: `RELEASE PUBLISHED` | `CODE PUSHED — RELEASE BLOCKED` | `CHANGES NOT RELEASED — EXPLAIN WHY`
- **Previous version**
- **New version**
- **Version increment reason**
- **Commit hash**
- **GitHub Release URL** (or exact blocker if not published)
- **Build status**
- **Test results**
- **Uploaded release assets**
- **Updater compatibility status**
