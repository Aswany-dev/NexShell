pub mod archive;
pub mod docker;
pub mod files;
pub mod git;
pub mod nav;
pub mod network;
pub mod perms;
pub mod pkg;
pub mod proc;
pub mod ssh;
pub mod sys;
pub mod systemd;
pub mod text;

use nexshell_vfs::{can_exec_file, expand_tilde, normalize_path, NodeKind};

use crate::ShellSession;

/// Unified output returned by every simulated command handler.
#[derive(Debug, Default)]
pub struct CommandOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub cleared: bool,
}

impl CommandOutput {
    pub fn ok(stdout: impl Into<String>) -> Self {
        Self {
            stdout: stdout.into(),
            stderr: String::new(),
            exit_code: 0,
            cleared: false,
        }
    }

    pub fn ok_empty() -> Self {
        Self::default()
    }

    pub fn err(stderr: impl Into<String>, code: i32) -> Self {
        Self {
            stdout: String::new(),
            stderr: stderr.into(),
            exit_code: code,
            cleared: false,
        }
    }

    pub fn mixed(stdout: impl Into<String>, stderr: impl Into<String>, exit_code: i32) -> Self {
        Self {
            stdout: stdout.into(),
            stderr: stderr.into(),
            exit_code,
            cleared: false,
        }
    }
}

/// Formats bytes into human-readable units (e.g. `4.0K`, `1.2M`).
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "K", "M", "G", "T"];
    if bytes < 1024 {
        return format!("{}", bytes);
    }
    let mut val = bytes as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx + 1 < UNITS.len() {
        val /= 1024.0;
        idx += 1;
    }
    if val >= 10.0 {
        format!("{:.0}{}", val, UNITS[idx])
    } else {
        format!("{:.1}{}", val, UNITS[idx])
    }
}

/// Expands a leading `~` and normalizes relative to `session.cwd`.
pub fn resolve_arg_path(session: &ShellSession, raw: &str) -> String {
    let expanded = expand_tilde(raw, &session.home());
    normalize_path(&session.cwd, &expanded)
}

fn command_in_path(session: &ShellSession, name: &str) -> bool {
    let Some(spec) = crate::registry::find_command_spec(name) else {
        return true; // Unknown commands fall through to normal "command not found"
    };
    if spec.is_builtin {
        return true;
    }
    let path_val = session.env.get("PATH").map(String::as_str).unwrap_or("");
    if path_val.is_empty() {
        return false;
    }
    const STD_BIN_DIRS: &[&str] = &["/usr/bin", "/bin", "/usr/local/bin", "/usr/sbin", "/sbin"];
    for raw_dir in path_val.split(':') {
        let dir = raw_dir.trim().trim_end_matches('/');
        if dir.is_empty() {
            continue;
        }
        if STD_BIN_DIRS.contains(&dir) {
            return true;
        }
        if session.vfs.exists("/", &format!("{}/{}", dir, name)) {
            return true;
        }
    }
    false
}

/// Central dispatcher routing a command name to its simulated implementation or executable VFS script.
pub fn dispatch_command(
    session: &mut ShellSession,
    name: &str,
    args: &[String],
    stdin: &str,
    depth: usize,
) -> CommandOutput {
    dispatch_command_inner(session, name, args, stdin, depth, true)
}

fn dispatch_command_inner(
    session: &mut ShellSession,
    name: &str,
    args: &[String],
    stdin: &str,
    depth: usize,
    check_path: bool,
) -> CommandOutput {
    // Executable script path inside VFS (e.g. ./script.sh or /home/learner/scripts/hello.sh)
    if name.contains('/') {
        return run_vfs_executable(session, name, args, stdin, depth);
    }

    if check_path && !command_in_path(session, name) {
        return CommandOutput::err(
            format!("bash: {}: command not found (check $PATH)\n", name),
            127,
        );
    }

    match name {
        // Navigation
        "pwd" => nav::cmd_pwd(session),
        "cd" => nav::cmd_cd(session, args),
        "ls" => nav::cmd_ls(session, args),
        "tree" => nav::cmd_tree(session, args),
        "realpath" => nav::cmd_realpath(session, args),
        "basename" => nav::cmd_basename(args),
        "dirname" => nav::cmd_dirname(args),

        // Files
        "mkdir" => files::cmd_mkdir(session, args),
        "touch" => files::cmd_touch(session, args),
        "cp" => files::cmd_cp(session, args),
        "mv" => files::cmd_mv(session, args),
        "rm" => files::cmd_rm(session, args),
        "rmdir" => files::cmd_rmdir(session, args),
        "ln" => files::cmd_ln(session, args),
        "stat" => files::cmd_stat(session, args),
        "file" => files::cmd_file(session, args),
        "readlink" => files::cmd_readlink(session, args),
        "find" => files::cmd_find(session, args),

        // Text processing
        "echo" => text::cmd_echo(args),
        "printf" => text::cmd_printf(args),
        "cat" => text::cmd_cat(session, args, stdin),
        "head" => text::cmd_head(session, args, stdin),
        "tail" => text::cmd_tail(session, args, stdin),
        "wc" => text::cmd_wc(session, args, stdin),
        "grep" | "egrep" => text::cmd_grep(session, args, stdin),
        "sort" => text::cmd_sort(session, args, stdin),
        "uniq" => text::cmd_uniq(session, args, stdin),
        "cut" => text::cmd_cut(session, args, stdin),
        "tr" => text::cmd_tr(args, stdin),
        "diff" => text::cmd_diff(session, args),
        "tee" => text::cmd_tee(session, args, stdin),
        "xargs" => text::cmd_xargs(session, args, stdin, depth),
        "sed" => text::cmd_sed(session, args, stdin),
        "awk" | "gawk" => text::cmd_awk(session, args, stdin),

        // Permissions & identity
        "chmod" => perms::cmd_chmod(session, args),
        "chown" => perms::cmd_chown(session, args),
        "chgrp" => perms::cmd_chgrp(session, args),
        "umask" => perms::cmd_umask(session, args),
        "id" => perms::cmd_id(session, args),
        "groups" => perms::cmd_groups(session),
        "whoami" => CommandOutput::ok(format!("{}\n", session.user.username)),
        "sudo" => perms::cmd_sudo(session, args, stdin, depth),
        "su" => perms::cmd_su(session, args),

        // System, shell builtins & docs
        "hostname" => sys::cmd_hostname(session, args),
        "uname" => sys::cmd_uname(session, args),
        "date" => sys::cmd_date(args),
        "uptime" => sys::cmd_uptime(session),
        "cal" => sys::cmd_cal(),
        "env" | "printenv" => sys::cmd_env(session, args),
        "export" => sys::cmd_export(session, args),
        "unset" => sys::cmd_unset(session, args),
        "alias" => sys::cmd_alias(session, args),
        "unalias" => sys::cmd_unalias(session, args),
        "history" => sys::cmd_history(session, args),
        "clear" => CommandOutput {
            cleared: true,
            ..Default::default()
        },
        "which" => sys::cmd_which(session, args),
        "type" => sys::cmd_type(session, args),
        "help" => sys::cmd_help(session),
        "man" => sys::cmd_man(session, args),
        "neofetch" => sys::cmd_neofetch(session),
        "true" => CommandOutput::ok_empty(),
        "false" => CommandOutput::err("", 1),
        "exit" => sys::cmd_exit(session, args),
        "sleep" => CommandOutput::ok_empty(),
        "test" | "[" => sys::cmd_test(session, name, args),
        "seq" => sys::cmd_seq(args),
        "expr" => sys::cmd_expr(args),
        "bash" | "sh" | "zsh" => sys::cmd_shell_run(session, args, depth),
        "source" | "." => sys::cmd_source(session, args, depth),

        // Processes & storage
        "ps" => proc::cmd_ps(session, args),
        "kill" => proc::cmd_kill(session, args),
        "pkill" => proc::cmd_pkill(session, args),
        "nice" => proc::cmd_nice(session, args, stdin, depth),
        "renice" => proc::cmd_renice(session, args),
        "top" | "htop" => proc::cmd_top(session),
        "free" => proc::cmd_free(args),
        "df" => proc::cmd_df(session, args),
        "du" => proc::cmd_du(session, args),
        "lsblk" => proc::cmd_lsblk(),

        // Archives
        "tar" => archive::cmd_tar(session, args),
        "gzip" => archive::cmd_gzip(session, args, false),
        "gunzip" => archive::cmd_gzip(session, args, true),

        // Services & logs
        "systemctl" => systemd::cmd_systemctl(session, args),
        "journalctl" => systemd::cmd_journalctl(session, args),

        // Simulated networking
        "curl" => network::cmd_curl(session, args),
        "wget" => network::cmd_wget(session, args),
        "ssh" => ssh::cmd_ssh(session, args),
        "ssh-keygen" => ssh::cmd_ssh_keygen(session, args),
        "ssh-copy-id" => ssh::cmd_ssh_copy_id(session, args),
        "scp" => ssh::cmd_scp(session, args),
        "ping" => network::cmd_ping(session, args),
        "traceroute" => network::cmd_traceroute(session, args),
        "ip" => network::cmd_ip(session, args),
        "ifconfig" => network::cmd_ifconfig(session),
        "ufw" => network::cmd_ufw(session, args),
        "ss" => network::cmd_ss(session, args),
        "netstat" => network::cmd_ss(session, args),
        "dig" => network::cmd_dig(session, args),
        "nslookup" => network::cmd_nslookup(session, args),
        "nmap" => network::cmd_nmap(session, args),
        "docker" => docker::cmd_docker(session, args),
        "git" => git::cmd_git(session, args),

        // Distro-specific package managers
        "apt" => pkg::cmd_apt(session, "apt", args),
        "apt-get" => pkg::cmd_apt(session, "apt-get", args),
        "dpkg" => pkg::cmd_dpkg(session, args),
        "pacman" => pkg::cmd_pacman(session, "pacman", args),
        "yay" => pkg::cmd_pacman(session, "yay", args),
        "dnf" => pkg::cmd_dnf(session, args),

        other => CommandOutput::err(format!("{}: command not found\n", other), 127),
    }
}

fn run_vfs_executable(
    session: &mut ShellSession,
    raw_path: &str,
    args: &[String],
    stdin: &str,
    depth: usize,
) -> CommandOutput {
    if depth >= 8 {
        return CommandOutput::err("bash: script recursion limit exceeded\n", 1);
    }
    let path = resolve_arg_path(session, raw_path);
    const STD_BIN_PREFIXES: &[&str] = &["/usr/bin/", "/bin/", "/usr/sbin/", "/sbin/"];
    for prefix in STD_BIN_PREFIXES {
        if let Some(cmd_name) = path.strip_prefix(prefix) {
            if !cmd_name.contains('/') && crate::registry::is_known_command(cmd_name) {
                let uninstalled_pkg = session.packages.available.contains_key(cmd_name)
                    && !session.packages.is_installed(cmd_name);
                if session.vfs.exists("/", &path)
                    || ((*prefix == "/usr/bin/" || *prefix == "/bin/") && !uninstalled_pkg)
                {
                    return dispatch_command_inner(session, cmd_name, args, stdin, depth, false);
                }
            }
        }
    }
    let stat = match session.vfs.stat("/", &path) {
        Ok(s) => s,
        Err(e) => return CommandOutput::err(format!("bash: {}\n", e), 127),
    };
    if matches!(stat.kind, NodeKind::Directory { .. }) {
        return CommandOutput::err(format!("bash: {}: Is a directory\n", raw_path), 126);
    }
    if !can_exec_file(
        &session.user,
        stat.meta.mode,
        stat.meta.uid,
        stat.meta.gid,
        &stat.meta.group,
    ) {
        return CommandOutput::err(format!("bash: {}: Permission denied\n", raw_path), 126);
    }
    let content = match session.vfs.read_to_string("/", &path, &session.user) {
        Ok(c) => c,
        Err(e) => return CommandOutput::err(format!("bash: {}\n", e), 126),
    };
    let (out, err, code) = session.execute_script(&content, args.to_vec(), depth);
    CommandOutput::mixed(out, err, code)
}
