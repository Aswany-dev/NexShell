use chrono::Utc;

use crate::commands::{resolve_arg_path, CommandOutput};
use crate::ShellSession;

const KNOWN_COMMANDS: &[&str] = &[
    "pwd",
    "cd",
    "ls",
    "tree",
    "realpath",
    "basename",
    "dirname",
    "mkdir",
    "touch",
    "cp",
    "mv",
    "rm",
    "rmdir",
    "ln",
    "stat",
    "file",
    "readlink",
    "find",
    "echo",
    "printf",
    "cat",
    "head",
    "tail",
    "wc",
    "grep",
    "sort",
    "uniq",
    "cut",
    "tr",
    "diff",
    "tee",
    "xargs",
    "sed",
    "awk",
    "chmod",
    "chown",
    "chgrp",
    "umask",
    "id",
    "groups",
    "whoami",
    "sudo",
    "su",
    "hostname",
    "uname",
    "date",
    "uptime",
    "cal",
    "env",
    "export",
    "unset",
    "alias",
    "unalias",
    "history",
    "clear",
    "which",
    "type",
    "help",
    "man",
    "neofetch",
    "true",
    "false",
    "exit",
    "test",
    "[",
    "seq",
    "expr",
    "bash",
    "sh",
    "source",
    "ps",
    "kill",
    "pkill",
    "top",
    "htop",
    "free",
    "df",
    "du",
    "lsblk",
    "tar",
    "gzip",
    "gunzip",
    "systemctl",
    "journalctl",
    "curl",
    "wget",
    "ssh",
    "ping",
    "ip",
    "ifconfig",
    "ss",
    "netstat",
    "dig",
    "nslookup",
    "nmap",
    "apt",
    "apt-get",
    "dpkg",
    "pacman",
    "yay",
    "dnf",
];

pub fn cmd_hostname(session: &ShellSession, args: &[String]) -> CommandOutput {
    if args.first().map(String::as_str) == Some("-I") {
        CommandOutput::ok("10.10.0.2 \n")
    } else {
        CommandOutput::ok(format!("{}\n", session.profile.hostname))
    }
}

pub fn cmd_uname(session: &ShellSession, args: &[String]) -> CommandOutput {
    let flag = args.first().map(String::as_str).unwrap_or("-s");
    match flag {
        "-a" => CommandOutput::ok(format!(
            "Linux {} {} #1 SMP PREEMPT_DYNAMIC (NexShell Simulated) x86_64 GNU/Linux\n",
            session.profile.hostname, session.profile.kernel_release
        )),
        "-r" => CommandOutput::ok(format!("{}\n", session.profile.kernel_release)),
        "-m" => CommandOutput::ok("x86_64\n"),
        "-n" => CommandOutput::ok(format!("{}\n", session.profile.hostname)),
        _ => CommandOutput::ok("Linux\n"),
    }
}

pub fn cmd_date(args: &[String]) -> CommandOutput {
    let now = Utc::now();
    if let Some(fmt_arg) = args.iter().find(|a| a.starts_with('+')) {
        let fmt = fmt_arg.trim_start_matches('+');
        CommandOutput::ok(format!("{}\n", now.format(fmt)))
    } else {
        CommandOutput::ok(format!("{}\n", now.format("%a %b %e %H:%M:%S UTC %Y")))
    }
}

pub fn cmd_uptime(session: &ShellSession) -> CommandOutput {
    let now = Utc::now();
    let elapsed_secs = (now.timestamp() - session.vfs.created_at).max(60) + 5220;
    let hrs = elapsed_secs / 3600;
    let mins = (elapsed_secs % 3600) / 60;
    CommandOutput::ok(format!(
        " {} up {}:{:02},  1 user,  load average: 0.18, 0.24, 0.19\n",
        now.format("%H:%M:%S"),
        hrs,
        mins
    ))
}

pub fn cmd_cal() -> CommandOutput {
    let now = Utc::now();
    let header = now.format("   %B %Y").to_string();
    CommandOutput::ok(format!(
        "{}\nSu Mo Tu We Th Fr Sa\n       1  2  3  4  5\n 6  7  8  9 10 11 12\n13 14 15 16 17 18 19\n20 21 22 23 24 25 26\n27 28 29 30 31\n",
        header
    ))
}

pub fn cmd_env(session: &ShellSession, args: &[String]) -> CommandOutput {
    if let Some(var) = args.first() {
        return match session.env.get(var) {
            Some(v) => CommandOutput::ok(format!("{}\n", v)),
            None => CommandOutput::err("", 1),
        };
    }
    let mut lines: Vec<String> = session
        .env
        .iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect();
    lines.push(format!("PWD={}", session.cwd));
    lines.sort();
    CommandOutput::ok(format!("{}\n", lines.join("\n")))
}

pub fn cmd_export(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    if args.is_empty() {
        return cmd_env(session, &[]);
    }
    for a in args {
        if let Some((k, v)) = a.split_once('=') {
            session.env.insert(k.to_string(), v.to_string());
        }
    }
    CommandOutput::ok_empty()
}

pub fn cmd_unset(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    for k in args {
        session.env.remove(k);
    }
    CommandOutput::ok_empty()
}

pub fn cmd_alias(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    if args.is_empty() {
        let mut out = String::new();
        for (k, v) in &session.aliases {
            out.push_str(&format!("alias {}='{}'\n", k, v));
        }
        return CommandOutput::ok(out);
    }
    for a in args {
        if let Some((k, v)) = a.split_once('=') {
            session.aliases.insert(
                k.to_string(),
                v.trim_matches('\'').trim_matches('"').to_string(),
            );
        } else if let Some(v) = session.aliases.get(a) {
            return CommandOutput::ok(format!("alias {}='{}'\n", a, v));
        }
    }
    CommandOutput::ok_empty()
}

pub fn cmd_unalias(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    for a in args {
        session.aliases.remove(a);
    }
    CommandOutput::ok_empty()
}

pub fn cmd_history(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    if args.first().map(String::as_str) == Some("-c") {
        session.history.clear();
        return CommandOutput::ok_empty();
    }
    let mut out = String::new();
    for (idx, line) in session.history.iter().enumerate() {
        out.push_str(&format!("{:>5}  {}\n", idx + 1, line));
    }
    CommandOutput::ok(out)
}

pub fn cmd_which(session: &ShellSession, args: &[String]) -> CommandOutput {
    if args.is_empty() {
        return CommandOutput::err("", 1);
    }
    let mut out = String::new();
    let mut code = 0;
    for a in args {
        if KNOWN_COMMANDS.contains(&a.as_str())
            || session.vfs.exists("/", &format!("/usr/bin/{}", a))
        {
            out.push_str(&format!("/usr/bin/{}\n", a));
        } else {
            code = 1;
        }
    }
    CommandOutput::mixed(out, "", code)
}

pub fn cmd_type(session: &ShellSession, args: &[String]) -> CommandOutput {
    let mut out = String::new();
    for a in args {
        if let Some(val) = session.aliases.get(a) {
            out.push_str(&format!("{} is aliased to `{}'\n", a, val));
        } else if matches!(
            a.as_str(),
            "cd" | "pwd" | "echo" | "export" | "alias" | "history" | "test" | "exit"
        ) {
            out.push_str(&format!("{} is a shell builtin\n", a));
        } else if KNOWN_COMMANDS.contains(&a.as_str()) {
            out.push_str(&format!("{} is /usr/bin/{}\n", a, a));
        } else {
            out.push_str(&format!("bash: type: {}: not found\n", a));
        }
    }
    CommandOutput::ok(out)
}

pub fn cmd_help(session: &ShellSession) -> CommandOutput {
    CommandOutput::ok(format!(
        "\x1b[1;36mNexShell Simulated Linux Terminal\x1b[0m — {} {}\n\
         Notice: All commands run strictly inside an isolated virtual filesystem.\n\n\
         \x1b[1mNavigation:\x1b[0m    pwd, cd, ls, tree, realpath, basename, dirname\n\
         \x1b[1mFiles:\x1b[0m         mkdir, touch, cp, mv, rm, rmdir, ln, stat, file, readlink, find\n\
         \x1b[1mText:\x1b[0m          echo, printf, cat, head, tail, wc, grep, sort, uniq, cut, tr, diff, tee, xargs, sed, awk\n\
         \x1b[1mPermissions:\x1b[0m   chmod, chown, chgrp, umask, id, groups, whoami, sudo, su\n\
         \x1b[1mSystem:\x1b[0m        hostname, uname, date, uptime, cal, env, export, alias, history, clear, which, man, neofetch\n\
         \x1b[1mProcesses:\x1b[0m     ps, kill, pkill, top, htop, free, df, du, lsblk\n\
         \x1b[1mArchives:\x1b[0m      tar, gzip, gunzip\n\
         \x1b[1mServices:\x1b[0m      systemctl, journalctl\n\
         \x1b[1mNetworking:\x1b[0m    curl, wget, ssh, ping, ip, ifconfig, ss, netstat, dig, nslookup, nmap (lab sim)\n\
         \x1b[1mPackages ({}):\x1b[0m {}\n\n\
         Tip: Run \x1b[32mman <command>\x1b[0m for concise manual pages or open the \x1b[32mAcademy\x1b[0m sidebar.\n",
        session.profile.name,
        session.profile.version,
        session.profile.name,
        session.profile.supported_pkg_tools.join(", ")
    ))
}

pub fn cmd_man(session: &ShellSession, args: &[String]) -> CommandOutput {
    let Some(topic) = args.first() else {
        return CommandOutput::err(
            "What manual page do you want?\nFor example, try 'man ls'.\n",
            1,
        );
    };
    let page = match topic.as_str() {
        "ls" => "NAME\n    ls - list directory contents\nSYNOPSIS\n    ls [-l] [-a] [-A] [-h] [-R] [-t] [-S] [-r] [FILE]...\nEXAMPLES\n    ls -la       List all files including hidden dotfiles\n    ls -lh       Human-readable file sizes",
        "cd" => "NAME\n    cd - change the working directory\nSYNOPSIS\n    cd [DIR | - | ~]",
        "chmod" => "NAME\n    chmod - change file mode bits\nSYNOPSIS\n    chmod [-R] MODE FILE...\nEXAMPLES\n    chmod +x script.sh     Make script executable\n    chmod 600 secret.key   Owner read/write only",
        "grep" => "NAME\n    grep - print lines matching a pattern\nSYNOPSIS\n    grep [-i] [-n] [-v] [-r] [-c] [-l] [-o] [-w] PATTERN [FILE]...",
        "find" => "NAME\n    find - search for files in a directory hierarchy\nSYNOPSIS\n    find [PATH] [-name GLOB] [-iname GLOB] [-type f|d|l] [-maxdepth N] [-perm OCTAL] [-empty]",
        "tar" => "NAME\n    tar - archiving utility (real in-memory VFS tar/gzip)\nSYNOPSIS\n    tar -czf archive.tar.gz dir/   Create compressed archive\n    tar -xzf archive.tar.gz        Extract archive\n    tar -tzf archive.tar.gz        List archive contents",
        "systemctl" => "NAME\n    systemctl - control the simulated systemd service manager\nSYNOPSIS\n    systemctl status|start|stop|restart|enable|disable|is-active|list-units [UNIT]",
        "awk" => "NAME\n    awk - pattern scanning and processing language\nSYNOPSIS\n    awk [-F sep] 'BEGIN{...} /pat/{...} END{...}' [FILE]",
        "sed" => "NAME\n    sed - stream editor for filtering and transforming text\nSYNOPSIS\n    sed [-n] [-i] 's/old/new/g' [FILE]",
        other if KNOWN_COMMANDS.contains(&other) => {
            return CommandOutput::ok(format!(
                "NAME\n    {} — simulated Linux utility inside NexShell ({})\nNOTE\n    Open the Command Library panel for full syntax, flags, and interactive examples.\n",
                other, session.profile.name
            ));
        }
        other => return CommandOutput::err(format!("No manual entry for {}\n", other), 16),
    };
    CommandOutput::ok(format!("{}\n", page))
}

pub fn cmd_neofetch(session: &ShellSession) -> CommandOutput {
    let art_lines: Vec<&str> = session.profile.ascii_art.lines().collect();
    let info = [
        format!(
            "\x1b[1;36m{}\x1b[0m@\x1b[1;36m{}\x1b[0m",
            session.user.username, session.profile.hostname
        ),
        "──────────────────────────".to_string(),
        format!(
            "\x1b[1mOS\x1b[0m: {} {} (Simulated)",
            session.profile.name, session.profile.version
        ),
        format!(
            "\x1b[1mKernel\x1b[0m: {} (NexShell Sim)",
            session.profile.kernel_release
        ),
        format!(
            "\x1b[1mShell\x1b[0m: {} (simulated)",
            session.profile.shell_name
        ),
        format!(
            "\x1b[1mPackages\x1b[0m: {} ({})",
            session.packages.installed.len(),
            session.profile.package_manager
        ),
        format!("\x1b[1mVFS Nodes\x1b[0m: {}", session.vfs.node_count()),
        "\x1b[1mCPU\x1b[0m: NexShell Virtual vCPU (4 cores)".to_string(),
        "\x1b[1mMemory\x1b[0m: 1480MiB / 8000MiB (simulated)".to_string(),
        "\x1b[30m██\x1b[31m██\x1b[32m██\x1b[33m██\x1b[34m██\x1b[35m██\x1b[36m██\x1b[37m██\x1b[0m"
            .to_string(),
    ];
    let max_art = art_lines.iter().map(|l| l.len()).max().unwrap_or(10);
    let rows = art_lines.len().max(info.len());
    let mut out = String::new();
    for i in 0..rows {
        let a = art_lines.get(i).copied().unwrap_or("");
        let b = info.get(i).map(String::as_str).unwrap_or("");
        out.push_str(&format!(
            "\x1b[1;36m{:<width$}\x1b[0m   {}\n",
            a,
            b,
            width = max_art
        ));
    }
    CommandOutput::ok(out)
}

pub fn cmd_exit(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    if session.user.is_root() {
        let u = session.profile.default_user.clone();
        let home = session.profile.home_dir(&u);
        session.user =
            nexshell_vfs::UserContext::regular(&u, 1000, 1000, &["sudo", "dev", "www-data"]);
        session.env.insert("USER".into(), u);
        session.env.insert("HOME".into(), home.clone());
        session.cwd = home;
        return CommandOutput::ok("logout\n");
    }
    let code = args.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    CommandOutput::mixed(
        "Session stays active inside NexShell — close the terminal tab to end it.\n",
        "",
        code,
    )
}

pub fn cmd_test(session: &ShellSession, name: &str, args: &[String]) -> CommandOutput {
    let slice = if name == "[" {
        if args.last().map(String::as_str) != Some("]") {
            return CommandOutput::err("[: missing ']'\n", 2);
        }
        &args[..args.len() - 1]
    } else {
        args
    };

    let ok = match slice {
        [] => false,
        [s] => !s.is_empty(),
        [op, arg] if op == "!" => arg.is_empty(),
        [op, arg] if op == "-z" => arg.is_empty(),
        [op, arg] if op == "-n" => !arg.is_empty(),
        [op, p] if op == "-e" => session.vfs.exists("/", &resolve_arg_path(session, p)),
        [op, p] if op == "-f" => {
            let abs = resolve_arg_path(session, p);
            session.vfs.stat("/", &abs).is_ok_and(|s| s.kind.is_file())
        }
        [op, p] if op == "-d" => session.vfs.is_dir("/", &resolve_arg_path(session, p)),
        [op, p] if op == "-x" => {
            let abs = resolve_arg_path(session, p);
            session.vfs.stat("/", &abs).is_ok_and(|s| {
                nexshell_vfs::can_exec_file(
                    &session.user,
                    s.meta.mode,
                    s.meta.uid,
                    s.meta.gid,
                    &s.meta.group,
                )
            })
        }
        [a, op, b] => match op.as_str() {
            "=" | "==" => a == b,
            "!=" => a != b,
            "-eq" => a.parse::<i64>().unwrap_or(0) == b.parse::<i64>().unwrap_or(1),
            "-ne" => a.parse::<i64>().unwrap_or(0) != b.parse::<i64>().unwrap_or(0),
            "-lt" => a.parse::<i64>().unwrap_or(0) < b.parse::<i64>().unwrap_or(0),
            "-le" => a.parse::<i64>().unwrap_or(0) <= b.parse::<i64>().unwrap_or(0),
            "-gt" => a.parse::<i64>().unwrap_or(0) > b.parse::<i64>().unwrap_or(0),
            "-ge" => a.parse::<i64>().unwrap_or(0) >= b.parse::<i64>().unwrap_or(0),
            _ => false,
        },
        _ => false,
    };
    CommandOutput {
        exit_code: if ok { 0 } else { 1 },
        ..Default::default()
    }
}

pub fn cmd_seq(args: &[String]) -> CommandOutput {
    let nums: Vec<i64> = args.iter().filter_map(|a| a.parse().ok()).collect();
    let (start, step, end) = match nums.as_slice() {
        [e] => (1, 1, *e),
        [s, e] => (*s, 1, *e),
        [s, st, e] => (*s, *st, *e),
        _ => return CommandOutput::err("seq: missing operand\n", 1),
    };
    if step == 0 {
        return CommandOutput::err("seq: zero increment\n", 1);
    }
    let mut out = String::new();
    let mut v = start;
    let mut count = 0;
    while (step > 0 && v <= end) || (step < 0 && v >= end) {
        out.push_str(&format!("{}\n", v));
        v += step;
        count += 1;
        if count > 5000 {
            break;
        }
    }
    CommandOutput::ok(out)
}

pub fn cmd_expr(args: &[String]) -> CommandOutput {
    if args.len() != 3 {
        return CommandOutput::err("expr: syntax error\n", 2);
    }
    let (Ok(a), Ok(b)) = (args[0].parse::<i64>(), args[2].parse::<i64>()) else {
        return CommandOutput::err("expr: non-integer argument\n", 2);
    };
    let res = match args[1].as_str() {
        "+" => a + b,
        "-" => a - b,
        "*" => a * b,
        "/" if b != 0 => a / b,
        "%" if b != 0 => a % b,
        _ => return CommandOutput::err("expr: invalid operator\n", 2),
    };
    CommandOutput::ok(format!("{}\n", res))
}

pub fn cmd_shell_run(session: &mut ShellSession, args: &[String], depth: usize) -> CommandOutput {
    if args.len() >= 2 && args[0] == "-c" {
        let (o, e, c) = session.execute_script(&args[1], args[2..].to_vec(), depth);
        return CommandOutput::mixed(o, e, c);
    }
    let Some(script_path) = args.first() else {
        return CommandOutput::ok(
            "Interactive subshell not required; you are already inside NexShell.\n",
        );
    };
    let abs = resolve_arg_path(session, script_path);
    match session.vfs.read_to_string("/", &abs, &session.user) {
        Ok(content) => {
            let (o, e, c) = session.execute_script(&content, args[1..].to_vec(), depth);
            CommandOutput::mixed(o, e, c)
        }
        Err(e) => CommandOutput::err(format!("bash: {}\n", e), 127),
    }
}

pub fn cmd_source(session: &mut ShellSession, args: &[String], depth: usize) -> CommandOutput {
    cmd_shell_run(session, args, depth)
}
