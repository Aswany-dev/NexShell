# NexShell Performance Benchmarks

Reproducible release-mode benchmarks executed via `crates/nexshell-academy/src/bin/nexshell-bench.rs`.

## Test Environment

| Property | Value |
| -------- | ----- |
| OS / Arch | `Linux 6.18.65 x86_64` |
| CPU Cores | `4` |
| Rust Toolchain | `rustc 1.100.0 (0ef1bc386 2026-11-09)` |
| Build Profile | `--release` (optimized) |
| Node.js (frontend build) | `v22.23.5` |
| Frontend Bundle Size | `292.41 kB` JS (`88.13 kB` gzip) · `16.59 kB` CSS (`4.03 kB` gzip) |

## Measured Results

| Benchmark | Result |
| --------- | ------ |
| Baseline RSS (before init) | `1.59 MiB` (`1624 KiB`) |
| Cold startup (`registry` + 6 levels + 5 distro sessions) | `2.318 ms` |
| Idle RSS (5 live distro sessions + curriculum index) | `3.42 MiB` (`3500 KiB`) |
| VFS 1,000 creates (256 B payload) | `2.02 ms` |
| VFS 1,000 stats | `0.81 ms` |
| VFS 1,000 reads | `0.71 ms` |
| VFS 1,000-entry directory listing | `0.37 ms` |
| VFS 1,000 deletes | `1.23 ms` |
| VFS JSON snapshot save / load (`548,101` bytes) | `1.65 ms` / `1.97 ms` |
| Shell: 1,000 simple commands (`echo hello world`) | `1.58 ms` |
| Shell: 100 multi-stage pipelines (`echo \| cut \| tr`) | `0.54 ms` |
| Shell: 10,000-line log `grep -c ERROR` | `1.31 ms` |
| Shell: 10,000-line log `awk '/ERROR/ {c++} END {print c}'` | `3.42 ms` |
| Shell: 10,000-line log `sed 's/INFO/OK/g'` | `2.42 ms` |
| Real in-memory `tar -czf` + `tar -xzf` roundtrip (10k lines) | `5.99 ms` |
| Large output: `seq 1 5000` (`23,893` bytes) | `0.23 ms` |
| Memory stability: 2,000 cmds (`pwd` / `ls /etc`) RSS delta | `8.15 MiB` → `8.15 MiB` (`0 KiB` drift) |
| Assistant `analyze_input` latency (1,000 calls) | `p50 = 5.0 µs` · `p95 = 6.8 µs` · `p99 = 11.9 µs` |
| Simulated process stress (500 spawns w/ kills) | `0.24 ms` · live count capped at `256` (`MAX_PROCESSES`) |

> Note: RSS numbers measure the pure-Rust simulation engine (`nexshell-bench`). The full Tauri v2 desktop window additionally includes the OS WebView runtime (WebView2 on Windows, WebKitGTK on Linux).

## P0 Performance & Stability Optimizations

1. **O(1) zero-copy command lookups**: `nexshell-shell::registry` and `nexshell-academy::command_db` cache command specs and alias maps in `OnceLock`; `assistant.rs` uses `find_command_ref` / `all_commands_ref` to eliminate per-token cloning during live syntax highlighting and typo diagnosis.
2. **Bounded shell output (`MAX_OUTPUT_BYTES = 2 MiB`)**: Prevents runaway loops or expansions from exhausting RAM; truncates safely at a UTF-8 boundary and prints a clear notice.
3. **Bounded simulated process table (`MAX_PROCESSES = 256`)**: Reclaims oldest non-init user-spawned processes when repeatedly spawning background jobs.
4. **Memoized terminal rows & scrollback cap**: `TerminalEntryRow` is wrapped in `React.memo` with a stable action ref so typing does not re-parse ANSI sequences across prior entries. Single entries over `400` lines or `64,000` chars collapse to the first/last `150` lines with a toggle button, and per-tab scrollback is bounded to `500` entries.

## Reproducing Locally

```bash
cargo run --release -p nexshell-academy --bin nexshell-bench
```
