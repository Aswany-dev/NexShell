# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| 1.0.x   | Yes       |

## Security Architecture

NexShell is designed from the ground up with two strict security boundaries:

### 1. Simulation Sandbox Isolation
- User-entered terminal commands are **never** forwarded to Windows `cmd.exe`, PowerShell, `/bin/sh`, or host process execution APIs.
- An automated static source audit test (`crates/nexshell-vfs/tests/isolation_tests.rs`) scans all simulation crates (`nexshell-vfs`, `nexshell-distro`, `nexshell-shell`, `nexshell-academy`) on every CI run to guarantee host process spawning never enters the simulator.
- All simulated operations run solely against the in-memory `nexshell-vfs` virtual filesystem and simulated runtime structs.
- Virtual path normalization strictly clamps traversal sequences (`../`) and symlink escapes at virtual root `/`.
- Simulated networking commands (`curl`, `wget`, `ssh`, `ping`, `nmap`) return educational mock responses against predefined lab fixtures and do **not** open real outbound sockets or scan external hosts.
- Loop constructs inside the simulated Bash evaluator enforce a hard iteration ceiling (10,000), script recursion depth limit (8), output cap (2 MiB), and simulated process table cap (256).

### 2. Incremental Updater Integrity
- Updates are fetched strictly over **HTTPS** from the official GitHub Releases API (`Aswany-dev/NexShell`); plain HTTP is rejected unconditionally in production builds.
- Detached **Ed25519 signature verification is mandatory** in production (`UpdaterConfig::default()` sets `allow_unsigned = false` and verifies against the embedded 32-byte public key, overridable via `NEXSHELL_PUBLIC_KEY` at compile time). Unsigned manifests, missing `.sig` files, and tampered payloads are rejected before JSON parsing.
- Release manifests reject unsupported schemas, duplicate file paths, files exceeding 256 MiB, control characters, embedded URL credentials, reserved updater state paths, and protected user-data filenames (`progress.json`, `settings.json`, `vfs_*.json`, `pkgs_*.json`).
- Every relative file path is validated against traversal (`..`), absolute paths, Windows drive prefixes, backslashes, null/control bytes, and symlink escapes under `install_dir`.
- Every downloaded and staged file is checked for **exact byte size AND SHA-256 hash**, and staging is audited to reject any unexpected extra file or symlink before any live file is modified.
- Applying an update creates backups, tracks newly created files before copy, restores renamed executables on failure, performs full automatic rollback, and records every outcome in `update-install.log` (JSON Lines).
- Downloaded update payloads are never executed by the updater.

## Reporting a Vulnerability

Please do **not** disclose security vulnerabilities in public GitHub issues.

Use [GitHub Private Vulnerability Reporting](https://github.com/Aswany-dev/NexShell/security/advisories/new) to submit details privately. Include:
- Affected version and operating system
- Clear reproduction steps or proof of concept
- Expected vs. actual behavior and potential impact

We aim to acknowledge reports within 48 hours and provide a remediation timeline within 7 days.
