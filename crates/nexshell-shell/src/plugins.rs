use std::collections::BTreeSet;

use nexshell_vfs::{expand_tilde, normalize_path, split_parent_name, Mode};
use serde::{Deserialize, Serialize};

use crate::commands::CommandOutput;
use crate::registry::is_known_command;
use crate::ShellSession;

/// Current versioned NexShell sandboxed plugin manifest API.
pub const PLUGIN_API_VERSION: &str = "1.0";

const SHELL_KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "fi", "for", "in", "do", "done", "while", "function", "local",
    "return",
];

const FORBIDDEN_WRITE_PREFIXES: &[&str] = &[
    "/etc", "/bin", "/sbin", "/usr", "/root", "/proc", "/sys", "/dev", "/boot", "/lib",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginPermission {
    ReadVfs,
    WriteVfs,
    ReadEnv,
    ReadRuntime,
}

impl PluginPermission {
    pub fn as_str(self) -> &'static str {
        match self {
            PluginPermission::ReadVfs => "read_vfs",
            PluginPermission::WriteVfs => "write_vfs",
            PluginPermission::ReadEnv => "read_env",
            PluginPermission::ReadRuntime => "read_runtime",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginArgDoc {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginFlagDoc {
    pub flag: String,
    pub description: String,
}

/// Declarative, sandboxed command action — never spawns host processes or touches the host filesystem.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PluginCommandAction {
    PrintTemplate {
        template: String,
    },
    ReadVfsFile {
        path: String,
        #[serde(default)]
        arg_index: Option<usize>,
    },
    ListVfsDir {
        path: String,
        #[serde(default)]
        arg_index: Option<usize>,
    },
    WriteVfsFile {
        path: String,
        template: String,
        #[serde(default)]
        append: bool,
    },
    InspectRuntime {
        /// "services" | "processes" | "packages"
        target: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginCommandSpec {
    pub name: String,
    pub summary: String,
    pub syntax: String,
    #[serde(default)]
    pub args: Vec<PluginArgDoc>,
    #[serde(default)]
    pub flags: Vec<PluginFlagDoc>,
    #[serde(default)]
    pub examples: Vec<String>,
    pub action: PluginCommandAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginEducationalModule {
    pub title: String,
    pub summary: String,
    pub content: String,
    #[serde(default)]
    pub tips: Vec<String>,
    #[serde(default)]
    pub example_commands: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub api_version: String,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub min_app_version: String,
    pub author: String,
    pub description: String,
    #[serde(default)]
    pub permissions: Vec<PluginPermission>,
    #[serde(default)]
    pub commands: Vec<PluginCommandSpec>,
    #[serde(default)]
    pub modules: Vec<PluginEducationalModule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledPlugin {
    pub manifest: PluginManifest,
    pub enabled: bool,
    #[serde(default)]
    pub built_in_sample: bool,
    #[serde(default)]
    pub compatible: bool,
    #[serde(default)]
    pub compatibility_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisteredPluginCommand {
    pub plugin_id: String,
    pub plugin_name: String,
    pub plugin_version: String,
    pub permissions: Vec<PluginPermission>,
    pub spec: PluginCommandSpec,
}

fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw.trim().trim_start_matches('v');
    let mut parts = cleaned.split('.').map(|p| {
        p.split(['-', '+'])
            .next()
            .unwrap_or("0")
            .parse::<u64>()
            .ok()
    });
    let major = parts.next()??;
    let minor = parts.next().unwrap_or(Some(0))?;
    let patch = parts.next().unwrap_or(Some(0))?;
    Some((major, minor, patch))
}

fn is_valid_plugin_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 48 {
        return false;
    }
    let mut chars = id.chars();
    let first = chars.next().unwrap();
    if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
        return false;
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn is_valid_cmd_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 32 {
        return false;
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap();
    if !first.is_ascii_lowercase() {
        return false;
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn is_safe_static_write_path(raw: &str) -> bool {
    if raw.contains('\0') || raw.trim().is_empty() {
        return false;
    }
    if raw.starts_with("~/") {
        let norm = normalize_path(
            "/home/_plugin_check",
            &raw.replacen('~', "/home/_plugin_check", 1),
        );
        return norm.starts_with("/home/_plugin_check/");
    }
    if raw.starts_with('/') {
        let norm = normalize_path("/", raw);
        if FORBIDDEN_WRITE_PREFIXES
            .iter()
            .any(|p| norm == *p || norm.starts_with(&format!("{}/", p)))
        {
            return false;
        }
        return norm.starts_with("/tmp/");
    }
    false
}

fn is_runtime_write_path_allowed(resolved: &str, home: &str) -> bool {
    let norm_home = home.trim_end_matches('/');
    let home_prefix = format!("{}/", norm_home);
    resolved.starts_with("/tmp/") || resolved.starts_with(&home_prefix)
}

pub fn check_plugin_compatibility(manifest: &PluginManifest, app_version: &str) -> (bool, String) {
    let major = manifest.api_version.trim().split('.').next().unwrap_or("");
    if major != "1" {
        return (
            false,
            format!(
                "Incompatible plugin API v{} (expected v1.x)",
                manifest.api_version
            ),
        );
    }
    if !manifest.min_app_version.trim().is_empty() {
        match (
            parse_semver_tuple(app_version),
            parse_semver_tuple(&manifest.min_app_version),
        ) {
            (Some(cur), Some(req)) if cur < req => {
                return (
                    false,
                    format!(
                        "Requires NexShell v{} or newer (running v{})",
                        manifest.min_app_version, app_version
                    ),
                );
            }
            (_, None) => {
                return (
                    false,
                    format!("Invalid min_app_version '{}'", manifest.min_app_version),
                );
            }
            _ => {}
        }
    }
    (
        true,
        format!("Compatible with Plugin API v{}", PLUGIN_API_VERSION),
    )
}

/// Validates schema, API/version compatibility, naming, collisions, and sandbox permission rules.
pub fn validate_plugin_manifest(
    manifest: &PluginManifest,
    app_version: &str,
) -> Result<(), String> {
    let (compat, note) = check_plugin_compatibility(manifest, app_version);
    if !compat {
        return Err(note);
    }
    if !is_valid_plugin_id(&manifest.id) {
        return Err(format!(
            "Invalid plugin id '{}': use lowercase letters, digits, '-' or '_' (max 48 chars).",
            manifest.id
        ));
    }
    if manifest.name.trim().is_empty() {
        return Err("Plugin name must not be empty.".into());
    }
    if manifest.version.trim().is_empty() {
        return Err("Plugin version must not be empty.".into());
    }
    if manifest.description.trim().is_empty() {
        return Err("Plugin description must not be empty.".into());
    }

    let perms: BTreeSet<PluginPermission> = manifest.permissions.iter().copied().collect();
    let mut seen_cmds = BTreeSet::new();

    for cmd in &manifest.commands {
        if !is_valid_cmd_name(&cmd.name) {
            return Err(format!(
                "Invalid plugin command name '{}': start with lowercase ASCII letter and use [a-z0-9_-].",
                cmd.name
            ));
        }
        if is_known_command(&cmd.name) || SHELL_KEYWORDS.contains(&cmd.name.as_str()) {
            return Err(format!(
                "Plugin command '{}' cannot shadow built-in command or shell keyword.",
                cmd.name
            ));
        }
        if !seen_cmds.insert(cmd.name.clone()) {
            return Err(format!(
                "Duplicate command '{}' declared inside plugin '{}'.",
                cmd.name, manifest.id
            ));
        }
        if cmd.summary.trim().is_empty() || cmd.syntax.trim().is_empty() {
            return Err(format!(
                "Plugin command '{}' requires non-empty summary and syntax.",
                cmd.name
            ));
        }

        match &cmd.action {
            PluginCommandAction::PrintTemplate { template } => {
                if template.contains("{{env:") && !perms.contains(&PluginPermission::ReadEnv) {
                    return Err(format!(
                        "Command '{}' reads environment variables ({{{{env:...}}}}) without declaring 'read_env' permission.",
                        cmd.name
                    ));
                }
            }
            PluginCommandAction::ReadVfsFile { .. } | PluginCommandAction::ListVfsDir { .. } => {
                if !perms.contains(&PluginPermission::ReadVfs) {
                    return Err(format!(
                        "Command '{}' reads from the virtual filesystem without declaring 'read_vfs' permission.",
                        cmd.name
                    ));
                }
            }
            PluginCommandAction::WriteVfsFile { path, template, .. } => {
                if !perms.contains(&PluginPermission::WriteVfs) {
                    return Err(format!(
                        "Command '{}' writes to the virtual filesystem without declaring 'write_vfs' permission.",
                        cmd.name
                    ));
                }
                if template.contains("{{env:") && !perms.contains(&PluginPermission::ReadEnv) {
                    return Err(format!(
                        "Command '{}' uses {{{{env:...}}}} without declaring 'read_env' permission.",
                        cmd.name
                    ));
                }
                if !is_safe_static_write_path(path) {
                    return Err(format!(
                        "Plugin write path '{}' is forbidden. Plugins may only write under '/tmp/' or '~/'.",
                        path
                    ));
                }
            }
            PluginCommandAction::InspectRuntime { target } => {
                if !perms.contains(&PluginPermission::ReadRuntime) {
                    return Err(format!(
                        "Command '{}' inspects simulated runtime without declaring 'read_runtime' permission.",
                        cmd.name
                    ));
                }
                if !matches!(target.as_str(), "services" | "processes" | "packages") {
                    return Err(format!(
                        "Unknown runtime target '{}' in command '{}' (expected services, processes, or packages).",
                        target, cmd.name
                    ));
                }
            }
        }
    }

    Ok(())
}

fn render_template(
    template: &str,
    session: &ShellSession,
    perms: &[PluginPermission],
    args: &[String],
    stdin: &str,
) -> Result<String, String> {
    let mut out = template
        .replace("{{args}}", &args.join(" "))
        .replace("{{arg1}}", args.first().map(String::as_str).unwrap_or(""))
        .replace("{{arg2}}", args.get(1).map(String::as_str).unwrap_or(""))
        .replace("{{argc}}", &args.len().to_string())
        .replace("{{cwd}}", &session.cwd)
        .replace("{{user}}", &session.user.username)
        .replace("{{distro}}", session.profile.id.as_str())
        .replace("{{hostname}}", &session.profile.hostname)
        .replace("{{stdin}}", stdin.trim_end_matches('\n'));

    while let Some(start) = out.find("{{env:") {
        let rest = &out[start + 6..];
        let Some(end_rel) = rest.find("}}") else {
            break;
        };
        let key = &rest[..end_rel];
        if !perms.contains(&PluginPermission::ReadEnv) {
            return Err("plugin permission denied: 'read_env' required for {{env:...}}".into());
        }
        let val = session.env.get(key).cloned().unwrap_or_default();
        out.replace_range(start..start + 6 + end_rel + 2, &val);
    }
    Ok(out)
}

/// Executes a registered sandboxed plugin command strictly inside the simulated environment.
pub fn execute_plugin_command(
    session: &mut ShellSession,
    cmd: &RegisteredPluginCommand,
    args: &[String],
    stdin: &str,
) -> CommandOutput {
    let has = |p: PluginPermission| cmd.permissions.contains(&p);
    let home = session.home();

    match &cmd.spec.action {
        PluginCommandAction::PrintTemplate { template } => {
            match render_template(template, session, &cmd.permissions, args, stdin) {
                Ok(mut text) => {
                    if !text.ends_with('\n') && !text.is_empty() {
                        text.push('\n');
                    }
                    CommandOutput::ok(text)
                }
                Err(e) => CommandOutput::err(format!("{}: {}\n", cmd.spec.name, e), 1),
            }
        }
        PluginCommandAction::ReadVfsFile { path, arg_index } => {
            if !has(PluginPermission::ReadVfs) {
                return CommandOutput::err(
                    format!(
                        "{}: plugin '{}' lacks 'read_vfs' permission\n",
                        cmd.spec.name, cmd.plugin_id
                    ),
                    1,
                );
            }
            let raw = arg_index
                .and_then(|i| args.get(i))
                .map(String::as_str)
                .unwrap_or(path.as_str());
            let resolved = normalize_path(&session.cwd, &expand_tilde(raw, &home));
            match session.vfs.read_to_string("/", &resolved, &session.user) {
                Ok(content) => CommandOutput::ok(content),
                Err(e) => CommandOutput::err(format!("{}: {}\n", cmd.spec.name, e), 1),
            }
        }
        PluginCommandAction::ListVfsDir { path, arg_index } => {
            if !has(PluginPermission::ReadVfs) {
                return CommandOutput::err(
                    format!(
                        "{}: plugin '{}' lacks 'read_vfs' permission\n",
                        cmd.spec.name, cmd.plugin_id
                    ),
                    1,
                );
            }
            let raw = arg_index
                .and_then(|i| args.get(i))
                .map(String::as_str)
                .unwrap_or(path.as_str());
            let resolved = normalize_path(&session.cwd, &expand_tilde(raw, &home));
            match session.vfs.list_dir("/", &resolved, &session.user) {
                Ok(entries) => {
                    let mut names: Vec<String> = entries
                        .into_iter()
                        .map(|e| {
                            if e.kind.is_dir() {
                                format!("{}/", e.name)
                            } else {
                                e.name
                            }
                        })
                        .collect();
                    names.sort();
                    if names.is_empty() {
                        CommandOutput::ok_empty()
                    } else {
                        CommandOutput::ok(format!("{}\n", names.join("\n")))
                    }
                }
                Err(e) => CommandOutput::err(format!("{}: {}\n", cmd.spec.name, e), 1),
            }
        }
        PluginCommandAction::WriteVfsFile {
            path,
            template,
            append,
        } => {
            if !has(PluginPermission::WriteVfs) {
                return CommandOutput::err(
                    format!(
                        "{}: plugin '{}' lacks 'write_vfs' permission\n",
                        cmd.spec.name, cmd.plugin_id
                    ),
                    1,
                );
            }
            let resolved = normalize_path(&session.cwd, &expand_tilde(path, &home));
            if !is_runtime_write_path_allowed(&resolved, &home) {
                return CommandOutput::err(
                    format!(
                        "{}: sandbox denied write to '{}' (allowed: /tmp/ or ~/)\n",
                        cmd.spec.name, resolved
                    ),
                    1,
                );
            }
            let rendered = match render_template(template, session, &cmd.permissions, args, stdin) {
                Ok(r) => r,
                Err(e) => return CommandOutput::err(format!("{}: {}\n", cmd.spec.name, e), 1),
            };
            let (parent, _) = split_parent_name(&resolved);
            if !parent.is_empty() && parent != "/" && !session.vfs.exists("/", &parent) {
                let _ = session
                    .vfs
                    .mkdir_all("/", &parent, Mode::new(0o755), &session.user);
            }
            let bytes = if *append {
                let mut existing = session
                    .vfs
                    .read_file("/", &resolved, &session.user)
                    .unwrap_or_default();
                existing.extend_from_slice(rendered.as_bytes());
                existing
            } else {
                rendered.as_bytes().to_vec()
            };
            match session
                .vfs
                .write_file("/", &resolved, &bytes, &session.user)
            {
                Ok(_) => CommandOutput::ok(format!(
                    "Wrote {} byte(s) to {}\n",
                    rendered.len(),
                    resolved
                )),
                Err(e) => CommandOutput::err(format!("{}: {}\n", cmd.spec.name, e), 1),
            }
        }
        PluginCommandAction::InspectRuntime { target } => {
            if !has(PluginPermission::ReadRuntime) {
                return CommandOutput::err(
                    format!(
                        "{}: plugin '{}' lacks 'read_runtime' permission\n",
                        cmd.spec.name, cmd.plugin_id
                    ),
                    1,
                );
            }
            match target.as_str() {
                "services" => {
                    let mut out = format!(
                        "NexShell Pre-Check — Services ({})\n",
                        session.profile.hostname
                    );
                    for u in session.services.units.values() {
                        let status = if u.active { "ACTIVE" } else { "STOPPED" };
                        let port = u
                            .listen_port
                            .as_ref()
                            .map(|(p, proto)| format!(" :{}/{}", p, proto))
                            .unwrap_or_default();
                        out.push_str(&format!("  [{:<7}] {}{}\n", status, u.name, port));
                    }
                    CommandOutput::ok(out)
                }
                "processes" => {
                    let mut out = format!(
                        "Active simulated processes: {}\n",
                        session.processes.processes.len()
                    );
                    for p in session.processes.processes.iter().take(15) {
                        out.push_str(&format!("  PID {:>4}  {:<8}  {}\n", p.pid, p.user, p.command));
                    }
                    CommandOutput::ok(out)
                }
                "packages" => CommandOutput::ok(format!(
                    "Distribution: {} ({})\nPackage manager: {}\nInstalled packages: {}\nAvailable catalog: {}\n",
                    session.profile.name,
                    session.profile.version,
                    session.profile.package_manager,
                    session.packages.installed.len(),
                    session.packages.available.len()
                )),
                other => CommandOutput::err(
                    format!("{}: unsupported runtime target '{}'\n", cmd.spec.name, other),
                    1,
                ),
            }
        }
    }
}

/// Bundled safe sample plugins illustrating NexShell's versioned Plugin API v1.0.
pub fn bundled_sample_plugins(app_version: &str) -> Vec<InstalledPlugin> {
    let samples = vec![
        (
            PluginManifest {
                api_version: "1.0".into(),
                id: "sys-checklist".into(),
                name: "System Health Checklist".into(),
                version: "1.0.0".into(),
                min_app_version: "1.0.0".into(),
                author: "NexShell Team".into(),
                description: "Adds a read-only `syscheck` command summarizing simulated services plus a pre-deploy checklist guide.".into(),
                permissions: vec![PluginPermission::ReadRuntime],
                commands: vec![PluginCommandSpec {
                    name: "syscheck".into(),
                    summary: "Summarize simulated systemd service states and listening ports.".into(),
                    syntax: "syscheck".into(),
                    args: vec![],
                    flags: vec![],
                    examples: vec!["syscheck".into()],
                    action: PluginCommandAction::InspectRuntime {
                        target: "services".into(),
                    },
                }],
                modules: vec![PluginEducationalModule {
                    title: "Linux Pre-Deploy Health Checklist".into(),
                    summary: "A repeatable 4-step readiness verification before shipping changes.".into(),
                    content: "Before restarting production services, verify (1) target units are active, (2) listening sockets match expectations, (3) disk usage has headroom, and (4) recent journal logs show no critical errors.".into(),
                    tips: vec![
                        "Run `syscheck` first for a fast simulated service snapshot.".into(),
                        "Follow up with `ss -tuln` and `journalctl -u nginx`.".into(),
                    ],
                    example_commands: vec![
                        "syscheck".into(),
                        "ss -tuln".into(),
                        "systemctl status nginx".into(),
                    ],
                }],
            },
            true,
        ),
        (
            PluginManifest {
                api_version: "1.0".into(),
                id: "perm-calc".into(),
                name: "Permissions Quick Reference".into(),
                version: "1.0.0".into(),
                min_app_version: "1.0.0".into(),
                author: "NexShell Team".into(),
                description: "Adds `permcalc` for instant octal/symbolic POSIX permission cheatsheet output inside the terminal.".into(),
                permissions: vec![],
                commands: vec![PluginCommandSpec {
                    name: "permcalc".into(),
                    summary: "Print a concise POSIX octal & symbolic chmod permission cheat sheet.".into(),
                    syntax: "permcalc [MODE]".into(),
                    args: vec![PluginArgDoc {
                        name: "MODE".into(),
                        description: "Optional note or mode you are checking (e.g. 644, 755).".into(),
                    }],
                    flags: vec![],
                    examples: vec!["permcalc".into(), "permcalc 755".into()],
                    action: PluginCommandAction::PrintTemplate {
                        template: "POSIX Permission Quick Reference (query: {{arg1}})\n  600 (-rw-------)  Owner rw — private SSH keys & secrets\n  640 (-rw-r-----)  Owner rw, group r — service configs\n  644 (-rw-r--r--)  Owner rw, everyone r — public files/HTML\n  700 (drwx------)  Owner rwx — private dirs (~/.ssh, /root)\n  755 (drwxr-xr-x)  Owner rwx, everyone rx — scripts & dirs\n  Tip: r=4, w=2, x=1  |  User: {{user}}  CWD: {{cwd}}\n".into(),
                    },
                }],
                modules: vec![PluginEducationalModule {
                    title: "Octal & Symbolic Permissions Reference".into(),
                    summary: "Translate between rwx letters and 3-digit chmod numbers effortlessly.".into(),
                    content: "Every POSIX mode sums three bits per class (owner, group, other): Read = 4, Write = 2, Execute = 1. For example, 7 = 4+2+1 (rwx), 5 = 4+1 (r-x), and 0 = none (---).".into(),
                    tips: vec![
                        "Use `chmod 600` for private keys and `chmod 644` for config files.".into(),
                        "Directories need the execute (`x`) bit so users can enter (`cd`) them.".into(),
                    ],
                    example_commands: vec![
                        "permcalc 755".into(),
                        "ls -la ~/scripts".into(),
                    ],
                }],
            },
            true,
        ),
        (
            PluginManifest {
                api_version: "1.0".into(),
                id: "log-note".into(),
                name: "Incident Log Notetaker".into(),
                version: "1.0.0".into(),
                min_app_version: "1.0.0".into(),
                author: "NexShell Team".into(),
                description: "Sample write-sandboxed plugin adding `lognote <message>` to append timestamp-free incident notes to /tmp/incident_notes.log.".into(),
                permissions: vec![PluginPermission::WriteVfs, PluginPermission::ReadEnv],
                commands: vec![PluginCommandSpec {
                    name: "lognote".into(),
                    summary: "Append an incident note line into /tmp/incident_notes.log inside the VFS.".into(),
                    syntax: "lognote <MESSAGE>".into(),
                    args: vec![PluginArgDoc {
                        name: "MESSAGE".into(),
                        description: "Short investigation note to append.".into(),
                    }],
                    flags: vec![],
                    examples: vec![
                        "lognote Checked nginx status".into(),
                        "cat /tmp/incident_notes.log".into(),
                    ],
                    action: PluginCommandAction::WriteVfsFile {
                        path: "/tmp/incident_notes.log".into(),
                        template: "[{{user}}@{{hostname}} {{cwd}}] {{args}}\n".into(),
                        append: true,
                    },
                }],
                modules: vec![PluginEducationalModule {
                    title: "Incident Logging in /tmp".into(),
                    summary: "How write-permission plugins remain strictly confined to /tmp/ and ~/.".into(),
                    content: "Plugins requesting `write_vfs` are double-checked at both manifest validation time and command execution time so they can only write under `/tmp/` or your simulated home directory — never `/etc`, `/usr`, or the host disk.".into(),
                    tips: vec![
                        "Enable this plugin in Settings -> Plugins to try `lognote`.".into(),
                    ],
                    example_commands: vec![
                        "lognote Investigating port 80 outage".into(),
                        "cat /tmp/incident_notes.log".into(),
                    ],
                }],
            },
            false,
        ),
    ];

    samples
        .into_iter()
        .map(|(manifest, enabled)| {
            let (compatible, compatibility_note) =
                check_plugin_compatibility(&manifest, app_version);
            InstalledPlugin {
                manifest,
                enabled,
                built_in_sample: true,
                compatible,
                compatibility_note,
            }
        })
        .collect()
}
