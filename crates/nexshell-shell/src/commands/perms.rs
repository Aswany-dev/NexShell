use nexshell_vfs::UserContext;

use crate::commands::{dispatch_command, resolve_arg_path, CommandOutput};
use crate::ShellSession;

pub fn cmd_chmod(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut recursive = false;
    let mut pos = Vec::new();
    for a in args {
        if a == "-R" || a == "--recursive" {
            recursive = true;
        } else if a == "-v" {
            // accepted
        } else {
            pos.push(a.clone());
        }
    }
    if pos.len() < 2 {
        return CommandOutput::err(
            "chmod: missing operand\nUsage: chmod [-R] MODE FILE...\n",
            1,
        );
    }
    let spec = &pos[0];
    let mut err = String::new();
    let mut code = 0;
    for target in &pos[1..] {
        let abs = resolve_arg_path(session, target);
        if let Err(e) = session.vfs.chmod("/", &abs, spec, recursive, &session.user) {
            err.push_str(&format!("chmod: {}\n", e));
            code = 1;
        }
    }
    CommandOutput::mixed("", err, code)
}

pub fn cmd_chown(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut recursive = false;
    let mut pos = Vec::new();
    for a in args {
        if a == "-R" || a == "--recursive" {
            recursive = true;
        } else if !a.starts_with('-') {
            pos.push(a.clone());
        }
    }
    if pos.len() < 2 {
        return CommandOutput::err(
            "chown: missing operand\nUsage: chown [-R] OWNER[:GROUP] FILE...\n",
            1,
        );
    }
    let spec = &pos[0];
    let (owner, group) = match spec.split_once(':') {
        Some((o, g)) => (
            if o.is_empty() { None } else { Some(o) },
            if g.is_empty() { None } else { Some(g) },
        ),
        None => (Some(spec.as_str()), None),
    };
    let mut err = String::new();
    let mut code = 0;
    for target in &pos[1..] {
        let abs = resolve_arg_path(session, target);
        if let Err(e) = session
            .vfs
            .chown("/", &abs, owner, group, recursive, &session.user)
        {
            err.push_str(&format!("chown: {}\n", e));
            code = 1;
        }
    }
    CommandOutput::mixed("", err, code)
}

pub fn cmd_chgrp(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    if args.len() < 2 {
        return CommandOutput::err("chgrp: missing operand\n", 1);
    }
    let mut mapped = vec![format!(":{}", args[0])];
    mapped.extend(args[1..].iter().cloned());
    cmd_chown(session, &mapped)
}

pub fn cmd_umask(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(spec) = args.first() else {
        return CommandOutput::ok(format!("{:04o}\n", session.umask));
    };
    if let Ok(bits) = u16::from_str_radix(spec, 8) {
        session.umask = bits & 0o0777;
        CommandOutput::ok_empty()
    } else {
        CommandOutput::err(format!("umask: {}: octal number out of range\n", spec), 1)
    }
}

pub fn cmd_id(session: &ShellSession, args: &[String]) -> CommandOutput {
    let user = if args.first().map(String::as_str) == Some("root") {
        UserContext::root()
    } else {
        session.user.clone()
    };
    let groups_fmt: Vec<String> = user
        .groups
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let gid = if g == "root" {
                0
            } else if g == "sudo" {
                27
            } else if g == "www-data" {
                33
            } else if i == 0 {
                user.gid
            } else {
                1001
            };
            format!("{}({})", gid, g)
        })
        .collect();
    CommandOutput::ok(format!(
        "uid={}({}) gid={}({}) groups={}\n",
        user.uid,
        user.username,
        user.gid,
        user.groups
            .first()
            .map(String::as_str)
            .unwrap_or(&user.username),
        groups_fmt.join(",")
    ))
}

pub fn cmd_groups(session: &ShellSession) -> CommandOutput {
    CommandOutput::ok(format!("{}\n", session.user.groups.join(" ")))
}

pub fn cmd_sudo(
    session: &mut ShellSession,
    args: &[String],
    stdin: &str,
    depth: usize,
) -> CommandOutput {
    let filtered: Vec<String> = args
        .iter()
        .skip_while(|a| *a == "-u" || *a == "-E" || *a == "-S")
        .cloned()
        .collect();
    if filtered.is_empty() {
        return CommandOutput::err("usage: sudo command [args...]\n", 1);
    }
    let cmd_line = filtered.join(" ");
    let root = UserContext::root();
    let log_entry = format!(
        "{} {} sudo: {} : TTY=pts/0 ; PWD={} ; USER=root ; COMMAND={}\n",
        chrono::Utc::now().format("%b %d %H:%M:%S"),
        session.profile.hostname,
        session.user.username,
        session.cwd,
        cmd_line
    );
    let _ = session
        .vfs
        .append_file("/", "/var/log/auth.log", log_entry.as_bytes(), &root);

    let prev = std::mem::replace(&mut session.user, root);
    let out = dispatch_command(session, &filtered[0], &filtered[1..], stdin, depth + 1);
    session.user = prev;
    out
}

pub fn cmd_su(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let target = args
        .iter()
        .find(|a| *a != "-")
        .map(String::as_str)
        .unwrap_or("root");
    if target == "root" {
        session.user = UserContext::root();
        session.env.insert("USER".into(), "root".into());
        session.env.insert("HOME".into(), "/root".into());
        session.cwd = "/root".to_string();
        CommandOutput::ok("Switched to simulated user 'root' (NexShell sandbox).\n")
    } else if target == session.profile.default_user {
        let u = session.profile.default_user.clone();
        let home = session.profile.home_dir(&u);
        session.user = UserContext::regular(&u, 1000, 1000, &["sudo", "dev", "www-data"]);
        session.env.insert("USER".into(), u);
        session.env.insert("HOME".into(), home.clone());
        session.cwd = home;
        CommandOutput::ok_empty()
    } else {
        CommandOutput::err(
            format!(
                "su: user {} does not exist in simulated /etc/passwd\n",
                target
            ),
            1,
        )
    }
}
