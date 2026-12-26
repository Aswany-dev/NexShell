<div align="center">
  <img src="assets/branding/nexshell-logo.svg" alt="NexShell Logo" width="112" height="112" />
  <h1>NexShell</h1>
  <p><strong>A lightweight, pure-Rust Linux terminal simulator and interactive command-line learning platform.</strong></p>

  <p>
    <a href="https://github.com/Aswany-dev/NexShell/actions/workflows/ci.yml"><img src="https://github.com/Aswany-dev/NexShell/actions/workflows/ci.yml/badge.svg" alt="CI Status" /></a>
    <a href="https://github.com/Aswany-dev/NexShell/releases/latest"><img src="https://img.shields.io/github/v/release/Aswany-dev/NexShell?color=10b981&label=Release" alt="Latest Release" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-06b6d4.svg" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/Rust-2021%20Edition-orange?logo=rust" alt="Rust" />
    <img src="https://img.shields.io/badge/Desktop-Tauri%20v2-24C8DB?logo=tauri" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20Linux-1e293b" alt="Platforms" />
    <img src="https://img.shields.io/badge/i18n-English%20%7C%20%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9%20RTL-10b981" alt="Localization" />
  </p>

  <p>
    <a href="#demo">Demo</a> ·
    <a href="#features">Features</a> ·
    <a href="#comparison">Comparison</a> ·
    <a href="#screenshots">Screenshots</a> ·
    <a href="#distributions">Distributions</a> ·
    <a href="#learning-academy">Academy</a> ·
    <a href="#installation">Installation</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#documentation">Docs</a>
  </p>

  <br />
  <img src="docs/screenshots/nexshell-demo.gif" alt="NexShell Interactive Walkthrough" width="900" />
</div>

---

> **Important Transparency Note:** NexShell is **not** a real Linux operating system, virtual machine, WSL instance, or Linux kernel. It is a **pure-Rust simulation environment** with its own host-isolated virtual filesystem, POSIX/Bash parser and interpreter, simulated OS runtime, and interactive learning academy. User-entered commands **never** execute on the host operating system (`std::process::Command` is never imported or invoked anywhere in the simulation crates, verified statically by `isolation_tests.rs`).

---

## Why NexShell?

Most beginners either get overwhelmed setting up VirtualBox/WSL just to practice `chmod` and `grep`, or get stuck on static web quizzes with no real filesystem state. **NexShell** bridges the gap: it launches in under 3 ms, uses ~3.4 MiB idle RSS on the simulation engine, works 100% offline, explains every command and mistake *as you type*, and verifies real multi-command workflows safely inside an isolated virtual Linux environment.

---

<a id="comparison"></a>
## Feature Comparison

| Feature | **NexShell** | Traditional VM (VirtualBox/VMware) | WSL / Docker Container | Web-Only Quiz Sites |
| ------- | ------------ | ---------------------------------- | ---------------------- | ------------------- |
| **Startup Time** | **< 3 ms** (engine) | 15–60 s | 1–5 s | Browser dependent |
| **Idle Memory** | **~3.4 MiB** (engine) | 2–4 GiB | 300 MiB–1 GiB | Browser tab |
| **Setup & Host Risk** | **Zero VMs, 100% isolated** | ISO downloads & disk images | Hypervisor / daemon setup | Safe, no local state |
| **Real Linux Kernel** | **No** (pure-Rust simulation) | **Yes** | **Yes** | Usually partial/simulated |
| **Learn While Typing & Token Breakdowns** | **Built-in** (`chmod 755`, flags, VFS checks) | None | None | Rarely |
| **Smart Error Explanations** | **Built-in** (toggleable Learn/Pro Mode) | Raw stderr only | Raw stderr only | Static hints |
| **Visual Explorer ↔ Live Terminal Sync** | **Yes** (shared canonical VFS) | Separate GUI | Requires extra tooling | No |
| **Structured Academy & Auto-Grading** | **12 tracks, 30 lessons, 8 scenarios + custom** | None | None | Varies |
| **Bash Step-by-Step Trace Debugger** | **Built-in** (`Ctrl+7`) | Manual `bash -x` | Manual `bash -x` | No |
| **Snapshots & Dangerous-Command Backups** | **Manual + Automatic** | Full GB disk snapshots | Image/volume commits | No |
| **Sandboxed Plugins & Offline Docs** | **Plugin API v1.0 + 100% offline docs** | N/A | N/A | Requires internet |
| **Arabic RTL & English Localization** | **Full RTL chrome + LTR terminal** | OS locale only | OS locale only | Rare |
| **Signed Incremental Updates** | **Ed25519 + SHA-256 (97%+ saved)** | Full OS updates | Full image pulls | Auto (cloud) |

---

## Features

- **Pure-Rust Simulation Engine**: Zero VMs, zero Docker, zero WSL, sub-3 ms startup, and ~3.4 MiB idle RSS (see [docs/BENCHMARKS.md](docs/BENCHMARKS.md)).
- **Proper Shell Interpreter**: Quote-aware lexer, recursive-descent AST parser, and evaluator supporting single/double quotes, backslash escapes, environment variables (`$VAR`, `${VAR}`, `$?`), integer arithmetic `$((...))`, command substitution `$(...)`, VFS glob expansion, redirections (`>`, `>>`, `<`, `2>`, `2>&1`, `&>` honoring `/dev/null`), pipelines (`|`), logical chains (`&&`, `||`, `;`), and Bash scripting (`if`/`elif`/`else`/`fi`, `for`, `while`, functions, `local`, `return`, positional args `$1..$n`/`$#`) with loop, recursion, function-depth, and 2 MiB output safety guards plus step-by-step trace debugging.
- **Persistent Virtual Linux Filesystem (`nexshell-vfs`)**: Pure POSIX `/` path semantics across Windows 10/11 and Linux, root traversal clamping, octal & symbolic `chmod`, ownership (`chown`/`chgrp`), hidden dotfiles, symbolic links with loop detection, `/dev/*`, `/proc/*`, `/sys/*` virtual nodes, binary-safe persistence (including real in-memory `.tar.gz` archives), and one-click reset.
- **<!-- BEGIN:COMMAND_COUNT -->98<!-- END:COMMAND_COUNT --> Documented Linux Commands**: <!-- BEGIN:COMMAND_BREAKDOWN -->98 canonical commands (9 aliases, 107 total invocable: 63 implemented, 6 partial, 29 simulated)<!-- END:COMMAND_BREAKDOWN -->. From `pwd`, `ls`, `mkdir`, and `cat` through `find`, `grep`, `chmod`, `ps`, `kill`, `tar`/`gzip`, `awk`, `sed`, `xargs`, `systemctl`, `journalctl`, simulated networking (`curl`, `wget`, `ssh`, `ping`, `ip`, `ss`, `dig`, `nmap` lab-only), and distro-enforced package managers (`apt`, `apt-get`, `dpkg`, `pacman`, `yay`, `dnf`). See [docs/COMMANDS.md](docs/COMMANDS.md).
- **Learn While Typing, Smart Errors & Context-Aware Autocomplete**: Real-time syntax highlighting, registry-powered contextual hints and interactive token breakdowns (`chmod` octal/symbolic bits, `chown`, combined flags, operators, live VFS file checks), parent-aware error diagnosis with root cause, suggested fix, related commands, and Academy lesson links (toggleable **Educational** / **Standard**), and `Tab` / `Ctrl+Space` autocomplete active in both **Learn Mode** and **Pro Mode** (`Ctrl+Shift+M`).
- **Bash Scripting Playground & Analytics Dashboard**: Dedicated **Scripts** workspace (`Ctrl+7`) with VFS script management (`~/scripts`), 8 runnable templates, executable saving (`+x`), step-by-step trace debugger, and live variable inspector. Practical-exercise-driven `SkillLevel` mastery (`Beginner → Intermediate → Advanced → Mastered`), 14-day activity chart, 12-track progress overview, actionable recommendations, weak-area detection, challenge timing history, and 19 achievements.
- **Visual Filesystem Explorer, Split Panes & Multi-Tab Shell**: Live VFS-backed Explorer panel (`Ctrl+Shift+E` / `Ctrl+B`) with tree navigation, dotfiles toggle, CRUD, inline rename/delete, search, metadata inspector, and text preview/editing; multi-tab terminals (`Ctrl+Shift+T`/`W`), inline tab renaming (`F2`), vertical (`Ctrl+Shift+D`) and horizontal (`Ctrl+Shift+H`) split panes, shared live environment across tabs, and per-distro session restoration.
- **Snapshots & Restore, Improved Distros & Localization (EN / العربية RTL)**: Save/restore full environment snapshots (VFS metadata/permissions, packages, services, processes) manually or automatically before recursive commands (`rm -r`, `chmod -R`, `chown -R`, `chgrp -R`, redirects to `/etc/`) and resets; enriched distro profiles with simulated repos, configs, default dirs, tools, and recommended scenarios; and zero-dependency **English & Arabic** localization with full RTL layout mirroring while keeping Linux commands, prompts, and `stderr` strictly LTR.
- **Custom Challenges, Sandboxed Plugins & Offline Docs Center**: Author and share custom scenarios via v1.0 JSON ([docs/CUSTOM_CHALLENGES.md](docs/CUSTOM_CHALLENGES.md)); extend NexShell safely via declarative Plugin API v1.0 manifests ([docs/PLUGINS.md](docs/PLUGINS.md)) with explicit permissions, collision prevention, and `/tmp/`/`~/` write sandboxing (3 bundled samples); and browse commands, flags, common errors, related commands, lesson links, 8 offline guides, and plugin modules 100% offline.
- **Hardened Ed25519-Signed Incremental GitHub Updater**: Downloads **only** changed/added files over HTTPS (verified `8,005 / 279,014` bytes = **97.13% bandwidth saved** in our `v1.0.0 → v1.0.1` E2E test — see [docs/INCREMENTAL_UPDATE_VERIFICATION.md](docs/INCREMENTAL_UPDATE_VERIFICATION.md)), requires mandatory Ed25519 verification against an embedded public key, validates byte size, SHA-256 hashes, relative paths, and staging integrity, logs to `update-install.log`, protects user data (`progress.json`, `settings.json`, `session_*.json`, `snapshots/`, `plugins/`, `custom_challenges.json`, VFS snapshots), and rolls back automatically on failure.

---

<a id="screenshots"></a>
## Screenshots

All screenshots below are captured directly from the live React UI connected to the real Rust simulation engine via `scripts/capture_screenshots.py`.

### Terminal Workspace, Learn While Typing & Smart Context
Real-time ANSI terminal output (`neofetch`, colored `ls -la`), live `chmod 755 script.sh` octal permission breakdown (7/5/5), quick Snapshot button, Learn/Pro mode toggle, and live achievement notifications.

![NexShell Terminal Workspace with Learn While Typing](docs/screenshots/terminal-workspace.png)

### Visual Filesystem Explorer & Split Terminal Panes
Live virtual filesystem tree (`Ctrl+Shift+E`) with bidirectional terminal sync, metadata inspector, inline file preview/edit, and side-by-side vertical split panes (`Ctrl+Shift+D`).

![NexShell Visual Filesystem Explorer and Split Panes](docs/screenshots/vfs-explorer-split.png)

### Interactive Learning Academy — 12 Tracks & 30 Lessons
Externalized JSON curriculum covering Linux Fundamentals through Professional Linux Workflows, with 10-field lessons, syntax references, real examples, interactive labs, and graded assessments.

![NexShell Interactive Learning Academy](docs/screenshots/academy-lesson.png)

### Realistic Linux Challenges & Custom Challenge Creator
8 realistic multi-command troubleshooting scenarios plus a visual Custom Challenge Creator modal with v1.0 JSON import/export.

![NexShell Realistic Linux Challenges](docs/screenshots/academy-challenges.png)

### Learning Analytics & Command Mastery Dashboard
6-KPI analytics dashboard featuring Overall Proficiency %, XP/Level, Daily Goal, Streak, Curriculum progress, recommended next steps, 14-day activity bar chart, and 12-track progress.

![NexShell Learning Analytics Dashboard](docs/screenshots/progress-dashboard.png)

### Enhanced Distribution Profiles & Snapshots
5 distinct simulated Linux profiles with repositories, distro-specific config files, default directories, available tools, recommended lessons/challenges, and a dedicated Snapshots & Restore tab.

![NexShell Distribution Profiles](docs/screenshots/distro-selector.png)

### Bash Scripting Playground & Step-by-Step Debugger
Edit, save (`+x` into `~/scripts`), run, and step-debug simulated Bash functions, `local` scoping, conditionals, loops, and `$((...))` arithmetic with a live variable inspector.

![NexShell Bash Scripting Playground](docs/screenshots/bash-playground.png)

### Arabic & English RTL Localization
Full Arabic RTL interface mirroring and Arabic command summaries while keeping every Linux command, prompt, path, syntax hint, and `stderr` strictly LTR.

![NexShell Arabic RTL Mode](docs/screenshots/arabic-rtl.png)

### Ed25519-Verified Incremental Update Notification
Real Ed25519-verified `v1.0.0 → v1.0.1` update modal displaying a 3-file diff (9 unchanged, 98% bandwidth saved) and release notes extracted from `CHANGELOG.md`.

![NexShell Verified Incremental Update Modal](docs/screenshots/update-notification.png)

---

## Distributions

Switch effortlessly between 5 distinct simulated profiles sharing the same Rust simulation core. Each keeps its own isolated persistent virtual filesystem, distro configs, repositories, and enforced package manager:

| Distribution | Version | Default User | Shell | Package Manager | Prompt Style |
| ------------ | ------- | ------------ | ----- | --------------- | ------------ |
| **Ubuntu** | `24.04.2 LTS` | `learner` | `bash` | `apt`, `apt-get`, `dpkg` | `learner@ubuntu-sim:~$` |
| **Kali Linux** | `2026.1` | `kali` | `zsh` | `apt`, `apt-get`, `dpkg` | Two-line `┌──(kali㉿kali-sim)-[~]` |
| **Arch Linux** | `Rolling` | `archuser` | `bash` | `pacman`, `yay` | `[archuser@arch-sim ~]$` |
| **Debian** | `13 (trixie)` | `debian` | `bash` | `apt`, `apt-get`, `dpkg` | `debian@debian-sim:~$` |
| **Fedora** | `42` | `fedora` | `bash` | `dnf` | `[fedora@fedora-sim ~]$` |

---

## Learning Academy

NexShell organizes **30 externalized JSON lessons** across **12 structured learning tracks** ([`content/lessons/`](content/lessons/)) alongside **8 realistic multi-command challenge scenarios** ([`content/challenges/scenarios.json`](content/challenges/scenarios.json)):

| # | Track | Difficulty | Focus |
| - | ----- | ---------- | ----- |
| **1** | Linux Fundamentals | Beginner | Shell intro, help pages, identity, creating files |
| **2** | Filesystem Mastery | Beginner | FHS layout, file ops, dotfiles, symlinks, `find` |
| **3** | Permissions & Ownership | Intermediate | `chmod`, `chown`/`chgrp`, `umask`, least privilege |
| **4** | Shell Navigation | Beginner | Relative/absolute paths, `cd -`, wildcards & globs |
| **5** | Package Management | Intermediate | `apt`, `dpkg`, `pacman`, `dnf` lifecycle & audits |
| **6** | Process Management | Intermediate | `ps`, signals (`SIGTERM`/`SIGKILL`), `kill`/`pkill` |
| **7** | System Administration | Intermediate | Users, `sudo`, `systemctl`, `journalctl`, storage & `tar` |
| **8** | Networking | Intermediate | `ip`, `ss`, `ping`, `dig`, `curl`, simulated HTTP/SSH |
| **9** | Bash Scripting | Advanced | Variables, conditionals, loops, functions, `local`, `$((...))` |
| **10** | Advanced Command-Line Tools | Advanced | Redirection, pipelines, env vars, `grep`/`sed`/`awk`/`xargs` |
| **11** | Linux Troubleshooting | Professional | Service outages, auth forensics, disk & network triage |
| **12** | Professional Linux Workflows | Professional | Release scripts, backup pipelines, operational hygiene |

---

## Installation

Download the latest signed build from [GitHub Releases](https://github.com/Aswany-dev/NexShell/releases/latest):

| Platform | Package | Notes |
| -------- | ------- | ----- |
| **Windows 10 / 11 Installer** | `NexShell-v1.0.0-windows-x64-setup.exe` | NSIS per-user installer |
| **Windows 10 / 11 Portable** | `NexShell-v1.0.0-windows-x64-portable.zip` | Extract and run `nexshell.exe` |
| **Linux x64** | `NexShell-v1.0.0-linux-x64.tar.gz` | Extract and run `./nexshell` |

### Verifying Downloads

```bash
# Linux
sha256sum -c SHA256SUMS-linux.txt

# Windows (PowerShell)
Get-FileHash .\NexShell-v1.0.0-windows-x64-setup.exe -Algorithm SHA256
```

Compare against `SHA256SUMS.txt` / `SHA256SUMS-linux.txt` attached to each release.

---

<a id="architecture"></a>
## Architecture

```mermaid
flowchart LR
    UI["React 19 + TypeScript UI\n(EN / Arabic RTL, Split Panes, Explorer)"] -->|"Tauri IPC"| HOST["AppState\n(Shared Live VFS, Snapshots, Plugins)"]
    HOST --> SHELL["nexshell-shell\n(Lexer, AST Parser, Evaluator, Plugins v1.0)"]
    SHELL --> REG["Command Registry\n(Pure Rust Handlers)"]
    SHELL --> VFS["nexshell-vfs\n(Isolated POSIX Root '/')"]
    HOST --> ACAD["nexshell-academy\n(12 Tracks, Verifier, Assistant, Analytics)"]
    HOST --> UPD["nexshell-updater\n(Ed25519 Signed Incremental Updates)"]
    VFS -.->|"Atomic JSON snapshots"| DATA["Local User Data\n(Never overwritten by updates)"]
```

| Path | Description |
| ---- | ----------- |
| [`crates/nexshell-vfs`](crates/nexshell-vfs) | Persistent arena-backed POSIX virtual filesystem |
| [`crates/nexshell-distro`](crates/nexshell-distro) | 5 distribution profiles (repos, configs, dirs, tools), package catalogs & VFS bootstrapper |
| [`crates/nexshell-shell`](crates/nexshell-shell) | Lexer, AST parser, evaluator, functions/trace debugger, Plugin API v1.0, runtime, registry & <!-- BEGIN:COMMAND_COUNT -->98<!-- END:COMMAND_COUNT --> commands |
| [`crates/nexshell-academy`](crates/nexshell-academy) | Lazy curriculum loader (12 tracks / 30 lessons / 8 scenarios), custom challenge v1.0 schema, live verifier, command DB, assistant & practical mastery/analytics |
| [`crates/nexshell-updater`](crates/nexshell-updater) | Hardened Ed25519-signed file-level incremental updater & `nexshell-manifest-gen` CLI |
| [`crates/nexshell-preview`](crates/nexshell-preview) | Dev-only `tiny_http` bridge wrapping `AppState` for UI verification & screenshot capture |
| [`src-tauri`](src-tauri) | Tauri v2 desktop host (`nexshell-desktop`) |
| [`frontend`](frontend) | Lightweight React 19 + TypeScript + Vite UI (~127 KB gzipped JS) |
| [`content/lessons`](content/lessons) | Externalized JSON curriculum (6 core levels + level-7 track expansions = 30 lessons) |
| [`content/challenges`](content/challenges) | 8 realistic multi-command Linux challenge scenarios |

---

## Building from Source

### Prerequisites
- Rust stable (1.80+)
- Node.js 22+ and npm
- [Tauri v2 system prerequisites](https://v2.tauri.app/start/prerequisites/) (on Ubuntu: `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf pkg-config`)

### Commands

```bash
# Clone the repository
git clone https://github.com/Aswany-dev/NexShell.git
cd NexShell

# Install, lint, typecheck & build frontend
npm --prefix frontend ci
npm --prefix frontend run lint
npm --prefix frontend run typecheck
npm --prefix frontend run build

# Run formatting, clippy, all workspace tests & registry doc verification
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p nexshell-shell --bin nexshell-docgen -- --check
python3 scripts/validate_changelog.py --tag v1.0.0

# Build desktop binary and release manifest generator
cargo build --release -p nexshell-desktop
cargo build --release --bin nexshell-manifest-gen
```

---

<a id="documentation"></a>
## Documentation

- [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md) — Visual identity, library evaluation, Obsidian/Daylight tokens, motion, audio, and accessibility guidelines
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — Crate boundaries, execution pipeline, isolation guarantees, and runtime caps
- [docs/COMMANDS.md](docs/COMMANDS.md) — Auto-generated reference for all 98 canonical commands and 9 aliases
- [docs/BENCHMARKS.md](docs/BENCHMARKS.md) — Reproducible release-mode performance & memory benchmarks
- [docs/CUSTOM_CHALLENGES.md](docs/CUSTOM_CHALLENGES.md) — Custom Challenge Format v1.0 schema and import/export guide
- [docs/PLUGINS.md](docs/PLUGINS.md) — Sandboxed Plugin API v1.0 manifest specification and permissions model
- [docs/UPDATER.md](docs/UPDATER.md) — Hardened Ed25519 incremental update protocol and key management
- [docs/INCREMENTAL_UPDATE_VERIFICATION.md](docs/INCREMENTAL_UPDATE_VERIFICATION.md) — End-to-end `v1.0.0 → v1.0.1` 3-file download & rollback verification report
- [docs/RELEASING.md](docs/RELEASING.md) — Semantic versioning strategy, signing keys, CI gate, and release checklist

---

## Security & Privacy

- Zero host command execution or arbitrary network sockets.
- Strict POSIX path clamping inside virtual root `/`.
- Mandatory Ed25519 signature verification and SHA-256 integrity checks on updates.
- All learning progress, snapshots, plugins, custom challenges, and virtual filesystems stay **100% local**.
- See [SECURITY.md](SECURITY.md) for our threat model and private vulnerability reporting process.

## Contributing

Contributions — new simulated commands, parser fixes, lessons, plugins, and translations — are warmly welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and our [Code of Conduct](CODE_OF_CONDUCT.md).

## License

Released under the [MIT License](LICENSE). Copyright © 2026 Aswany-dev and NexShell Contributors.
