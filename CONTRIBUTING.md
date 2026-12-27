# Contributing to NexShell

Thank you for your interest in contributing to **NexShell**! Whether you are fixing a shell parser edge case, adding a new simulated Linux utility, authoring an interactive lesson or retention review question, or improving accessibility, we welcome your contributions.

## Principles

1. **Host Isolation First**: Never invoke `std::process::Command`, host filesystem paths, or real network sockets from `nexshell-vfs`, `nexshell-distro`, `nexshell-shell`, or `nexshell-academy`.
2. **POSIX Virtual Semantics**: All virtual filesystem paths inside the simulator must use POSIX `/` string handling so Windows and Linux behave identically.
3. **No Placeholders or Fake Outputs**: Every UI control must invoke a real Rust command, and every simulated command must compute output from the VFS and simulated OS runtime.
4. **Keep Modules Focused**: Prefer focused, well-documented modules over monolithic files.
5. **Externalized Curriculum**: All lessons belong in `content/lessons/*.json`, validated by the academy schema test suite.

## Development Setup

### Prerequisites
- Rust stable (`1.80+` recommended)
- Node.js `22+` and `npm`
- Platform prerequisites for [Tauri v2](https://v2.tauri.app/start/prerequisites/)

### Build & Test Commands

```bash
# Run Rust formatting, lints, workspace tests, and command-doc verification
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p nexshell-shell --bin nexshell-docgen -- --check

# Lint, typecheck, and build the frontend
npm --prefix frontend ci
npm --prefix frontend run lint
npm --prefix frontend run typecheck
npm --prefix frontend run build

# Validate version synchronization and release scripts
python3 scripts/version_manager.py check
python3 scripts/validate_changelog.py
python3 -m unittest discover -s scripts -p "test_*.py" -v
```

## Pull Request Process

1. Fork the repository and create a branch from `main` (e.g. `feat/awk-printf-format` or `lesson/systemd-timers`).
2. Add or update unit/integration tests covering your change.
3. Ensure `cargo fmt`, `cargo clippy`, `cargo test --workspace`, `nexshell-docgen --check`, and frontend `lint`/`typecheck`/`build` pass cleanly.
4. Update `CHANGELOG.md` under `## [Unreleased]` if your change affects users. Do not manually edit version numbers across manifests—maintainers bump releases via `scripts/version_manager.py` following Semantic Versioning (see [docs/RELEASING.md](docs/RELEASING.md)).
5. Open a pull request using the PR template.

## Adding a New Lesson or Retention Question

1. Open the matching curriculum file in `content/lessons/`.
2. Include all 10 required fields: `explanation`, `why_it_exists`, `syntax`, `examples`, `exercises`, `hints`, `expected_output`, `common_mistakes`, `challenge`, and `assessment`.
3. For Smart Learning Retention questions, make sure every referenced command exists in `nexshell-shell`'s command registry and every practical mini-task passes inside a real simulated `ShellSession`.
4. Run `cargo test -p nexshell-academy` — the completeness and retention integrity test suites validate every lesson and question automatically.
