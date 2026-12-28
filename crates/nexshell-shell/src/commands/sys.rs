use chrono::{Datelike, NaiveDate, Utc};

use crate::commands::{resolve_arg_path, CommandOutput};
use crate::registry::{
    all_command_specs, command_counts, find_command_spec, is_known_command, CommandCategory,
};
use crate::ShellSession;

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
    let now = Utc::now().date_naive();
    let year = now.year();
    let month = now.month();
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(now);
    let next_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    let days_in_month = next_month
        .map(|n| (n - first).num_days() as u32)
        .unwrap_or(30);
    let start_col = first.weekday().num_days_from_sunday();

    let title = first.format("%B %Y").to_string();
    let pad = 20usize.saturating_sub(title.len()) / 2;
    let mut out = format!("{}{}\nSu Mo Tu We Th Fr Sa\n", " ".repeat(pad), title);

    let mut col = start_col;
    for _ in 0..start_col {
        out.push_str("   ");
    }
    for day in 1..=days_in_month {
        out.push_str(&format!("{:>2}", day));
        col += 1;
        if col == 7 || day == days_in_month {
            out.push('\n');
            col = 0;
        } else {
            out.push(' ');
        }
    }
    CommandOutput::ok(out)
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
    let path_val = session.env.get("PATH").map(String::as_str).unwrap_or("");
    let path_dirs: Vec<&str> = path_val
        .split(':')
        .map(|d| d.trim().trim_end_matches('/'))
        .filter(|d| !d.is_empty())
        .collect();
    let mut out = String::new();
    let mut code = 0;
    for a in args {
        let mut found: Option<String> = None;
        for dir in &path_dirs {
            let candidate = format!("{}/{}", dir, a);
            if session.vfs.exists("/", &candidate) || (*dir == "/usr/bin" && is_known_command(a)) {
                found = Some(candidate);
                break;
            }
        }
        if let Some(p) = found {
            out.push_str(&format!("{}\n", p));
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
        } else if let Some(spec) = find_command_spec(a) {
            if spec.is_builtin {
                out.push_str(&format!("{} is a shell builtin\n", a));
            } else {
                out.push_str(&format!("{} is /usr/bin/{}\n", a, a));
            }
        } else if let Some(pcmd) = session.plugin_commands.get(a) {
            out.push_str(&format!(
                "{} is a NexShell plugin command ({})\n",
                a, pcmd.plugin_id
            ));
        } else {
            out.push_str(&format!("bash: type: {}: not found\n", a));
        }
    }
    CommandOutput::ok(out)
}

pub fn cmd_help(session: &ShellSession) -> CommandOutput {
    let counts = command_counts();
    let specs = all_command_specs();
    let mut out = format!(
        "\x1b[1;36mNexShell Simulated Linux Terminal\x1b[0m — {} {}\n\
         Registry: {} canonical commands ({} aliases, {} total invocable) — {} implemented, {} partial, {} simulated\n\
         Notice: All commands run strictly inside an isolated virtual filesystem.\n\n",
        session.profile.name,
        session.profile.version,
        counts.canonical,
        counts.aliases,
        counts.total_invocable,
        counts.implemented,
        counts.partial,
        counts.simulated
    );

    let distro_id = session.profile.id.as_str();
    for category in CommandCategory::ALL {
        let names: Vec<&str> = specs
            .iter()
            .filter(|s| s.category == category && s.supports_distro(distro_id))
            .map(|s| s.name)
            .collect();
        if !names.is_empty() {
            let label = if category == CommandCategory::Packages {
                format!("Packages ({}):", session.profile.name)
            } else {
                format!("{}:", category.display_name())
            };
            out.push_str(&format!(
                "\x1b[1m{:<18}\x1b[0m {}\n",
                label,
                names.join(", ")
            ));
        }
    }
    if !session.plugin_commands.is_empty() {
        out.push_str("\n\x1b[1mPlugin Commands:\x1b[0m\n");
        for pcmd in session.plugin_commands.values() {
            out.push_str(&format!(
                "  {:<16} {} [{}]\n",
                pcmd.spec.name, pcmd.spec.summary, pcmd.plugin_id
            ));
        }
    }
    out.push_str(
        "\nTip: Run \x1b[32mman <command>\x1b[0m for full registry documentation or open the \x1b[32mCommand Library\x1b[0m.\n",
    );
    CommandOutput::ok(out)
}

pub fn cmd_man(session: &ShellSession, args: &[String]) -> CommandOutput {
    let Some(topic) = args.first() else {
        return CommandOutput::err(
            "What manual page do you want?\nFor example, try 'man ls'.\n",
            1,
        );
    };
    let Some(spec) = find_command_spec(topic) else {
        if let Some(pcmd) = session.plugin_commands.get(topic) {
            let mut page = format!(
                "NAME\n    {} - {}\n\nPLUGIN\n    {} v{} ({})\n\nSYNOPSIS\n    {}\n",
                pcmd.spec.name,
                pcmd.spec.summary,
                pcmd.plugin_name,
                pcmd.plugin_version,
                pcmd.plugin_id,
                pcmd.spec.syntax
            );
            if !pcmd.spec.args.is_empty() {
                page.push_str("\nARGUMENTS\n");
                for a in &pcmd.spec.args {
                    page.push_str(&format!("    {:<16} {}\n", a.name, a.description));
                }
            }
            if !pcmd.spec.flags.is_empty() {
                page.push_str("\nOPTIONS\n");
                for f in &pcmd.spec.flags {
                    page.push_str(&format!("    {:<20} {}\n", f.flag, f.description));
                }
            }
            if !pcmd.spec.examples.is_empty() {
                page.push_str("\nEXAMPLES\n");
                for ex in &pcmd.spec.examples {
                    page.push_str(&format!("    {}\n", ex));
                }
            }
            let perm_list: Vec<&str> = pcmd.permissions.iter().map(|p| p.as_str()).collect();
            page.push_str(&format!(
                "\nPERMISSIONS\n    {}\n",
                if perm_list.is_empty() {
                    "none (pure template output)".to_string()
                } else {
                    perm_list.join(", ")
                }
            ));
            return CommandOutput::ok(page);
        }
        return CommandOutput::err(format!("No manual entry for {}\n", topic), 16);
    };

    let mut page = format!(
        "NAME\n    {} - {}\n\nSTATUS\n    {} ({})\n",
        spec.name,
        spec.summary,
        spec.status.display_name(),
        spec.status_note
    );
    if !spec.aliases.is_empty() {
        page.push_str(&format!("\nALIASES\n    {}\n", spec.aliases.join(", ")));
    }
    page.push_str(&format!("\nSYNOPSIS\n    {}\n", spec.syntax));
    if !spec.args.is_empty() {
        page.push_str("\nARGUMENTS\n");
        for a in spec.args {
            page.push_str(&format!("    {:<16} {}\n", a.name, a.description));
        }
    }
    if !spec.flags.is_empty() {
        page.push_str("\nOPTIONS\n");
        for f in spec.flags {
            page.push_str(&format!("    {:<20} {}\n", f.flag, f.description));
        }
    }
    if !spec.examples.is_empty() {
        page.push_str("\nEXAMPLES\n");
        for ex in spec.examples {
            page.push_str(&format!("    {}\n", ex));
        }
    }
    if !spec.supports_distro(session.profile.id.as_str()) {
        page.push_str(&format!(
            "\nNOTE\n    Available on: {} (current distro: {} uses '{}').\n",
            spec.distros.join(", "),
            session.profile.name,
            session.profile.package_manager
        ));
    }
    if !spec.related.is_empty() {
        page.push_str(&format!("\nSEE ALSO\n    {}\n", spec.related.join(", ")));
    }
    CommandOutput::ok(page)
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
