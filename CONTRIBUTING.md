# Contributing to NexShell

Thank you for your interest in contributing to **NexShell**! Whether you are fixing a shell parser edge case, adding a new simulated Linux utility, authoring an interactive lesson, or improving accessibility, we welcome your contributions.

## Principles

1. **Host Isolation First**: Never invoke `std::process::Command`, host filesystem paths, or real network sockets from `nexshell-vfs`, `nexshell-distro`, `nexshell-shell`, or `nexshell-academy`.
2. **POSIX Virtual Semantics**: All virtual filesystem paths inside the simulator must use POSIX `/` string handling so Windows and Linux behave identically.
3. **No Placeholders or Fake Outputs**: Every UI control must invoke a real Rust command, and every simulated command must compute output from the VFS and simulated OS runtime.
4. **Keep Modules Focused**: Prefer focused, well-documented modules over monolithic files.
5. **Externalized Curriculum**: All lessons belong in `content/lessons/*.json`, validated by the academy schema test suite.

## Development Setup

### Prerequisites
- Rust stable (1.80+ recommended)
- Node.js 20+ and npm
- Platform prerequisites for [Tauri v2](https://v2.tauri.app/start/prerequisites/)

### Build & Test Commands

```bash
# Run Rust checks and full workspace tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build frontend
cd frontend
npm ci
npm run typecheck
npm run build
```

## Pull Request Process

1. Fork the repository and create a branch from `main` (e.g. `feat/awk-printf-format` or `lesson/systemd-timers`).
2. Add or update unit/integration tests covering your change.
3. Ensure `cargo fmt`, `cargo clippy`, `cargo test --workspace`, and frontend typecheck/build pass cleanly.
4. Update `CHANGELOG.md` under `[Unreleased]` if your change affects users.
5. Open a pull request using the PR template.

## Adding a New Lesson

1. Open the matching curriculum file in `content/lessons/`.
2. Include all 10 required fields: `explanation`, `why_it_exists`, `syntax`, `examples`, `exercises`, `hints`, `expected_output`, `common_mistakes`, `challenge`, and `assessment`.
3. Run `cargo test -p nexshell-academy` — the completeness test validates every lesson automatically.
