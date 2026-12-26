# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| 1.0.x   | Yes       |

## Security Architecture

NexShell is designed from the ground up with two strict security boundaries:

### 1. Simulation Sandbox Isolation
- User-entered terminal commands are **never** forwarded to Windows `cmd.exe`, PowerShell, `/bin/sh`, or `std::process::Command`.
- All simulated operations run solely against the in-memory `nexshell-vfs` virtual filesystem and simulated runtime structs.
- Virtual path normalization strictly clamps traversal sequences (`../`) at virtual root `/`.
- Simulated networking commands (`curl`, `wget`, `ssh`, `ping`, `nmap`) return educational mock responses against predefined lab fixtures and do **not** open real outbound sockets or scan external hosts.
- Loop constructs inside the simulated Bash evaluator enforce a hard iteration ceiling to prevent accidental infinite-loop hangs.

### 2. Incremental Updater Integrity
- Updates are fetched strictly over HTTPS from the official GitHub Releases API (`Aswany-dev/NexShell`).
- Every relative file path in `update-manifest.json` is validated to reject absolute paths, `..` traversal segments, Windows drive prefixes, backslashes, and null bytes.
- Every downloaded file is staged outside the live installation directory and verified via SHA-256 **before** any live file is modified.
- Release manifests support detached Ed25519 signature verification (`update-manifest.json.sig`). When a signature is present and invalid, the update is rejected unconditionally.
- Applying an update creates a backup of replaced/deleted files and performs automatic rollback if any write or post-apply hash check fails.
- User data (`progress.json`, `settings.json`, VFS snapshots) resides in the OS user data directory and is never overwritten by the updater.

## Reporting a Vulnerability

Please do **not** disclose security vulnerabilities in public GitHub issues.

Use [GitHub Private Vulnerability Reporting](https://github.com/Aswany-dev/NexShell/security/advisories/new) to submit details privately. Include:
- Affected version and operating system
- Clear reproduction steps or proof of concept
- Expected vs. actual behavior and potential impact

We aim to acknowledge reports within 48 hours and provide a remediation timeline within 7 days.
