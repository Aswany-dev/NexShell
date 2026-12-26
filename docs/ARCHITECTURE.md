# NexShell Architecture

**NexShell** is designed as a modular, lightweight, cross-platform Rust desktop workspace prioritizing **strict host isolation**, **low idle memory**, and **predictable POSIX simulation semantics** on Windows 10, Windows 11, and Linux.

## Workspace Crate Map

| Crate | Purpose | Host I/O Allowed? |
| ----- | ------- | ----------------- |
| `crates/nexshell-vfs` | Inode-arena virtual Linux filesystem, pure POSIX path normalization, octal/symbolic permissions, symlinks, `/dev`, `/proc`, `/sys`, binary-safe atomic JSON snapshots | Persistence snapshots only (`save_to_file` / `load_from_file`) |
| `crates/nexshell-distro` | 5 distribution profiles (Ubuntu, Kali, Arch, Debian, Fedora), ANSI prompt renderers, simulated package catalogs, FHS VFS bootstrapper | None |
| `crates/nexshell-shell` | Quote-aware lexer, recursive-descent AST parser, evaluator, Bash control flow, simulated processes/services/journal/network, 65+ commands incl. real in-memory `tar` & `gzip` | None |
| `crates/nexshell-academy` | Lazy JSON curriculum loader (6 levels, 24 lessons), declarative VFS lab setup & live verifier, 65+ command docs DB, Intelligent Assistant (hints/highlighting/autocomplete/typo diagnosis), XP/streak/mastery/achievement engine | Progress JSON persistence & optional resource pack reads |
| `crates/nexshell-updater` | Versioned manifest v1, strict relative path validation, SHA-256 streaming hashing, Ed25519 signature verification, diff planner, staging/backup/rollback applier, `nexshell-manifest-gen` release CLI | HTTPS GitHub Releases & install-dir updates |
| `crates/nexshell-preview` | Tiny dev-only `tiny_http` bridge wrapping the exact `AppState` for headless browser verification | Localhost preview port only |
| `src-tauri` (`nexshell-desktop`) | Tauri v2 desktop host wiring minimal least-privilege capabilities, IPC handlers, and React/TypeScript UI | OS user data directory & Tauri window |

## Command Execution Pipeline

```mermaid
flowchart LR
    UI["TerminalPane (React)"] -->|"execute_command(tabId, line)"| IPC["Tauri IPC / AppState"]
    IPC --> LEX["Lexer (Quotes, Vars, Ops, Redirs)"]
    LEX --> PARSE["AST Parser (Pipelines, Chains, if/for/while)"]
    PARSE --> EVAL["Evaluator (Expansion, Globs, Streams, Loop Guard)"]
    EVAL --> CMD["Command Registry (65+ Pure Rust Handlers)"]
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

- **Lazy curriculum loading**: Startup reads only lightweight level indices; full lesson bodies load on demand and cache in memory.
- **Zero background daemons**: Everything runs synchronously in-process inside the Tauri host (no Docker, WSL, or QEMU VM overhead).
- **Compact release profile**: Root `Cargo.toml` enables `opt-level = "z"`, full LTO, `codegen-units = 1`, `panic = "abort"`, and symbol stripping.
- **Zero external UI bloat**: Lightweight React 19 + TypeScript + vanilla CSS variables (`~200 KB` gzipped frontend bundle).
