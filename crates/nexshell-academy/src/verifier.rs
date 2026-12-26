use nexshell_shell::{ExecResult, ShellSession};
use nexshell_vfs::{Mode, UserContext};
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

/// Applies lab fixture setup actions strictly inside the isolated VFS and simulated service table.
pub fn apply_setup(session: &mut ShellSession, actions: &[VfsSetupAction]) {
    let root = UserContext::root();
    let default_user = session.profile.default_user.clone();

    for action in actions {
        match action {
            VfsSetupAction::Mkdir { path, mode } => {
                let m = mode
                    .as_deref()
                    .and_then(|s| u16::from_str_radix(s, 8).ok())
                    .map(Mode::new)
                    .unwrap_or_else(|| Mode::new(0o755));
                let _ = session.vfs.mkdir_all("/", path, m, &root);
                let _ = session.vfs.chown(
                    "/",
                    path,
                    Some(&default_user),
                    Some(&default_user),
                    false,
                    &root,
                );
            }
            VfsSetupAction::WriteFile {
                path,
                content,
                mode,
                owner,
                group,
            } => {
                let m = mode
                    .as_deref()
                    .and_then(|s| u16::from_str_radix(s, 8).ok())
                    .map(Mode::new)
                    .unwrap_or_else(|| Mode::new(0o644));
                let o = owner.as_deref().unwrap_or(&default_user);
                let g = group.as_deref().unwrap_or(o);
                let uid = if o == "root" {
                    0
                } else if o == "www-data" {
                    33
                } else {
                    1000
                };
                let gid = if g == "root" {
                    0
                } else if g == "www-data" {
                    33
                } else {
                    1000
                };
                let _ = session
                    .vfs
                    .write_file_as(path, content.as_bytes(), m, o, g, uid, gid);
            }
            VfsSetupAction::StopService { service } => {
                if let Some(u) = session.services.units.get_mut(service) {
                    u.active = false;
                    u.main_pid = None;
                    u.memory_mb = 0.0;
                }
            }
            VfsSetupAction::StartService { service } => {
                if let Some(u) = session.services.units.get_mut(service) {
                    u.active = true;
                    u.main_pid = Some(518);
                }
            }
        }
    }
}

/// Evaluates all declarative checks for an active exercise or challenge against live session state.
pub fn verify_checks(
    session: &ShellSession,
    last_exec: &ExecResult,
    checks: &[CheckRule],
) -> VerificationReport {
    let root = UserContext::root();
    let mut results = Vec::new();
    let mut all_passed = true;

    for rule in checks {
        let (label, passed, detail) = match rule {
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
                let ok = session.cwd == *value;
                (
                    format!("Directory is `{}`", value),
                    ok,
                    format!("Current directory: {}", session.cwd),
                )
            }
            CheckRule::FileExists { value } => {
                let ok = session.vfs.stat("/", value).is_ok_and(|s| s.kind.is_file());
                (
                    format!("File exists: `{}`", value),
                    ok,
                    if ok { "Found".into() } else { "Missing".into() },
                )
            }
            CheckRule::FileNotExists { value } => {
                let ok = !session.vfs.exists("/", value);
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
                let ok = session.vfs.is_dir("/", value);
                (
                    format!("Directory exists: `{}`", value),
                    ok,
                    if ok { "Found".into() } else { "Missing".into() },
                )
            }
            CheckRule::FileContains { path, value } => {
                let ok = session
                    .vfs
                    .read_to_string("/", path, &root)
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
            CheckRule::FileMode { path, value } => {
                let expected = u16::from_str_radix(value.trim_start_matches('0'), 8).unwrap_or(0);
                let actual = session.vfs.stat("/", path).ok().map(|s| s.meta.mode.bits());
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
            CheckRule::FileOwner { path, value } => {
                let actual = session.vfs.stat("/", path).ok().map(|s| s.meta.owner);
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
            CheckRule::ServiceActive { value } => {
                let ok = session.services.units.get(value).is_some_and(|u| u.active);
                (
                    format!("Service `{}` is active", value),
                    ok,
                    if ok {
                        "Active (running)".into()
                    } else {
                        "Inactive".into()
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
        };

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
