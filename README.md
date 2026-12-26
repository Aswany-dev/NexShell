<div align="center">
  <img src="assets/branding/nexshell-logo.svg" alt="NexShell Logo" width="112" height="112" />
  <h1>NexShell</h1>
  <p><strong>A lightweight, pure-Rust Linux terminal simulator and interactive command-line learning desktop environment.</strong></p>

  <p>
    <a href="https://github.com/Aswany-dev/NexShell/actions/workflows/ci.yml"><img src="https://github.com/Aswany-dev/NexShell/actions/workflows/ci.yml/badge.svg" alt="CI Status" /></a>
    <a href="https://github.com/Aswany-dev/NexShell/releases/latest"><img src="https://img.shields.io/github/v/release/Aswany-dev/NexShell?color=10b981&label=Release" alt="Latest Release" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-06b6d4.svg" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/Rust-2021%20Edition-orange?logo=rust" alt="Rust" />
    <img src="https://img.shields.io/badge/Desktop-Tauri%20v2-24C8DB?logo=tauri" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20Linux-1e293b" alt="Platforms" />
  </p>

  <p>
    <a href="#features">Features</a> ·
    <a href="#screenshots">Screenshots</a> ·
    <a href="#distributions">Distributions</a> ·
    <a href="#learning-academy">Academy</a> ·
    <a href="#installation">Installation</a> ·
    <a href="#incremental-updates">Updates</a> ·
    <a href="#building-from-source">Build</a>
  </p>
</div>

---

> **Important Transparency Note:** NexShell is **not** a real Linux operating system, virtual machine, WSL instance, or Linux kernel. It is a **pure-Rust simulation environment** with its own host-isolated virtual filesystem, POSIX/Bash parser and interpreter, simulated OS runtime, and educational engine. User-entered commands **never** execute on the host operating system (`std::process::Command` is never imported or invoked anywhere in the simulation crates).

---

## Screenshots

### Terminal Workspace, Intelligent Assistant & Live Lesson Dock
Real-time ANSI terminal output (`neofetch`, colored `ls -la`), Damerau-Levenshtein typo diagnosis (`sl` → `ls` with clickable fix), live syntax & argument hints (`chmod [OPTIONS] MODE FILE...`), and automatic interactive lab verification.

![NexShell Terminal Workspace with Assistant and Lesson Dock](docs/screenshots/terminal-workspace.png)

### Interactive Learning Academy (6 Levels · 24 Lessons)
Externalized JSON curriculum covering Linux Foundations through Professional Incident Labs, with explanations, rationale, syntax specs, examples, interactive lab launchers, common mistakes, challenges, and completion assessments.

![NexShell Interactive Learning Academy](docs/screenshots/academy-lesson.png)

### Learning Progress, Command Mastery & Achievements
Local-first XP, levels, daily XP goals, streak tracking, per-command mastery matrix (with "Needs Practice" detection), and 16 unlockable achievements — shown here with the **Kali Linux** distribution profile active.

![NexShell Learning Progress and Mastery Dashboard](docs/screenshots/progress-dashboard.png)

---

## Features

- **Pure-Rust Simulation Engine**: Zero VMs, zero Docker, zero WSL, sub-3 ms startup, and ~3.4 MiB idle RSS (see [docs/BENCHMARKS.md](docs/BENCHMARKS.md)).
- **Proper Shell Interpreter**: Quote-aware lexer, recursive-descent AST parser, and evaluator supporting single/double quotes, backslash escapes, environment variables (`$VAR`, `${VAR}`, `$?`), command substitution `$(...)`, VFS glob expansion, redirections (`>`, `>>`, `<`, `2>`, `2>&1`, `&>` honoring `/dev/null`), pipelines (`|`), logical chains (`&&`, `||`, `;`), and Bash control flow (`if`/`elif`/`else`/`fi`, `for`, `while`) with loop, recursion, and 2 MiB output safety guards.
- **Persistent Virtual Linux Filesystem (`nexshell-vfs`)**: Pure POSIX `/` path semantics across Windows 10/11 and Linux, root traversal clamping, octal & symbolic `chmod`, ownership (`chown`/`chgrp`), hidden dotfiles, symbolic links with loop detection, `/dev/*`, `/proc/*`, `/sys/*` virtual nodes, binary-safe persistence (for real in-memory `.tar.gz` archives), and one-click environment reset.
- **<!-- BEGIN:COMMAND_COUNT -->98<!-- END:COMMAND_COUNT --> Documented Linux Commands**: <!-- BEGIN:COMMAND_BREAKDOWN -->98 canonical commands (9 aliases, 107 total invocable: 63 implemented, 6 partial, 29 simulated)<!-- END:COMMAND_BREAKDOWN -->. From `pwd`, `ls`, `mkdir`, and `cat` through `find`, `grep`, `chmod`, `ps`, `kill`, `tar`/`gzip`, `awk`, `sed`, `xargs`, `systemctl`, `journalctl`, simulated networking (`curl`, `wget`, `ssh`, `ping`, `ip`, `ss`, `dig`, `nmap` lab-only), and distro-enforced package managers (`apt`, `apt-get`, `dpkg`, `pacman`, `yay`, `dnf`). See [docs/COMMANDS.md](docs/COMMANDS.md).
- **Learn While Typing, Smart Errors & Advanced Autocomplete**: Real-time syntax highlighting, registry-powered contextual hints and interactive token breakdowns (including `chmod` octal/symbolic bits, `chown`, combined flags, operators, and live VFS file checks), parent-aware error diagnosis with root cause, suggested fix, related commands, and Academy lesson links (toggleable **Educational** / **Standard**), and context-aware `Tab` / `Ctrl+Space` autocomplete (directories-only for `cd`, live `systemctl` units, distro packages, `kill` PIDs, `${VAR}`, and history) active in both **Learn Mode** and **Pro Mode** (`Ctrl+Shift+M`).
- **Live Visual Filesystem Explorer & Desktop UX (Tauri v2 + React 19 + TypeScript)**: 6 terminal color themes (`NexShell Dark`, `Ubuntu Yaru`, `Kali Tactical`, `Arch Nord`, `Gruvbox Dark`, `Catppuccin Mocha`), live VFS-backed Explorer panel (`Ctrl+Shift+E` / `Ctrl+B`) with tree navigation, hidden dotfiles toggle, CRUD, inline rename/delete, search, metadata inspector, and text preview/editing; multi-tab terminals (`Ctrl+Shift+T`/`W`), inline tab renaming (`F2`), vertical (`Ctrl+Shift+D`) and horizontal (`Ctrl+Shift+H`) split panes, shared live environment across tabs, per-distro session restoration, Command Reference Library with status filters, Distribution Switcher, Settings with shortcut table, and Progress Export/Import.
- **Hardened File-Level Incremental GitHub Updater**: Downloads only changed/added files over HTTPS, requires **mandatory Ed25519 signature verification** against an embedded public key, validates exact byte size, SHA-256 hashes, relative paths, and staging integrity (rejecting unexpected files), records an installation audit log (`update-install.log`), strictly preserves user data (`progress.json`, `settings.json`, `session_*.json`, VFS snapshots), and rolls back automatically on failure.

---

## Distributions

Switch effortlessly between 5 distinct simulated profiles sharing the same Rust simulation core. Each keeps its own isolated persistent virtual filesystem and enforces its native package manager:

| Distribution | Version | Default User | Shell | Package Manager | Prompt Style |
| ------------ | ------- | ------------ | ----- | --------------- | ------------ |
| **Ubuntu** | `24.04.2 LTS` | `learner` | `bash` | `apt`, `apt-get`, `dpkg` | `learner@ubuntu-sim:~$` |
| **Kali Linux** | `2026.1` | `kali` | `zsh` | `apt`, `apt-get`, `dpkg` | Two-line `┌──(kali㉿kali-sim)-[~]` |
| **Arch Linux** | `Rolling` | `archuser` | `bash` | `pacman`, `yay` | `[archuser@arch-sim ~]$` |
| **Debian** | `13 (trixie)` | `debian` | `bash` | `apt`, `apt-get`, `dpkg` | `debian@debian-sim:~$` |
| **Fedora** | `42` | `fedora` | `bash` | `dnf` | `[fedora@fedora-sim ~]$` |

---

## Learning Academy

All 24 lessons live as external JSON packs under [`content/lessons/`](content/lessons/) (lazy-loaded per level and incrementally updatable without rebuilding the binary):

| Level | Track | Lessons | Focus |
| ----- | ----- | ------- | ----- |
| **Level 1** | Linux Foundations | 4 | Terminal intro, navigation, files/directories, reading & `man` |
| **Level 2** | Filesystem Mastery | 4 | `cp`/`mv`/`rm`, hidden files & symlinks, `chmod` permissions, `chown` & `find` |
| **Level 3** | System Administration | 4 | Processes & signals, users/`sudo`, `systemctl`/`journalctl`, storage & `tar`/`gzip` |
| **Level 4** | Shell Power User | 4 | I/O redirection, pipelines & chaining, env vars & aliases, `grep`/`cut`/`sort`/`diff` |
| **Level 5** | Advanced Linux | 4 | `sed`/`awk`/`xargs`, Bash scripting, simulated networking & SSH, distro packages |
| **Level 6** | Professional Challenges | 4 | Web outage triage, auth.log forensics, disk/backup recovery, end-to-end release pipeline |

Every lesson contains all 10 elements: **explanation**, **why it exists**, **formal syntax**, **real examples**, **interactive terminal exercises**, **progressive hints**, **expected output**, **common mistakes**, an unguided **practical challenge**, and a graded **completion assessment**.

---

## Installation

Download the latest build from [GitHub Releases](https://github.com/Aswany-dev/NexShell/releases/latest):

- **Windows 10 / 11 Installer**: `NexShell-v1.0.0-windows-x64-setup.exe` (NSIS per-user installer)
- **Windows Portable**: `NexShell-v1.0.0-windows-x64-portable.zip` (extract and run `nexshell.exe`)
- **Linux x64**: `NexShell-v1.0.0-linux-x64.tar.gz`

Verify downloads using the published `SHA256SUMS.txt` file on each release page.

---

## Incremental Updates

NexShell checks `Aswany-dev/NexShell` GitHub Releases on startup (configurable in **Settings**) or on demand. Instead of re-downloading the entire executable for every lesson fix or patch:

1. Fetches `update-manifest.json` (and optional detached Ed25519 signature `update-manifest.json.sig`).
2. Re-hashes local files on disk to compute added, modified, deleted, and unchanged files.
3. Stages and SHA-256 verifies **only** changed/added files before touching live files.
4. Backs up replaced/deleted files and performs automatic full rollback if any step fails.
5. Leaves user data (`%APPDATA%/NexShell` / `~/.local/share/nexshell`) completely untouched.

For full protocol details, manifest schema, and signing instructions, see [docs/UPDATER.md](docs/UPDATER.md).

---

## Architecture

| Path | Description |
| ---- | ----------- |
| [`crates/nexshell-vfs`](crates/nexshell-vfs) | Persistent arena-backed POSIX virtual filesystem |
| [`crates/nexshell-distro`](crates/nexshell-distro) | 5 distribution profiles, package catalogs & VFS bootstrapper |
| [`crates/nexshell-shell`](crates/nexshell-shell) | Lexer, AST parser, evaluator, runtime, registry & <!-- BEGIN:COMMAND_COUNT -->98<!-- END:COMMAND_COUNT --> commands |
| [`crates/nexshell-academy`](crates/nexshell-academy) | Lazy curriculum loader, live verifier, command DB, assistant & XP/mastery |
| [`crates/nexshell-updater`](crates/nexshell-updater) | Secure file-level incremental updater & `nexshell-manifest-gen` CLI |
| [`crates/nexshell-preview`](crates/nexshell-preview) | Dev-only `tiny_http` bridge wrapping `AppState` for UI verification |
| [`src-tauri`](src-tauri) | Tauri v2 desktop app (`nexshell-desktop`) |
| [`frontend`](frontend) | Lightweight React 19 + TypeScript + Vite UI (~87 KB gzipped JS) |
| [`content/lessons`](content/lessons) | Externalized 6-level JSON curriculum (24 lessons) |

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for Mermaid diagrams of the execution pipeline and isolation boundary.

---

## Building from Source

### Prerequisites
- Rust stable (1.80+)
- Node.js 20+ and npm
- [Tauri v2 system prerequisites](https://v2.tauri.app/start/prerequisites/) (on Ubuntu: `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf pkg-config`)

### Commands

```bash
# Clone the repository
git clone https://github.com/Aswany-dev/NexShell.git
cd NexShell

# Install & build frontend
cd frontend
npm ci
npm run typecheck
npm run build
cd ..

# Run formatting, lints, and all Rust unit/integration tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build desktop binary and release manifest generator
cargo build --release -p nexshell-desktop
cargo build --release --bin nexshell-manifest-gen
```

---

## Security & Privacy

- Zero host command execution or arbitrary network sockets.
- Strict POSIX path clamping inside virtual root `/`.
- All learning progress, settings, and virtual filesystem snapshots stay **100% local**.
- See [SECURITY.md](SECURITY.md) for our threat model and private vulnerability reporting process.

## Contributing

Contributions — new simulated commands, parser fixes, lessons, and translations — are warmly welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and our [Code of Conduct](CODE_OF_CONDUCT.md).

## License

Released under the [MIT License](LICENSE). Copyright © 2026 Aswany-dev and NexShell Contributors.
