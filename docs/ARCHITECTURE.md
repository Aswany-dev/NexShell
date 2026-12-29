# NexShell Architecture

**NexShell** is designed as a modular, lightweight, cross-platform Rust desktop workspace prioritizing **strict host isolation**, **low idle memory**, and **predictable POSIX simulation semantics** on Windows 10, Windows 11, and Linux.

## Workspace Crate Map

| Crate | Purpose | Host I/O Allowed? |
| ----- | ------- | ----------------- |
| `crates/nexshell-vfs` | Inode-arena virtual Linux filesystem, pure POSIX path normalization, octal/symbolic permissions, symlinks, `/dev`, `/proc`, `/sys`, binary-safe atomic JSON snapshots | Persistence snapshots only (`save_to_file` / `load_from_file`) |
| `crates/nexshell-distro` | 5 distribution profiles (Ubuntu, Kali, Arch, Debian, Fedora) with repos, distro config files, default directories, available tools & recommended scenarios, ANSI prompt renderers, simulated package catalogs, FHS VFS bootstrapper | None |
| `crates/nexshell-shell` | Quote-aware lexer, recursive-descent AST parser, evaluator, Bash control flow, functions (`local`/`return`), `$((...))` arithmetic, step-by-step script trace debugger, sandboxed Plugin API v1.0 (`plugins.rs`), simulated processes/services/journal/network, <!-- BEGIN:COMMAND_COUNT -->107<!-- END:COMMAND_COUNT --> canonical commands (<!-- BEGIN:COMMAND_BREAKDOWN -->107 canonical commands (9 aliases, 116 total invocable: 63 implemented, 6 partial, 38 simulated)<!-- END:COMMAND_BREAKDOWN -->) incl. real in-memory `tar` & `gzip` | None |
| `crates/nexshell-academy` | Lazy JSON curriculum loader (12 learning tracks, 30 lessons, 8 realistic challenge scenarios), Custom Challenge v1.0 schema & validator, declarative VFS/process/journal lab setup & tilde-aware verifier, registry-backed command docs DB, Intelligent Assistant (Learn While Typing breakdowns, context-aware autocomplete, Learn/Pro & Educational/Standard error diagnosis), practical `SkillLevel` mastery, analytics, recommendations & 19 achievements | Progress JSON persistence & optional resource pack reads |
| `crates/nexshell-updater` | Versioned manifest v1, strict relative path validation (protects `progress.json`, `settings.json`, `session_*.json`, `snapshots/`, `plugins/`, `custom_challenges.json`, VFS/pkg snapshots), SHA-256 streaming hashing, mandatory Ed25519 signature verification, diff planner, staging/backup/rollback applier, update installation log, `nexshell-manifest-gen` release CLI | HTTPS GitHub Releases & install-dir updates |
| `crates/nexshell-preview` | Tiny dev-only `tiny_http` bridge wrapping the exact `AppState` for headless browser verification | Localhost preview port only |
| `src-tauri` (`nexshell-desktop`) | Tauri v2 desktop host with canonical shared live VFS/services/processes swapped across tabs, manual & automatic Snapshots/Restore API, Custom Challenge CRUD/export/import API, Plugin management API, Visual Filesystem Explorer API, Bash Scripting Playground API, scenario timer & hint telemetry, split layout & per-distro `session_<distro>.json` restoration, IPC handlers, and React/TypeScript UI with EN/AR RTL localization | OS user data directory & Tauri window |

## Command Execution Pipeline

```mermaid
flowchart LR
    UI["TerminalPane (React)"] -->|"execute_command(tabId, line)"| IPC["Tauri IPC / AppState"]
    IPC --> LEX["Lexer (Quotes, Vars, Ops, Redirs)"]
    LEX --> PARSE["AST Parser (Pipelines, Chains, if/for/while)"]
    PARSE --> EVAL["Evaluator (Expansion, Globs, Streams, Loop Guard)"]
    EVAL --> CMD["Command Registry (<!-- BEGIN:COMMAND_COUNT -->107<!-- END:COMMAND_COUNT --> Pure Rust Handlers)"]
    CMD --> VFS["Virtual Filesystem & Sim Runtime"]
    VFS --> RES["ExecResult (stdout, stderr, exit_code, cwd)"]
    RES --> ASST["Assistant Error Diagnosis"]
    RES --> VER["Academy Live Check Verifier"]
    RES --> PROG["XP, Mastery & Achievements"]
    ASST --> UI
    VER --> UI
    PROG --> UI
```

## Sandbox Isolation Boundary

```mermaid
flowchart TD
    subgraph Host["Host Operating System (Windows 10/11 / Linux)"]
        DATA["%APPDATA%/NexShell (vfs_*.json, progress.json, settings.json)"]
        PROC["Host Shell (cmd.exe / PowerShell / /bin/sh) — NEVER INVOKED"]
    end
    subgraph Sim["NexShell Isolated Simulation Space"]
        SHELL["nexshell-shell (Zero std::process::Command)"]
        VFS["nexshell-vfs (POSIX '/' clamped root)"]
        NET["Simulated Lab Fixtures (No outbound sockets)"]
    end
    SHELL --> VFS
    SHELL --> NET
    VFS -.->|"Atomic JSON snapshot"| DATA
```

## Performance & Memory Characteristics

- **O(1) zero-copy registry lookups**: `nexshell-shell::registry` and `nexshell-academy::command_db` cache command specs and alias maps inside `OnceLock` (`5.0 µs` p50 `analyze_input` latency).
- **Bounded runtime resources**: Output accumulation is capped at `2 MiB` (`MAX_OUTPUT_BYTES`), loop iterations at `10,000`, script recursion at `8`, simulated processes at `256` (`MAX_PROCESSES`), and terminal UI scrollback at `500` entries per tab.
- **Memoized terminal rendering**: `TerminalEntryRow` uses `React.memo` with a stable action ref and automatically collapses outputs larger than `400` lines or `64 KB` with an expand toggle.
- **Lazy curriculum loading**: Startup reads only lightweight level indices; full lesson bodies load on demand and cache in memory.
- **Zero background daemons**: Everything runs synchronously in-process inside the Tauri host (no Docker, WSL, or QEMU VM overhead).
- **Compact release profile**: Root `Cargo.toml` enables `opt-level = "z"`, full LTO, `codegen-units = 1`, `panic = "abort"`, and symbol stripping.
- See [docs/BENCHMARKS.md](BENCHMARKS.md) for reproducible release-mode measurements.
