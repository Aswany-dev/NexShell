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
- **Proper Shell Interpreter**: Quote-aware lexer, recursive-descent AST parser, and evaluator supporting single/double quotes, backslash escapes, environment variables (`$VAR`, `${VAR}`, `$?`), integer arithmetic `$((...))`, command substitution `$(...)`, VFS glob expansion, redirections (`>`, `>>`, `<`, `2>`, `2>&1`, `&>` honoring `/dev/null`), pipelines (`|`), logical chains (`&&`, `||`, `;`), and Bash scripting (`if`/`elif`/`else`/`fi`, `for`, `while`, functions, `local`, `return`, positional args `$1..$n`/`$#`) with loop, recursion, function-depth, and 2 MiB output safety guards plus step-by-step trace debugging.
- **Persistent Virtual Linux Filesystem (`nexshell-vfs`)**: Pure POSIX `/` path semantics across Windows 10/11 and Linux, root traversal clamping, octal & symbolic `chmod`, ownership (`chown`/`chgrp`), hidden dotfiles, symbolic links with loop detection, `/dev/*`, `/proc/*`, `/sys/*` virtual nodes, binary-safe persistence (for real in-memory `.tar.gz` archives), and one-click environment reset.
- **<!-- BEGIN:COMMAND_COUNT -->98<!-- END:COMMAND_COUNT --> Documented Linux Commands**: <!-- BEGIN:COMMAND_BREAKDOWN -->98 canonical commands (9 aliases, 107 total invocable: 63 implemented, 6 partial, 29 simulated)<!-- END:COMMAND_BREAKDOWN -->. From `pwd`, `ls`, `mkdir`, and `cat` through `find`, `grep`, `chmod`, `ps`, `kill`, `tar`/`gzip`, `awk`, `sed`, `xargs`, `systemctl`, `journalctl`, simulated networking (`curl`, `wget`, `ssh`, `ping`, `ip`, `ss`, `dig`, `nmap` lab-only), and distro-enforced package managers (`apt`, `apt-get`, `dpkg`, `pacman`, `yay`, `dnf`). See [docs/COMMANDS.md](docs/COMMANDS.md).
- **Learn While Typing, Smart Errors & Advanced Autocomplete**: Real-time syntax highlighting, registry-powered contextual hints and interactive token breakdowns (including `chmod` octal/symbolic bits, `chown`, combined flags, operators, and live VFS file checks), parent-aware error diagnosis with root cause, suggested fix, related commands, and Academy lesson links (toggleable **Educational** / **Standard**), and context-aware `Tab` / `Ctrl+Space` autocomplete (directories-only for `cd`, live `systemctl` units, distro packages, `kill` PIDs, `${VAR}`, and history) active in both **Learn Mode** and **Pro Mode** (`Ctrl+Shift+M`).
- **Bash Scripting Playground & Analytics Dashboard**: Dedicated **Scripts** workspace (`Ctrl+7`) with VFS script management (`~/scripts`), 8 runnable templates, executable saving (`+x`), step-by-step trace debugger, and live variable inspector. Practical-exercise-driven `SkillLevel` mastery (`Beginner → Intermediate → Advanced → Mastered`), 14-day activity bar chart, 12-track progress overview, actionable recommendations, weak-area detection, challenge timing history, and 19 achievements.
- **Live Visual Filesystem Explorer & Desktop UX (Tauri v2 + React 19 + TypeScript)**: 6 terminal color themes (`NexShell Dark`, `Ubuntu Yaru`, `Kali Tactical`, `Arch Nord`, `Gruvbox Dark`, `Catppuccin Mocha`), live VFS-backed Explorer panel (`Ctrl+Shift+E` / `Ctrl+B`) with tree navigation, hidden dotfiles toggle, CRUD, inline rename/delete, search, metadata inspector, and text preview/editing; multi-tab terminals (`Ctrl+Shift+T`/`W`), inline tab renaming (`F2`), vertical (`Ctrl+Shift+D`) and horizontal (`Ctrl+Shift+H`) split panes, shared live environment across tabs, per-distro session restoration, and Settings with shortcut table and Progress Export/Import.
- **Snapshots & Restore, Improved Distros & Localization (EN / العربية RTL)**: Save/restore full virtual environment snapshots (VFS metadata/permissions, packages, services, processes) manually or automatically before recursive commands (`rm -r`, `chmod -R`, `chown -R`, `chgrp -R`, redirects to `/etc/`) and filesystem resets; enriched distro profiles with simulated repos, config files, directories, tools, and recommended scenarios; and zero-dependency **English & Arabic** localization with full RTL layout mirroring while keeping Linux commands, prompts, and `stderr` strictly LTR.
- **Custom Challenges, Sandboxed Plugins & Offline Docs Center**: Author and share custom scenarios via the v1.0 JSON format ([docs/CUSTOM_CHALLENGES.md](docs/CUSTOM_CHALLENGES.md)); extend the terminal safely via declarative Plugin API v1.0 manifests ([docs/PLUGINS.md](docs/PLUGINS.md)) with explicit permissions, collision prevention, and `/tmp/`/`~/` write sandboxing (3 bundled samples included); and browse commands, flags, common errors, related commands, lesson links, 8 offline guides, and plugin modules 100% offline.
- **Hardened File-Level Incremental GitHub Updater**: Downloads only changed/added files over HTTPS, requires **mandatory Ed25519 signature verification** against an embedded public key, validates exact byte size, SHA-256 hashes, relative paths, and staging integrity (rejecting unexpected files), records an installation audit log (`update-install.log`), strictly preserves user data (`progress.json`, `settings.json`, `session_*.json`, `snapshots/`, `plugins/`, `custom_challenges.json`, VFS snapshots), and rolls back automatically on failure.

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

NexShell organizes **30 externalized JSON lessons** across **12 structured learning tracks** (6 core levels + level-7 track specializations under [`content/lessons/`](content/lessons/)) alongside **8 realistic multi-command challenge scenarios** ([`content/challenges/scenarios.json`](content/challenges/scenarios.json)):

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

Every lesson contains all 10 elements: **explanation**, **why it exists**, **formal syntax**, **real examples**, **interactive terminal exercises**, **progressive hints**, **expected output**, **common mistakes**, an unguided **practical challenge**, and a graded **completion assessment**. Every realistic scenario supports multiple valid command sequences, tracks hints & completion time, and unlocks a post-completion **Solution Walkthrough**.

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
| [`crates/nexshell-shell`](crates/nexshell-shell) | Lexer, AST parser, evaluator, functions/trace debugger, runtime, registry & <!-- BEGIN:COMMAND_COUNT -->98<!-- END:COMMAND_COUNT --> commands |
| [`crates/nexshell-academy`](crates/nexshell-academy) | Lazy curriculum loader (12 tracks / 30 lessons / 8 scenarios), live verifier, command DB, assistant & practical mastery/analytics |
| [`crates/nexshell-updater`](crates/nexshell-updater) | Secure file-level incremental updater & `nexshell-manifest-gen` CLI |
| [`crates/nexshell-preview`](crates/nexshell-preview) | Dev-only `tiny_http` bridge wrapping `AppState` for UI verification |
| [`src-tauri`](src-tauri) | Tauri v2 desktop app (`nexshell-desktop`) |
| [`frontend`](frontend) | Lightweight React 19 + TypeScript + Vite UI (~106 KB gzipped JS) |
| [`content/lessons`](content/lessons) | Externalized JSON curriculum (6 core levels + level-7 track expansions = 30 lessons) |
| [`content/challenges`](content/challenges) | 8 realistic multi-command Linux challenge scenarios |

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
