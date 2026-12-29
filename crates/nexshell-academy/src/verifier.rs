use chrono::Utc;
use nexshell_shell::runtime::JournalEntry;
use nexshell_shell::{ExecResult, ShellSession};
use nexshell_vfs::{expand_tilde, Mode, UserContext};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::schema::{CheckRule, VfsSetupAction};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResult {
    pub label: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationReport {
    pub passed: bool,
    pub checks: Vec<CheckResult>,
    pub feedback: String,
}

/// Applies lab fixture setup actions strictly inside the isolated VFS and simulated runtime tables.
pub fn apply_setup(session: &mut ShellSession, actions: &[VfsSetupAction]) {
    let root = UserContext::root();
    let default_user = session.profile.default_user.clone();
    let home = session.home();

    for action in actions {
        match action {
            VfsSetupAction::Mkdir {
                path,
                mode,
                owner,
                group,
            } => {
                let resolved = expand_tilde(path, &home);
                let m = mode
                    .as_deref()
                    .and_then(|s| u16::from_str_radix(s, 8).ok())
                    .map(Mode::new)
                    .unwrap_or_else(|| Mode::new(0o755));
                let saved_quota = session.vfs.max_bytes();
                session.vfs.set_max_bytes(None);
                let _ = session.vfs.mkdir_all("/", &resolved, m, &root);
                let o = owner.as_deref().unwrap_or(&default_user);
                let g = group.as_deref().unwrap_or(o);
                let _ = session
                    .vfs
                    .chown("/", &resolved, Some(o), Some(g), false, &root);
                session.vfs.set_max_bytes(saved_quota);
            }
            VfsSetupAction::WriteFile {
                path,
                content,
                mode,
                owner,
                group,
            } => {
                let resolved = expand_tilde(path, &home);
                let m = mode
                    .as_deref()
                    .and_then(|s| u16::from_str_radix(s, 8).ok())
                    .map(Mode::new)
                    .unwrap_or_else(|| Mode::new(0o644));
                let o = owner.as_deref().unwrap_or(&default_user);
                let g = group.as_deref().unwrap_or(o);
                let (uid, gid) = session.vfs.lookup_uid_gid(o, Some(g));
                let _ = session
                    .vfs
                    .write_file_as(&resolved, content.as_bytes(), m, o, g, uid, gid);
            }
            VfsSetupAction::CreateSymlink { target, link_path } => {
                let resolved_link = expand_tilde(link_path, &home);
                let resolved_target = expand_tilde(target, &home);
                let _ = session.vfs.remove_file("/", &resolved_link, &root);
                if let Some((parent, _)) = resolved_link.rsplit_once('/') {
                    let p = if parent.is_empty() { "/" } else { parent };
                    let _ = session.vfs.mkdir_all("/", p, Mode::new(0o755), &root);
                }
                let _ = session
                    .vfs
                    .create_symlink("/", &resolved_target, &resolved_link, &root);
            }
            VfsSetupAction::RemovePath { path } => {
                let resolved = expand_tilde(path, &home);
                if session.vfs.is_dir("/", &resolved) {
                    let _ = session.vfs.remove_all("/", &resolved, &root);
                } else {
                    let _ = session.vfs.remove_file("/", &resolved, &root);
                }
            }
            VfsSetupAction::SetEnv { key, value } => {
                session.env.insert(key.clone(), value.clone());
            }
            VfsSetupAction::UnsetEnv { key } => {
                session.env.remove(key);
            }
            VfsSetupAction::RemovePackage { package } => {
                let _ = session.packages.remove(package);
                let stub = format!("/usr/bin/{}", package);
                let _ = session.vfs.remove_file("/", &stub, &root);
            }
            VfsSetupAction::InstallPackage { package } => {
                let _ = session.packages.install(package);
                let stub = format!("/usr/bin/{}", package);
                let _ = session.vfs.write_file_as(
                    &stub,
                    b"#!/bin/sh\n",
                    Mode::new(0o755),
                    "root",
                    "root",
                    0,
                    0,
                );
            }
            VfsSetupAction::SetDiskCapacity {
                max_bytes,
                extra_headroom_bytes,
            } => {
                let limit = if let Some(extra) = extra_headroom_bytes {
                    let used = session.vfs.disk_usage("/", "/").unwrap_or(0);
                    Some(used.saturating_add(*extra))
                } else {
                    *max_bytes
                };
                session.vfs.set_max_bytes(limit);
            }
            VfsSetupAction::SetServiceFailed { service, reason } => {
                if let Some(u) = session.services.units.get_mut(service) {
                    u.active = false;
                    u.failed = true;
                    u.failed_reason = Some(reason.clone());
                    u.main_pid = None;
                    u.memory_mb = 0.0;
                }
            }
            VfsSetupAction::StopService { service } => {
                if let Some(u) = session.services.units.get_mut(service) {
                    u.active = false;
                    u.failed = false;
                    u.failed_reason = None;
                    u.main_pid = None;
                    u.memory_mb = 0.0;
                }
            }
            VfsSetupAction::StartService { service } => {
                if let Some(u) = session.services.units.get_mut(service) {
                    u.active = true;
                    u.failed = false;
                    u.failed_reason = None;
                    u.main_pid = Some(518);
                }
            }
            VfsSetupAction::SpawnProcess { user, command } => {
                let exists = session
                    .processes
                    .processes
                    .iter()
                    .any(|p| p.command == *command);
                if !exists {
                    let _ = session.processes.spawn(user, command);
                }
            }
            VfsSetupAction::AddJournalLog {
                unit,
                priority,
                message,
            } => {
                let exists = session
                    .services
                    .journal
                    .iter()
                    .any(|j| j.unit == *unit && j.message == *message);
                if !exists {
                    session.services.journal.push(JournalEntry {
                        timestamp: Utc::now().format("%b %d %H:%M:%S").to_string(),
                        unit: unit.clone(),
                        priority: priority.clone(),
                        message: message.clone(),
                    });
                }
            }
            VfsSetupAction::ClearDnsServers => {
                session.network.dns_servers.clear();
            }
        }
    }
}

fn eval_rule(
    session: &ShellSession,
    last_exec: &ExecResult,
    lab_commands: &[String],
    rule: &CheckRule,
) -> (String, bool, String) {
    let root = UserContext::root();
    let home = session.home();

    match rule {
        CheckRule::AnyOf { label, rules } => {
            let mut sub_results = Vec::with_capacity(rules.len());
            let mut passed = false;
            for sub in rules {
                let (l, ok, _) = eval_rule(session, last_exec, lab_commands, sub);
                if ok {
                    passed = true;
                }
                sub_results.push(l);
            }
            let title = label
                .clone()
                .unwrap_or_else(|| format!("Any valid solution: {}", sub_results.join(" OR ")));
            (
                title,
                passed,
                if passed {
                    "Satisfied".into()
                } else {
                    "None of the accepted solutions matched yet".into()
                },
            )
        }
        CheckRule::AllOf { label, rules } => {
            let mut sub_results = Vec::with_capacity(rules.len());
            let mut passed = true;
            for sub in rules {
                let (l, ok, _) = eval_rule(session, last_exec, lab_commands, sub);
                if !ok {
                    passed = false;
                }
                sub_results.push(l);
            }
            let title = label.clone().unwrap_or_else(|| sub_results.join(" AND "));
            (
                title,
                passed,
                if passed {
                    "All conditions satisfied".into()
                } else {
                    "One or more required conditions are not met".into()
                },
            )
        }
        CheckRule::Not { label, rule: inner } => {
            let (inner_label, inner_ok, _) = eval_rule(session, last_exec, lab_commands, inner);
            let ok = !inner_ok;
            let title = label
                .clone()
                .unwrap_or_else(|| format!("Must NOT hold: {}", inner_label));
            (
                title,
                ok,
                if ok {
                    "Condition cleared".into()
                } else {
                    "Condition still active".into()
                },
            )
        }
        CheckRule::CommandUsed { value } => {
            let ok = last_exec.parsed_commands.iter().any(|c| c == value)
                || last_exec.stdout.contains(value)
                    && session.history.last().is_some_and(|h| h.contains(value));
            let ok_strict = last_exec.parsed_commands.iter().any(|c| c == value);
            let final_ok = ok_strict || (ok && value == "history");
            (
                format!("Used command `{}`", value),
                final_ok,
                if final_ok {
                    "Executed".into()
                } else {
                    format!("Expected command `{}` in your input", value)
                },
            )
        }
        CheckRule::CommandEverUsed { value } => {
            let ok = last_exec.parsed_commands.iter().any(|c| c == value)
                || lab_commands.iter().any(|c| c == value);
            (
                format!("Ran `{}` during investigation", value),
                ok,
                if ok {
                    "Executed".into()
                } else {
                    format!("Run `{}` to inspect or verify", value)
                },
            )
        }
        CheckRule::ExitCode { value } => {
            let expected: i32 = value.parse().unwrap_or(0);
            let ok = last_exec.exit_code == expected;
            (
                format!("Exit code equals {}", expected),
                ok,
                format!("Actual exit code: {}", last_exec.exit_code),
            )
        }
        CheckRule::StdoutContains { value } => {
            let plain = strip_ansi(&last_exec.stdout);
            let ok = plain.contains(value);
            (
                format!("Output contains `{}`", value),
                ok,
                if ok {
                    "Matched".into()
                } else {
                    "Not found in latest output".into()
                },
            )
        }
        CheckRule::StdoutRegex { value } => {
            let plain = strip_ansi(&last_exec.stdout);
            let ok = Regex::new(value).is_ok_and(|re| re.is_match(&plain));
            (
                format!("Output matches pattern `{}`", value),
                ok,
                if ok {
                    "Matched".into()
                } else {
                    "Pattern did not match output".into()
                },
            )
        }
        CheckRule::CwdEquals { value } => {
            let resolved = expand_tilde(value, &home);
            let ok = session.cwd == resolved;
            (
                format!("Directory is `{}`", value),
                ok,
                format!("Current directory: {}", session.cwd),
            )
        }
        CheckRule::FileExists { value } => {
            let resolved = expand_tilde(value, &home);
            let ok = session
                .vfs
                .stat("/", &resolved)
                .is_ok_and(|s| s.kind.is_file());
            (
                format!("File exists: `{}`", value),
                ok,
                if ok { "Found".into() } else { "Missing".into() },
            )
        }
        CheckRule::FileNotExists { value } => {
            let resolved = expand_tilde(value, &home);
            let ok = !session.vfs.exists("/", &resolved);
            (
                format!("Removed: `{}`", value),
                ok,
                if ok {
                    "Removed".into()
                } else {
                    "Still exists".into()
                },
            )
        }
        CheckRule::DirExists { value } => {
            let resolved = expand_tilde(value, &home);
            let ok = session.vfs.is_dir("/", &resolved);
            (
                format!("Directory exists: `{}`", value),
                ok,
                if ok { "Found".into() } else { "Missing".into() },
            )
        }
        CheckRule::FileContains { path, value } => {
            let resolved = expand_tilde(path, &home);
            let ok = session
                .vfs
                .read_to_string("/", &resolved, &root)
                .is_ok_and(|c| c.contains(value));
            (
                format!("`{}` contains `{}`", path, value),
                ok,
                if ok {
                    "Matched".into()
                } else {
                    "Content missing or file unreadable".into()
                },
            )
        }
        CheckRule::FileContainsAny { path, values } => {
            let resolved = expand_tilde(path, &home);
            let ok = session
                .vfs
                .read_to_string("/", &resolved, &root)
                .is_ok_and(|c| values.iter().any(|v| c.contains(v)));
            (
                format!("`{}` contains one of [{}]", path, values.join(", ")),
                ok,
                if ok {
                    "Matched".into()
                } else {
                    "None of the expected tokens found".into()
                },
            )
        }
        CheckRule::FileNotContains { path, value } => {
            let resolved = expand_tilde(path, &home);
            let ok = session
                .vfs
                .read_to_string("/", &resolved, &root)
                .is_ok_and(|c| !c.contains(value));
            (
                format!("`{}` does not contain `{}`", path, value),
                ok,
                if ok {
                    "Clean".into()
                } else {
                    "Disallowed content still present".into()
                },
            )
        }
        CheckRule::FileRegex { path, value } => {
            let resolved = expand_tilde(path, &home);
            let ok = Regex::new(value).is_ok_and(|re| {
                session
                    .vfs
                    .read_to_string("/", &resolved, &root)
                    .is_ok_and(|c| re.is_match(&c))
            });
            (
                format!("`{}` matches `{}`", path, value),
                ok,
                if ok {
                    "Matched".into()
                } else {
                    "Pattern did not match file contents".into()
                },
            )
        }
        CheckRule::FileMode { path, value } => {
            let resolved = expand_tilde(path, &home);
            let expected = u16::from_str_radix(value.trim_start_matches('0'), 8).unwrap_or(0);
            let actual = session
                .vfs
                .stat("/", &resolved)
                .ok()
                .map(|s| s.meta.mode.bits());
            let ok = actual == Some(expected);
            (
                format!("Permissions on `{}` are `{}`", path, value),
                ok,
                match actual {
                    Some(m) => format!("Current mode: {:03o}", m),
                    None => "File not found".into(),
                },
            )
        }
        CheckRule::FileModeOneOf { path, values } => {
            let resolved = expand_tilde(path, &home);
            let actual = session
                .vfs
                .stat("/", &resolved)
                .ok()
                .map(|s| s.meta.mode.bits());
            let ok = actual.is_some_and(|a| {
                values
                    .iter()
                    .any(|v| u16::from_str_radix(v.trim_start_matches('0'), 8).ok() == Some(a))
            });
            (
                format!(
                    "Permissions on `{}` are one of [{}]",
                    path,
                    values.join(", ")
                ),
                ok,
                match actual {
                    Some(m) => format!("Current mode: {:03o}", m),
                    None => "File not found".into(),
                },
            )
        }
        CheckRule::FileExecutable { path } => {
            let resolved = expand_tilde(path, &home);
            let actual = session
                .vfs
                .stat("/", &resolved)
                .ok()
                .map(|s| s.meta.mode.bits());
            let ok = actual.is_some_and(|m| m & 0o111 != 0);
            (
                format!("`{}` is executable", path),
                ok,
                match actual {
                    Some(m) if ok => format!("Executable ({:03o})", m),
                    Some(m) => format!("Not executable ({:03o})", m),
                    None => "File not found".into(),
                },
            )
        }
        CheckRule::FileOwner { path, value } => {
            let resolved = expand_tilde(path, &home);
            let actual = session.vfs.stat("/", &resolved).ok().map(|s| s.meta.owner);
            let ok = actual.as_deref() == Some(value.as_str());
            (
                format!("Owner of `{}` is `{}`", path, value),
                ok,
                format!(
                    "Current owner: {}",
                    actual.unwrap_or_else(|| "missing".into())
                ),
            )
        }
        CheckRule::FileGroup { path, value } => {
            let resolved = expand_tilde(path, &home);
            let actual = session.vfs.stat("/", &resolved).ok().map(|s| s.meta.group);
            let ok = actual.as_deref() == Some(value.as_str());
            (
                format!("Group of `{}` is `{}`", path, value),
                ok,
                format!(
                    "Current group: {}",
                    actual.unwrap_or_else(|| "missing".into())
                ),
            )
        }
        CheckRule::SymlinkTarget { path, value } => {
            let resolved = expand_tilde(path, &home);
            let target = session.vfs.read_link("/", &resolved).ok();
            let resolved_expected = expand_tilde(value, &home);
            let ok = target
                .as_deref()
                .is_some_and(|t| t == value || t == resolved_expected);
            (
                format!("Symlink `{}` points to `{}`", path, value),
                ok,
                match target {
                    Some(t) => format!("Current target: {}", t),
                    None => "Not a symlink or missing".into(),
                },
            )
        }
        CheckRule::SymlinkValid { path } => {
            let resolved = expand_tilde(path, &home);
            let is_link = session.vfs.read_link("/", &resolved).is_ok();
            let target_exists = session.vfs.exists("/", &resolved);
            let ok = is_link && target_exists;
            (
                format!("Symlink `{}` resolves cleanly", path),
                ok,
                if ok {
                    "Valid symlink".into()
                } else if is_link {
                    "Broken symlink (target missing)".into()
                } else {
                    "Not a symlink".into()
                },
            )
        }
        CheckRule::EnvEquals { key, value } => {
            let actual = session.env.get(key).map(String::as_str);
            let ok = actual == Some(value.as_str());
            (
                format!("`${}` equals `{}`", key, value),
                ok,
                format!("Current value: {}", actual.unwrap_or("(unset)")),
            )
        }
        CheckRule::EnvContains { key, value } => {
            let actual = session.env.get(key).map(String::as_str).unwrap_or("");
            let ok = actual.contains(value);
            (
                format!("`${}` contains `{}`", key, value),
                ok,
                if ok {
                    "Matched".into()
                } else {
                    format!(
                        "Current value: {}",
                        if actual.is_empty() { "(unset)" } else { actual }
                    )
                },
            )
        }
        CheckRule::PathContains { value } => {
            let actual = session.env.get("PATH").map(String::as_str).unwrap_or("");
            let ok = actual
                .split(':')
                .any(|part| part.trim().trim_end_matches('/') == value.trim_end_matches('/'));
            (
                format!("`$PATH` includes `{}`", value),
                ok,
                if ok {
                    "Directory present in PATH".into()
                } else {
                    format!(
                        "Current PATH: {}",
                        if actual.is_empty() { "(empty)" } else { actual }
                    )
                },
            )
        }
        CheckRule::ServiceActive { value } => {
            let ok = session.services.units.get(value).is_some_and(|u| u.active);
            (
                format!("Service `{}` is active", value),
                ok,
                if ok {
                    "Active (running)".into()
                } else if session.services.units.get(value).is_some_and(|u| u.failed) {
                    "Failed".into()
                } else {
                    "Inactive".into()
                },
            )
        }
        CheckRule::ServiceInactive { value } => {
            let ok = session.services.units.get(value).is_some_and(|u| !u.active);
            (
                format!("Service `{}` is stopped", value),
                ok,
                if ok {
                    "Inactive".into()
                } else {
                    "Still active".into()
                },
            )
        }
        CheckRule::ProcessAbsent { value } => {
            let ok = !session
                .processes
                .processes
                .iter()
                .any(|p| p.command.contains(value));
            (
                format!("Process `{}` stopped", value),
                ok,
                if ok {
                    "Not running".into()
                } else {
                    "Still running".into()
                },
            )
        }
        CheckRule::ProcessRunning { value } => {
            let ok = session
                .processes
                .processes
                .iter()
                .any(|p| p.command.contains(value));
            (
                format!("Process `{}` running", value),
                ok,
                if ok {
                    "Running".into()
                } else {
                    "Not running".into()
                },
            )
        }
        CheckRule::PackageInstalled { value } => {
            let ok = session.packages.is_installed(value);
            (
                format!("Package `{}` installed", value),
                ok,
                if ok {
                    "Installed".into()
                } else {
                    "Not installed".into()
                },
            )
        }
        CheckRule::PackageNotInstalled { value } => {
            let ok = !session.packages.is_installed(value);
            (
                format!("Package `{}` removed", value),
                ok,
                if ok {
                    "Not installed".into()
                } else {
                    "Still installed".into()
                },
            )
        }
        CheckRule::DiskUsageBelow { max_bytes } => {
            let used = session.vfs.disk_usage("/", "/").unwrap_or(0);
            let ok = used <= *max_bytes;
            (
                format!("Disk usage at most {} bytes", max_bytes),
                ok,
                format!("Current usage: {} bytes", used),
            )
        }
        CheckRule::DiskFreeAbove { min_bytes } => {
            let (ok, detail) = match session.vfs.max_bytes() {
                Some(cap) => {
                    let used = session.vfs.disk_usage("/", "/").unwrap_or(0);
                    let free = cap.saturating_sub(used);
                    (free >= *min_bytes, format!("Free space: {} bytes", free))
                }
                None => (true, "Unlimited simulated disk".into()),
            };
            (
                format!("Free disk space at least {} bytes", min_bytes),
                ok,
                detail,
            )
        }
    }
}

/// Evaluates all declarative checks for an active exercise or challenge against live session state.
pub fn verify_checks(
    session: &ShellSession,
    last_exec: &ExecResult,
    checks: &[CheckRule],
) -> VerificationReport {
    verify_checks_with_history(session, last_exec, &[], checks)
}

/// Evaluates all declarative checks with full session command history for the active lab.
pub fn verify_checks_with_history(
    session: &ShellSession,
    last_exec: &ExecResult,
    lab_commands: &[String],
    checks: &[CheckRule],
) -> VerificationReport {
    let mut results = Vec::new();
    let mut all_passed = true;

    for rule in checks {
        let (label, passed, detail) = eval_rule(session, last_exec, lab_commands, rule);
        if !passed {
            all_passed = false;
        }
        results.push(CheckResult {
            label,
            passed,
            detail,
        });
    }

    let feedback = if all_passed {
        "All checks passed! Task completed.".to_string()
    } else {
        let remaining = results.iter().filter(|r| !r.passed).count();
        format!(
            "{} check(s) remaining — check the list or open a hint.",
            remaining
        )
    };

    VerificationReport {
        passed: all_passed,
        checks: results,
        feedback,
    }
}

/// Strips ANSI escape sequences before checking plain-text command output.
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for nc in chars.by_ref() {
                if nc.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}
