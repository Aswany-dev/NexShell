# Changelog

All notable changes to **NexShell** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **Single-Source-of-Truth Command Registry** (`nexshell-shell::registry`): Canonical registry covering all **98 canonical commands** and **9 aliases** (**107 total invocable names**: 63 implemented, 6 partial, 29 simulated) with O(1) `OnceLock` lookup, supported flags, arguments, examples, related commands, and status notes.
- **Automated Documentation Generator** (`nexshell-docgen`): Generates `docs/COMMANDS.md` and syncs marker-delimited counts in `README.md` and `docs/ARCHITECTURE.md`, with `--check` verification in CI.
- **Comprehensive Automated Test Suites**:
  - Bijective registry-vs-dispatcher parity, unit tests for all 107 invocable commands/aliases, and regression tests (`command_unit_tests.rs`).
  - Pipeline/redirection/archive/env-scoping integration tests (`integration_tests.rs`).
  - Deterministic golden terminal output & 5-distro prompt snapshot tests (`golden_tests.rs`).
  - Lexer/parser edge-case tests (`parser_tests.rs`), VFS isolation tests + static source audit banning host process spawning (`isolation_tests.rs`), permission/ownership matrix tests (`permission_tests.rs`), 5-distro compatibility tests (`distro_compat_tests.rs`), and Bash scripting & safety-guard tests (`scripting_tests.rs`).
  - Expanded Academy tests across all 6 levels, alias hints, mastery tiers, streak reset, and achievement deduplication.
  - Expanded Updater tests covering all 8 required scenarios (normal signed incremental, truncated download, size & hash mismatch, invalid/missing signatures & HTTPS enforcement, 404 missing file, failed install with executable rollback, and multi-version sequential updates).
- **Updater Installation Audit Log** (`nexshell-updater::log`): Records every `applied`, `rolled_back`, `rejected`, and `failed` attempt as JSON Lines in `update-install.log`.
- **Release Tooling Enhancements** (`nexshell-manifest-gen`): Added `--keygen`, `--require-signature`, `--verify` (manifest schema, Ed25519 signature, file sizes, and SHA-256 verification), and real UTC timestamps.
- **Performance Benchmark Suite & Report** (`nexshell-bench` + `docs/BENCHMARKS.md`): Measures startup time, RSS memory, VFS ops, shell throughput, 10k-line log processing, `tar.gz` roundtrip, `analyze_input` latency percentiles, and process stress.
- **Frontend ESLint & Changelog Validator**: Added ESLint 9 flat config (`frontend/eslint.config.js`, `npm run lint`) and `scripts/validate_changelog.py` (with `--tag` consistency verification and `--extract-notes`).
- **Learn While Typing Engine** (`nexshell-academy::assistant`, `AssistantBar`): Quote- and cursor-aware tokenizer, combined short-flag decomposition (`-la`, `-xzvf`, `-rf`), interactive token breakdown pills with auto-displayed contextual detail card (including `chmod` 3/4-digit octal and symbolic breakdowns, `chown` `owner:group`, `kill` signals, `find` predicates, `systemctl`/package/operator explanations, and live VFS file status), active argument highlight, next-step guidance, safety notes, clickable flags, examples, and related commands.
- **Smart Error Explanations** (`diagnose_error`): Parent-directory-aware missing-path diagnostics (`cd /home/nonexistent` checks `/home` and suggests `ls /home` + sibling typo detection), root cause, suggested fix command, related commands, Academy lesson links, and toggleable **Educational** vs **Standard** error mode while always preserving original Linux-style `stderr`.
- **Context-Aware Autocomplete** (`TerminalPane`, `assistant.rs`): Runs in both Learn Mode and Pro Mode (even when inline hints are `Off`) with UTF-16 replace spans, longest-common-prefix expansion, keyboard-navigable popup (`Tab`, `Ctrl+Space`, `ArrowUp`/`ArrowDown`, `Escape`), `cd` directories-only completion, `sudo` command completion, `${VAR}` env completion, live `systemctl` units, live distro package names, live `kill` PIDs, `chmod` mode suggestions, and history prefix suggestions.
- **Learn Mode & Pro Mode** (`TerminalMode`): One-click header toggle and `Ctrl+Shift+M` shortcut switching between rich guided learning and minimal authentic terminal output (no hints or educational error cards; full history and autocomplete preserved).
- **Live Visual Filesystem Explorer** (`FileExplorerPanel` + 9 `AppState` VFS IPC commands): Tree navigation backed directly by the canonical shared virtual filesystem (`shared_vfs`), bidirectional real-time sync with all terminal tabs, hidden dotfiles toggle, inline file/folder creation, inline rename, inline delete confirmation, debounced VFS search, metadata inspector (POSIX mode, octal, owner:group, size, modified, symlink target), text preview with binary detection, and inline file editing.
- **Split Terminal, Tab Renaming & Session Restoration**: Vertical (`Ctrl+Shift+D`) and horizontal (`Ctrl+Shift+H`) split panes, pane focus indicator (`Ctrl+Shift+O`), secondary tab selector dropdown, inline tab renaming (double-click, pencil, or `F2`), `Alt+ArrowLeft`/`Alt+ArrowRight` tab cycling, `Ctrl+Shift+E`/`Ctrl+B` Explorer toggle, keyboard shortcut reference table in Settings, and atomic per-distro session restoration (`session_<distro>.json`).
- **12 Structured Learning Tracks & 30 Lessons** (`content/lessons/level7_tracks_expansion.json`, `AcademyView`): Added 6 track-expansion lessons (`t4-paths-globs`, `t5-pkg-audit`, `t6-jobs-signals`, `t8-net-diag`, `t9-bash-functions`, `t12-ops-workflow`) bringing total curriculum to **30 10-field lessons** organized into **12 structured tracks** (Linux Fundamentals through Professional Linux Workflows) plus a 3-way Academy switcher (**Tracks** | **Levels** | **Challenges**).
- **8 Realistic Linux Challenge Scenarios** (`content/challenges/scenarios.json`, `start_scenario`, `LessonDock`): Multi-command real-world scenarios (Fix File Permissions, Disk Space Investigation, Service Troubleshooting, Log Investigation, Network Troubleshooting, User Permissions, Runaway Process Recovery, Automated Log Archiver Script) with state-based VFS/service/process/journal verification, `SpawnProcess`/`AddJournalLog` fixtures, progressive hint telemetry (`record_lab_hint`), post-completion **Solution Walkthroughs**, and cross-distro `~` path expansion.
- **Practical Skill Assessment System** (`nexshell-academy::progress`): Added practical-exercise-driven `SkillLevel` (`Beginner → Intermediate → Advanced → Mastered`) where repeating commands alone never reaches `Advanced`/`Mastered`, plus hint usage, lab completions, accuracy %, challenge duration tracking, and 3 new achievements (19 total: `script_writer`, `incident_responder`, `no_hint_hero`).
- **Learning Analytics Dashboard** (`ProgressView`): Upgraded into a 6-KPI dashboard (Overall Proficiency %, XP/Level, Daily Goal, Streak, Curriculum `done/30`, Challenge Speed & Hints) with clickable Actionable Recommendations, 14-day daily activity bar chart, 12-track progress grid, Weak Areas banner, Skill Level Command Mastery Matrix, Challenge History table, and 19 Achievements grid.
- **Bash Scripting Playground & Step-by-Step Debugger** (`BashPlaygroundView`, `Ctrl+7`, `nexshell-shell`): Extended the simulated shell with Bash functions (`name() { ... }`, `function name`), `local` scoping, `return`, `$((...))` integer arithmetic, and `execute_script_traced` (up to 500 trace steps). Added a dedicated Scripts workspace with live VFS script management (`~/scripts`), 8 interactive templates, executable saving (`+x`), terminal handoff, step-by-step trace debugger, and live variable inspector.
- **Snapshots & Restore System** (`AppState`, `DistroSelector`, `TerminalWorkspace`): Manual and automatic environment snapshots (saving full VFS metadata/permissions/ownership, packages, services, processes, and tab context) stored atomically under `<data_dir>/snapshots/<distro>/`. Automatic safety snapshots trigger before recursive/dangerous commands (`rm -r`, `chmod -R`, `chown -R`, `chgrp -R`, redirects to `/etc/`) and `reset_vfs` (capped at 30 auto-snapshots per distro), with one-click Restore, Delete, and quick toolbar Snapshot button.
- **Improved Distribution Profiles** (`nexshell-distro`): Enriched Ubuntu, Kali, Arch, Debian, and Fedora profiles with simulated `repositories`, distro-specific `config_files` (populated during VFS bootstrap), `default_directories`, `available_tools`, clickable `tutorial_lesson_ids`, and `recommended_scenario_ids`.
- **Custom Challenge Creator & v1.0 Import/Export** (`nexshell-academy::schema`, `ChallengeCreatorModal`, `docs/CUSTOM_CHALLENGES.md`): Interactive modal builder for `VfsSetupAction` setup rows and `CheckRule` validation rules, edit/delete/launch flows, and versioned `format_version: "1.0"` JSON export/import persisted to `<data_dir>/custom_challenges.json`.
- **Safe Sandboxed Plugin Architecture (API v1.0)** (`nexshell-shell::plugins`, `PluginManagerPanel`, `docs/PLUGINS.md`): Declarative versioned plugin manifests with API/app compatibility checks, built-in command & keyword collision protection, explicit permissions (`read_vfs`, `write_vfs`, `read_env`, `read_runtime`), runtime write sandboxing (`/tmp/` and `~/` only), `help`/`man`/`type` integration, 3 bundled sample plugins (`sys-checklist`, `perm-calc`, `log-note`), and Settings management UI.
- **Offline Documentation Center** (`CommandLibrary`): Upgraded into a 2-tab offline hub (**Command Reference** master-detail view with full arguments/flags/examples, common errors & fixes, clickable related commands, and matched Academy lesson links + **Offline Guides & Modules** featuring 8 searchable built-in guides and enabled plugin educational modules).
- **Arabic & English Localization with Full RTL Polish** (`frontend/src/i18n/`, `TitleBar`, `SettingsView`, `app.css`): Zero-dependency English/Arabic translation layer with Arabic command summaries, RTL Arabic typography, directional layout flipping, header `EN`/`عربي` toggle, persisted `AppSettings.language`, and strict LTR isolation on all Linux commands, prompts, code blocks, and `stderr`.

### Changed
- **Shared Canonical Virtual Environment in `AppState`**: Replaced per-tab cloned VFS snapshots with a single shared live `Vfs`, `PackageDatabase`, `ServiceManager`, and `ProcessTable` swapped in O(1) across tabs while keeping independent per-tab `cwd`, `env`, `aliases`, `history`, and `custom_title`.
- **Resolved v1.0.0 Command Count Discrepancy**: Previously `CHANGELOG.md` and `docs/ARCHITECTURE.md` stated `65+` commands while `README.md` stated `92+`. All docs, `help`, `man`, and the Command Library UI now derive exact counts from `nexshell-shell::registry` (`98` canonical / `9` aliases / `107` total invocable).
- **Command Library UI**: Now displays exact registry counts, command aliases, implementation status filter (`All`, `Implemented`, `Partial`, `Simulated`), status badges, and honest status notes.
- **Dynamic `help`, `man`, `which`, and `type`**: Driven directly from `nexshell-shell::registry` instead of hardcoded command lists.
- **Performance & Rendering Optimizations**: Added zero-copy `find_command_ref`/`all_commands_ref` lookups, `MAX_OUTPUT_BYTES` (2 MiB) cap, `MAX_PROCESSES` (256) cap, `React.memo` `TerminalEntryRow` with stable callback refs, collapsible large outputs (`>400` lines / `>64 KB`), and a `500`-entry per-tab scrollback cap.
- **CI/CD Pipelines**: Upgraded `.github/workflows/ci.yml` and `.github/workflows/release.yml` to Node 24-compatible major action tags (`actions/checkout@v7`, `actions/setup-node@v7`, `actions/upload-artifact@v7`, `actions/download-artifact@v8`, `softprops/action-gh-release@v3`, `Swatinem/rust-cache@v2`), added mandatory release validation gate, required Ed25519 signing on both Windows and Linux manifests, full artifact & checksum verification, and version-specific changelog notes extraction.

### Fixed
- `pacman -S <aur-pkg>` no longer mutates the installed package database before rejecting AUR packages (users are still directed to `yay`).
- `cal` now computes exact real UTC weekday alignment and day count via `chrono::Datelike` instead of a static 31-day layout.
- `lexer` backslash-escaped glob/special characters (e.g. `echo \*`) no longer trigger unintended VFS glob expansion.
- `tar -c` now strips leading `/` from member paths (matching GNU `tar`), fixing roundtrip archiving and extraction of absolute paths.
- Fixed `$1`/`$2`/`$?` lookup inside `$((...))` arithmetic expressions so positional parameters resolve correctly instead of parsing as literal integers.
- Fixed `nexshell-academy::verifier` tilde expansion (`~`) across `apply_setup` and `verify_checks` so labs and challenges run portably across all 5 simulated distros, and ensured `t4-pg-ch` creates `/tmp/assets` owned by the learner user.
- Fixed React 19 `eslint-plugin-react-hooks` issues across `AcademyView`, `LessonView`, `LessonDock`, `TerminalPane`, and `ansi.tsx` (zero lint errors/warnings).

### Security
- **Mandatory Ed25519 Verification & HTTPS Enforcement**: `UpdaterConfig::default()` now enforces `allow_unsigned = false`, `require_https = true`, and verifies manifests against the embedded 32-byte Ed25519 public key (`NEXSHELL_PUBLIC_KEY` build-time override / `DEFAULT_EMBEDDED_PUBLIC_KEY_B64`) **before** parsing manifest JSON.
- **Hardened Staging, Path, Size & Rollback Controls**: Manifests reject duplicate paths, files over 256 MiB, control chars, embedded URL credentials, reserved updater state paths, and protected user-data filenames (including `session_*.json` workspace session snapshots). Staging rejects unexpected extra files or symlinks. Apply checks exact byte size and SHA-256 on download, staging, and post-apply, guards against symlink escapes, tracks new files before copy, and restores renamed executables on rollback.
- **Updater UI Gate**: `UpdateModal` disables the install button unless `signature_status === 'verified'`.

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
