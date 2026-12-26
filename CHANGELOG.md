# Changelog

All notable changes to **NexShell** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.0.0] - 2026-12-25

### Added
- **Pure Rust Linux Simulation Engine** (`nexshell-vfs`, `nexshell-distro`, `nexshell-shell`, `nexshell-academy`, `nexshell-updater`):
  - Persistent, host-isolated virtual Linux filesystem with POSIX path semantics, permissions (octal & symbolic `chmod`), ownership (`chown`/`chgrp`), hidden files, symbolic links with loop detection, `/dev/*`, `/proc/*`, and `/sys/*` virtual nodes.
  - Proper shell lexer, recursive-descent AST parser, and evaluator supporting quoting, backslash escapes, environment variables, glob expansion, command substitution `$(...)`, redirections (`>`, `>>`, `<`, `2>`, `2>&1`, `&>`), pipelines (`|`), logical chains (`&&`, `||`, `;`), and Bash control flow (`if`/`elif`/`else`/`fi`, `for`, `while`).
  - 65+ simulated Linux commands spanning beginner, intermediate, advanced, and distribution-specific categories — including real in-memory `tar`/`gzip`/`gunzip` archiving, `awk`, `sed`, `xargs`, `grep`, `find`, `diff`, `systemctl`, `journalctl`, simulated networking (`curl`, `wget`, `ssh`, `ping`, `ip`, `ss`, `dig`, `nmap`), and package managers (`apt`, `apt-get`, `dpkg`, `pacman`, `yay`, `dnf`).
- **5 Distribution Profiles**: Ubuntu 24.04 LTS, Kali Linux 2026.1, Arch Linux (rolling), Debian 13 (Trixie), and Fedora 42 — each with authentic `/etc/os-release`, prompt styling, shell configs, package catalogs, and isolated persistent filesystems.
- **Interactive Learning Academy**:
  - 6 progressive levels containing 24 externalized JSON lessons (`content/lessons/*.json`), each with explanation, rationale, formal syntax, examples, interactive lab exercises, progressive hints, expected output, common mistakes, unguided practical challenge, and completion assessment quiz.
  - Live lab verifier checking live VFS state, file permissions/owners, exit codes, stdout/stderr, services, processes, and installed packages.
- **Intelligent Terminal Assistant**:
  - Real-time syntax highlighting, contextual usage/argument hints (`chmod [OPTIONS] MODE FILE`), ghost inline autocomplete and double-`Tab` completion grid, hover command docs, Damerau-Levenshtein typo detection, cross-distro package manager guidance, and clickable error-fix suggestions. Toggleable between `Guided`, `Subtle`, and `Off`.
- **Gamification & Local Progress Tracking**:
  - XP, levels & titles, daily XP goals, streaks, per-command mastery tracking with "Needs Practice" detection, 16+ unlockable achievements, and JSON export/import.
- **Professional Desktop UI (Tauri v2 + React 19 + TypeScript)**:
  - Authentic dark Linux-inspired workspace with 6 color themes, multi-tab terminals, horizontal split-pane mode, collapsible interactive Lesson Dock, Command Reference Library, Distribution Switcher, Progress Dashboard, Settings, and Update Inspector modal.
- **Secure File-Level Incremental GitHub Updater**:
  - Versioned JSON manifest with SHA-256 verification and optional Ed25519 signature verification.
  - Downloads only changed or newly added files, removes deleted files, backs up modified files, strictly preserves user data (`progress.json`, `settings.json`, VFS snapshots), and rolls back automatically on failure.
  - Includes `nexshell-manifest-gen` release tooling for automated GitHub Actions pipelines.
- **CI/CD & Open-Source Governance**:
  - Automated GitHub Actions CI (`ubuntu-latest` + `windows-latest`) and Release workflow producing Windows NSIS installer, portable executable archive, Linux binary, incremental update manifest, individual file-level update assets, and `SHA256SUMS.txt`.

### Security
- Zero host command execution: `std::process::Command` is never imported or invoked anywhere in the simulation crates.
- Strict POSIX virtual path normalization prevents escaping virtual root `/`.
- Updater enforces relative path validation (blocks `..`, drive prefixes, leading slashes, null bytes), mandatory SHA-256 verification prior to live apply, and Ed25519 signature validation when configured.

### Migration Instructions
- Initial release (`v1.0.0`); no prior version migration required.
