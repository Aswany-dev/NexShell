<div align="center">
  <img src="assets/branding/nexshell-logo.svg" alt="NexShell Logo" width="112" height="112" />
  <h1>NexShell</h1>
  <p><strong>Learn Linux commands safely through hands-on practice, real-time explanations, and smart spaced-repetition review.</strong></p>

  <p>
    <a href="https://github.com/Aswany-dev/NexShell/actions/workflows/ci.yml"><img src="https://github.com/Aswany-dev/NexShell/actions/workflows/ci.yml/badge.svg" alt="CI Status" /></a>
    <a href="https://github.com/Aswany-dev/NexShell/releases/latest"><img src="https://img.shields.io/github/v/release/Aswany-dev/NexShell?color=10b981&label=Release" alt="Latest Release" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-06b6d4.svg" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/Rust-2021%20Edition-orange?logo=rust" alt="Rust" />
    <img src="https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/React-19%20%2B%20TypeScript-3178C6?logo=react" alt="React 19 + TypeScript" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20Linux-1e293b" alt="Platforms" />
    <img src="https://img.shields.io/badge/i18n-English%20%7C%20%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9%20RTL-10b981" alt="Localization" />
  </p>

  <p>
    <a href="#quick-start">Quick Start</a> ·
    <a href="#features">Features</a> ·
    <a href="#comparison">NexShell vs. Traditional Terminal</a> ·
    <a href="#screenshots">Screenshots</a> ·
    <a href="#example-commands">Example Commands</a> ·
    <a href="#learning-roadmap">Learning Roadmap</a> ·
    <a href="#installation">Installation</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#contributing">Contributing</a>
  </p>
</div>

**NexShell is an interactive Linux terminal simulator and educational desktop application that helps beginners learn Linux commands through hands-on practice, guided lessons, challenges, and a safe simulated environment.**

Whether you are looking for a Linux command line simulator for Windows, a safe Linux sandbox for beginners, or a structured way to practice Bash commands interactively offline, NexShell lets you build real command-line muscle memory without setting up VirtualBox, WSL, or Docker—and without risking your host computer.

<div align="center">
  <img src="docs/screenshots/nexshell-demo.gif" alt="NexShell interactive Linux terminal simulator walkthrough" width="900" />
</div>

### At a Glance

- **What it does:** Simulates a multi-distro Linux terminal, persistent POSIX virtual filesystem, Bash scripting runtime, and interactive Learning Academy in a fast native desktop app.
- **Who it is for:** Beginners learning Linux from scratch, Windows users practicing Linux shell commands safely, students preparing for coursework or sysadmin fundamentals, and self-learners who want structured practice.
- **What you can learn:** Filesystem navigation (`pwd`, `ls`, `cd`), permissions (`chmod`, `chown`), text pipelines (`grep`, `sed`, `awk`, `sort`), process & service administration (`ps`, `kill`, `systemctl`, `journalctl`), package management (`apt`, `pacman`, `dnf`), archives (`tar`, `gzip`), simulated networking (`ip`, `ss`, `curl`, `dig`), and Bash scripting.
- **How to try it:** Download a Windows installer, Windows portable zip, or Linux archive from [GitHub Releases](https://github.com/Aswany-dev/NexShell/releases/latest)—no virtual machine or Linux installation required.

> **Safe Simulated Environment (Transparency Note):** NexShell uses a **pure-Rust simulated virtual filesystem and shell interpreter**, rather than executing arbitrary commands on your host operating system. It is **not** a Linux kernel, virtual machine, or WSL instance. User-entered commands never run on your computer (`std::process::Command` is never imported or called anywhere in the simulation crates, verified statically by `isolation_tests.rs`), and you can reset or snapshot the virtual filesystem at any time.

---

<a id="comparison"></a>
## NexShell vs. Traditional Linux Terminal

| Capability | **NexShell** | Traditional Linux Terminal | VM (VirtualBox / VMware) | Web-Only Quiz Sites |
| ---------- | ------------ | -------------------------- | ------------------------ | ------------------- |
| **Safe for Beginners** | **100% host-isolated sandbox** (snapshots & one-click reset) | Real host filesystem (mistakes can break files or configs) | Isolated, but heavy to configure and snapshot | Safe, but usually stateless |
| **Runs on Windows Without Setup** | **Native Windows 10/11 & Linux app** (no VM/WSL/Docker) | Requires Linux OS or WSL2 setup | Requires ISO download & hypervisor | Browser only |
| **Startup & Footprint** | **< 3 ms** engine startup · **~3.4 MiB** idle engine RSS | Instant on native Linux | 15–60 s boot · 2–4 GiB RAM | Requires internet |
| **Real Linux Kernel** | **No** (pure-Rust POSIX/Bash simulator) | **Yes** | **Yes** | Usually partial |
| **Learn While Typing** | **Live syntax & flag breakdowns** (`chmod 755`, pipes, VFS checks) | None | None | Rare |
| **Smart Error Diagnosis** | **Explains root cause & suggests fixes** (toggleable Learn/Pro Mode) | Raw `stderr` only | Raw `stderr` only | Static hints |
| **Guided Lessons & Auto-Grading** | **12 tracks, 30 lessons, 8 incident labs + custom challenges** | None | None | Varies |
| **Smart Learning Retention** | **Spaced-repetition memory checks** revisit older commands in future lessons | None | None | Rarely |
| **Visual Explorer ↔ Terminal Sync** | **Live split-pane VFS tree** synced with your shell | Separate file manager | Separate GUI | No |
| **Bash Step-by-Step Debugger** | **Built-in Playground** (`Ctrl+7`) with variable inspector | Manual `bash -x` | Manual `bash -x` | No |
| **Offline & Multilingual** | **100% offline** · **English & Arabic RTL** | OS locale | OS locale | Online only |

---

<a id="features"></a>
## Main Features

- **Safe Pure-Rust Linux Shell & Virtual Filesystem**: Practice real POSIX `/` paths, hidden dotfiles, symlinks, octal/symbolic permissions (`chmod`, `chown`), `/dev/null`, `/proc/*`, and binary-safe `.tar.gz` archives on Windows 10/11 or Linux with zero risk to host files.
- **<!-- BEGIN:COMMAND_COUNT -->107<!-- END:COMMAND_COUNT --> Documented Linux Commands**: <!-- BEGIN:COMMAND_BREAKDOWN -->107 canonical commands (9 aliases, 116 total invocable: 63 implemented, 6 partial, 38 simulated)<!-- END:COMMAND_BREAKDOWN --> — covering navigation, file management, permissions, processes, services, storage, text pipelines, simulated networking, and distro-specific package managers. See [docs/COMMANDS.md](docs/COMMANDS.md).
- **Interactive Learning Academy**: **30 hands-on lessons** across **12 structured tracks** plus **8 realistic troubleshooting challenge scenarios**, verified directly against live virtual filesystem state and command output.
- **Smart Learning Retention (Spaced Repetition)**: Tracks command mastery at the concept level (`pwd`, `ls`, `chmod`, `grep`, `tar`, `systemctl`, and more) and weaves non-disruptive **Quick Memory Checks**—multiple choice, command identification, output prediction, mistake spotting, and live practical mini-tasks—into future lessons on an adaptive spaced-repetition schedule (`Next lesson → 1d → 3d → 7d → 14d → 30d`).
- **Learn While Typing & Smart Error Explanations**: Get live token breakdowns (such as `chmod 755` octal permissions), flag explanations, typo detection (`sl → ls`), cross-distro hints (`pacman` on Ubuntu → `apt`), and `Tab` / `Ctrl+Space` autocomplete—or switch to **Pro Mode** (`Ctrl+Shift+M`) for an authentic minimal terminal.
- **5 Simulated Linux Distributions**: Switch between **Ubuntu 24.04 LTS**, **Kali Linux**, **Arch Linux**, **Debian 13**, and **Fedora 42**, each with its own persistent virtual filesystem, prompt style, repositories, and enforced package manager (`apt`/`dpkg`, `pacman`/`yay`, `dnf`).
- **Visual Filesystem Explorer, Multi-Tab & Split Panes**: Browse and inspect the virtual filesystem live (`Ctrl+Shift+E`), open multiple tabs (`Ctrl+Shift+T`), split vertically (`Ctrl+Shift+D`) or horizontally (`Ctrl+Shift+H`), and watch changes synchronize in real time.
- **Bash Scripting Playground & Step Debugger**: Write, save (`+x`), execute, and step-debug simulated Bash scripts with conditionals, `for`/`while` loops, functions, `local` scoping, `$((...))` arithmetic, and a live variable inspector (`Ctrl+7`).
- **Snapshots, Automatic Safety Backups & Offline Docs**: Create manual snapshots anytime, rely on automatic pre-command snapshots before recursive operations (`rm -r`, `chmod -R`, `chown -R`), browse all command docs offline, extend commands via sandboxed Plugin API v1.0, and author/share custom challenges.
- **English & Arabic RTL Interface**: Full RTL layout mirroring for Arabic learners while keeping Linux commands, paths, prompts, and `stderr` strictly left-to-right (LTR).
- **Signed Incremental Updates**: Verifies Ed25519 signatures and SHA-256 checksums before applying file-level delta updates while preserving all local progress, settings, snapshots, and custom challenges.

---

## Why NexShell Is Different

1. **You learn by doing—not just reading multiple-choice quizzes.** Every exercise verifies actual virtual filesystem state, file permissions, archived contents, service status, and command pipelines.
2. **You remember what you learned weeks later.** NexShell's Smart Learning Retention system tracks individual Linux concepts and brings back previously learned commands through brief, adaptive reviews inside later lessons.
3. **Mistakes teach instead of breaking your computer.** Dangerous commands are isolated inside a virtual sandbox with automatic safety snapshots, and Learn Mode explains *why* a command failed and how to fix it.
4. **Zero environment friction on Windows and Linux.** Install once and start running Linux commands immediately—even completely offline.

---

<a id="screenshots"></a>
## Screenshots

All screenshots below are captured directly from the live NexShell desktop UI backed by the Rust simulation engine.

### Terminal Workspace & Learn While Typing
Real-time ANSI terminal output, live `chmod 755` permission breakdown, quick snapshot controls, and Learn/Pro mode switching.

![NexShell Terminal Workspace with Learn While Typing](docs/screenshots/terminal-workspace.png)

### Visual Filesystem Explorer & Split Panes
Bidirectional VFS tree (`Ctrl+Shift+E`) with metadata inspection, inline preview/editing, and split terminal panes (`Ctrl+Shift+D`).

![NexShell Visual Filesystem Explorer and Split Panes](docs/screenshots/vfs-explorer-split.png)

### Interactive Learning Academy
Structured lessons with syntax cards, runnable examples, guided exercises, assessments, and integrated memory reviews.

![NexShell Interactive Learning Academy](docs/screenshots/academy-lesson.png)

### Realistic Linux Challenges & Custom Challenge Creator
Multi-command troubleshooting labs alongside a visual JSON-exportable Custom Challenge Creator.

![NexShell Realistic Linux Challenges](docs/screenshots/academy-challenges.png)

### Learning Analytics & Progress Dashboard
Track XP, daily goals, streaks, command mastery, 14-day activity, and spaced-repetition retention health.

![NexShell Learning Analytics Dashboard](docs/screenshots/progress-dashboard.png)

<details>
<summary><strong>More screenshots:</strong> Distro Profiles, Bash Scripting Playground, Arabic RTL Mode & Signed Incremental Updates</summary>

#### 5 Simulated Distribution Profiles & Snapshots
![NexShell Distribution Profiles](docs/screenshots/distro-selector.png)

#### Bash Scripting Playground & Step-by-Step Debugger
![NexShell Bash Scripting Playground](docs/screenshots/bash-playground.png)

#### Arabic RTL & English Localization
![NexShell Arabic RTL Mode](docs/screenshots/arabic-rtl.png)

#### Ed25519-Verified Incremental Update Modal
![NexShell Verified Incremental Update Modal](docs/screenshots/update-notification.png)

</details>

---

## Supported Platforms

| Platform | Package Format | Notes |
| -------- | -------------- | ----- |
| **Windows 10 / 11 (x64)** | `NexShell-vX.Y.Z-windows-x64-setup.exe` | Per-user NSIS desktop installer |
| **Windows 10 / 11 (x64) Portable** | `NexShell-vX.Y.Z-windows-x64-portable.zip` | Extract anywhere and run `nexshell.exe` |
| **Linux (x64)** | `NexShell-vX.Y.Z-linux-x64.tar.gz` | Extract and run `./nexshell` |

---

<a id="installation"></a>
## Installation

1. Visit the [Latest GitHub Release](https://github.com/Aswany-dev/NexShell/releases/latest) page.
2. Download the package matching your operating system (Windows installer, Windows portable zip, or Linux x64 archive).
3. *(Recommended)* Verify the SHA-256 checksum against the release's `SHA256SUMS.txt` or `SHA256SUMS-linux.txt`:

```bash
# Linux
sha256sum -c SHA256SUMS-linux.txt

# Windows (PowerShell)
Get-FileHash .\NexShell-vX.Y.Z-windows-x64-setup.exe -Algorithm SHA256
```

### Building from Source

#### Prerequisites
- Rust stable (`1.80+`)
- Node.js `22+` and `npm`
- [Tauri v2 system prerequisites](https://v2.tauri.app/start/prerequisites/) (on Ubuntu/Debian: `sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf pkg-config`)

```bash
git clone https://github.com/Aswany-dev/NexShell.git
cd NexShell

# Install dependencies and build the frontend
npm --prefix frontend ci
npm --prefix frontend run lint
npm --prefix frontend run typecheck
npm --prefix frontend run build

# Run formatting, lints, tests, and doc checks
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p nexshell-shell --bin nexshell-docgen -- --check

# Build the desktop binary
cargo build --release -p nexshell-desktop
```

---

<a id="quick-start"></a>
## Quick Start

1. **Launch NexShell** and pick a starting Linux profile (default: **Ubuntu 24.04 LTS**).
2. **Open the Academy** (`Ctrl+2`) and start **Lesson 1: Welcome to the Linux Terminal** or **Filesystem Navigation**.
3. **Type commands directly in the live terminal**: watch **Learn While Typing** explain flags, paths, and permissions in real time.
4. **Move to the next lesson**: NexShell automatically surfaces brief **Quick Memory Checks** so earlier commands stay fresh.
5. **Toggle Pro Mode** (`Ctrl+Shift+M`) or launch a **Challenge Scenario** when you are ready to solve problems without hints.

---

<a id="example-commands"></a>
## Example Linux Commands to Try

Every command below runs inside NexShell's pure-Rust simulated shell and virtual filesystem:

```bash
# 1. Navigate and inspect files
pwd
ls -la ~
mkdir -p ~/projects/webapp && cd ~/projects/webapp

# 2. Create files, inspect content, and set permissions
echo "PORT=8080" > .env
chmod 600 .env
ls -la .env

# 3. Search logs and chain pipelines
grep -i "error" /var/log/syslog | sort | uniq -c | head -n 5

# 4. Find files and create a real in-memory .tar.gz archive
find ~ -maxdepth 2 -type f
tar -czf ~/backup.tar.gz ~/projects

# 5. Inspect simulated processes, services, and packages
ps aux
systemctl status nginx
sudo apt install htop
```

---

<a id="learning-roadmap"></a>
## Learning Roadmap

NexShell structures **30 hands-on lessons** across **12 learning tracks** ([`content/lessons/`](content/lessons/)) plus **8 multi-command challenge labs** ([`content/challenges/scenarios.json`](content/challenges/scenarios.json)):

| Stage | Tracks Covered | Key Skills & Commands |
| ----- | -------------- | --------------------- |
| **1. Beginner Foundations** | Linux Fundamentals · Shell Navigation · Filesystem Mastery | `whoami`, `pwd`, `ls`, `cd`, `mkdir`, `touch`, `cat`, `head`, `tail`, `cp`, `mv`, `rm`, `ln`, `find` |
| **2. Access & Security Basics** | Permissions & Ownership | `chmod` (octal & symbolic), `chown`, `chgrp`, `umask`, `stat` |
| **3. System Operations** | Package Management · Process Management · System Administration | `apt`, `dpkg`, `pacman`, `dnf`, `ps`, `kill`, `sudo`, `systemctl`, `journalctl`, `df`, `du`, `tar`, `gzip` |
| **4. Pipelines & Text Processing** | Advanced Command-Line Tools | Redirection (`>`, `>>`, `2>&1`), pipes (`\|`), `env`, `export`, `grep`, `sort`, `uniq`, `cut`, `tr`, `diff`, `sed`, `awk`, `xargs` |
| **5. Networking & Automation** | Networking · Bash Scripting | `ip`, `ss`, `ping`, `dig`, `curl`, `ssh` (simulated), Bash conditionals, loops, functions, `$((...))` |
| **6. Real-World Practice** | Linux Troubleshooting · Professional Linux Workflows | Nginx outage triage, auth log forensics, disk recovery, end-to-end release pipeline + ongoing spaced-repetition review |

### 5 Simulated Linux Distributions

| Distribution | Version | Default User | Shell | Package Manager | Prompt Style |
| ------------ | ------- | ------------ | ----- | --------------- | ------------ |
| **Ubuntu** | `24.04.2 LTS` | `learner` | `bash` | `apt`, `apt-get`, `dpkg` | `learner@ubuntu-sim:~$` |
| **Kali Linux** | `2026.1` | `kali` | `zsh` | `apt`, `apt-get`, `dpkg` | Two-line `┌──(kali㉿kali-sim)-[~]` |
| **Arch Linux** | `Rolling` | `archuser` | `bash` | `pacman`, `yay` | `[archuser@arch-sim ~]$` |
| **Debian** | `13 (trixie)` | `debian` | `bash` | `apt`, `apt-get`, `dpkg` | `debian@debian-sim:~$` |
| **Fedora** | `42` | `fedora` | `bash` | `dnf` | `[fedora@fedora-sim ~]$` |

---

<a id="architecture"></a>
## Architecture Overview

```mermaid
flowchart LR
    UI["React 19 + TypeScript UI\n(EN / Arabic RTL, Academy, Explorer)"] -->|"Tauri IPC"| HOST["AppState\n(Shared Live VFS, Snapshots, Plugins)"]
    HOST --> SHELL["nexshell-shell\n(Lexer, AST Parser, Evaluator, Plugins v1.0)"]
    SHELL --> REG["Command Registry\n(Pure-Rust Handlers)"]
    SHELL --> VFS["nexshell-vfs\n(Isolated POSIX Root '/')"]
    HOST --> ACAD["nexshell-academy\n(12 Tracks, Verifier, Retention SRS, Assistant)"]
    HOST --> UPD["nexshell-updater\n(Ed25519 Signed Incremental Updates)"]
    VFS -.->|"Atomic JSON persistence"| DATA["Local User Data\n(Progress, Retention, Snapshots)"]
```

| Path | Responsibility |
| ---- | -------------- |
| [`crates/nexshell-vfs`](crates/nexshell-vfs) | Persistent arena-backed POSIX virtual filesystem with permissions, symlinks, and root clamping |
| [`crates/nexshell-distro`](crates/nexshell-distro) | 5 distribution profiles, simulated repos, configs, and VFS bootstrapper |
| [`crates/nexshell-shell`](crates/nexshell-shell) | Lexer, AST parser, evaluator, Bash debugger, Plugin API v1.0 & <!-- BEGIN:COMMAND_COUNT -->107<!-- END:COMMAND_COUNT --> commands |
| [`crates/nexshell-academy`](crates/nexshell-academy) | Lazy curriculum loader (12 tracks / 30 lessons / 8 challenges), verifier, assistant, mastery analytics & spaced-repetition retention engine |
| [`crates/nexshell-updater`](crates/nexshell-updater) | Ed25519-signed incremental updater & `nexshell-manifest-gen` CLI |
| [`crates/nexshell-preview`](crates/nexshell-preview) | Development HTTP bridge wrapping `AppState` for UI inspection and screenshot capture |
| [`src-tauri`](src-tauri) | Tauri v2 desktop application host (`nexshell-desktop`) |
| [`frontend`](frontend) | React 19 + TypeScript + Vite desktop UI |

### Technology Stack

| Layer | Technology |
| ----- | ---------- |
| **Simulation Core & Backend** | Rust (2021 Edition), Serde, Chrono, Flate2, Tar, Ed25519-Dalek, SHA-2 |
| **Desktop Shell** | Tauri v2 |
| **Frontend UI** | React 19, TypeScript, Vite, Radix UI, Framer Motion, Lucide Icons |
| **Curriculum & Extensibility** | Externalized JSON Lessons & Challenges, Declarative Plugin API v1.0 |
| **CI & Release Automation** | GitHub Actions, Semantic Versioning (`scripts/version_manager.py`), Ed25519 Signed Manifests |

---

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — Crate boundaries, execution pipeline, host isolation, and safety caps
- [docs/COMMANDS.md](docs/COMMANDS.md) — Auto-generated reference for all supported commands and aliases
- [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md) — Obsidian/Daylight visual system, themes, motion, and accessibility
- [docs/BENCHMARKS.md](docs/BENCHMARKS.md) — Reproducible startup and memory benchmarks
- [docs/CUSTOM_CHALLENGES.md](docs/CUSTOM_CHALLENGES.md) — Custom Challenge Format v1.0 authoring guide
- [docs/PLUGINS.md](docs/PLUGINS.md) — Sandboxed Plugin API v1.0 specification
- [docs/UPDATER.md](docs/UPDATER.md) — Ed25519-signed incremental update protocol
- [docs/RELEASING.md](docs/RELEASING.md) — Semantic Versioning policy, CI checks, and release checklist
- [SECURITY.md](SECURITY.md) — Threat model and vulnerability disclosure

---

<a id="contributing"></a>
## Contributing & Community

Contributions—new simulated commands, parser fixes, lessons, retention review questions, plugins, and translations—are welcome!

- **Contribution Guide:** Read [CONTRIBUTING.md](CONTRIBUTING.md) and our [Code of Conduct](CODE_OF_CONDUCT.md).
- **Bug Reports:** [Open a Bug Report](https://github.com/Aswany-dev/NexShell/issues/new?template=bug_report.md)
- **Feature Requests:** [Request a Feature](https://github.com/Aswany-dev/NexShell/issues/new?template=feature_request.md)
- **Lesson Proposals:** [Propose a New Lesson](https://github.com/Aswany-dev/NexShell/issues/new?template=lesson_proposal.md)
- **All Issues & Questions:** [GitHub Issues](https://github.com/Aswany-dev/NexShell/issues) · [Changelog](CHANGELOG.md)

## License

Released under the [MIT License](LICENSE). Copyright © 2026 Aswany-dev and NexShell Contributors.
