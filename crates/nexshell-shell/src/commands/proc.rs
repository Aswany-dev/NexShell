use crate::commands::{human_size, resolve_arg_path, CommandOutput};
use crate::ShellSession;

pub fn cmd_ps(session: &ShellSession, args: &[String]) -> CommandOutput {
    let aux = args
        .iter()
        .any(|a| a.contains("aux") || a == "-e" || a == "-ef" || a == "-A");
    let full = args.iter().any(|a| a == "-ef" || a == "-f");
    let mut out = String::new();

    if args.iter().any(|a| a.contains("aux")) {
        out.push_str("USER       PID %CPU %MEM    VSZ   RSS TTY      STAT START   TIME COMMAND\n");
        for p in &session.processes.processes {
            out.push_str(&format!(
                "{:<8} {:>5} {:>4.1} {:>4.1} {:>6} {:>5} {:<8} {:<4} {:>5} {:>6} {}\n",
                p.user,
                p.pid,
                p.cpu,
                p.mem,
                p.vsz_kb,
                p.rss_kb,
                p.tty,
                p.stat,
                p.start,
                p.time,
                p.command
            ));
        }
    } else if full {
        out.push_str("UID        PID  PPID  C STIME TTY          TIME CMD\n");
        for p in &session.processes.processes {
            out.push_str(&format!(
                "{:<8} {:>5} {:>5}  0 {:<5} {:<8} {:>8} {}\n",
                p.user, p.pid, p.ppid, p.start, p.tty, p.time, p.command
            ));
        }
    } else {
        out.push_str("  PID TTY          TIME CMD\n");
        for p in &session.processes.processes {
            if aux || p.tty.starts_with("pts") {
                out.push_str(&format!(
                    "{:>5} {:<8} {:>8} {}\n",
                    p.pid, p.tty, p.time, p.command
                ));
            }
        }
    }
    CommandOutput::ok(out)
}

pub fn cmd_kill(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    if args.is_empty() {
        return CommandOutput::err(
            "kill: usage: kill [-s sigspec | -n signum | -sigspec] pid ...\n",
            2,
        );
    }
    if args[0] == "-l" {
        return CommandOutput::ok(
            " 1) SIGHUP\t 2) SIGINT\t 9) SIGKILL\t15) SIGTERM\t18) SIGCONT\t19) SIGSTOP\n",
        );
    }
    let mut signal = "SIGTERM";
    let mut pids = Vec::new();
    for a in args {
        if let Some(sig) = a.strip_prefix('-') {
            signal = match sig {
                "9" | "KILL" | "SIGKILL" => "SIGKILL",
                "15" | "TERM" | "SIGTERM" => "SIGTERM",
                "1" | "HUP" | "SIGHUP" => "SIGHUP",
                _ => sig,
            };
        } else {
            pids.push(a.clone());
        }
    }
    let mut err = String::new();
    let mut code = 0;
    for ps in pids {
        match ps.parse::<u32>() {
            Ok(pid) => match session.processes.kill_pid(pid) {
                Ok(proc_info) => {
                    let msg = format!("Sent {} to PID {} ({})", signal, pid, proc_info.command);
                    session.services.log(
                        &session.profile.hostname,
                        "systemd-journald.service",
                        "info",
                        &msg,
                    );
                }
                Err(e) => {
                    err.push_str(&format!("{}\n", e));
                    code = 1;
                }
            },
            Err(_) => {
                err.push_str(&format!(
                    "kill: {}: arguments must be process or job IDs\n",
                    ps
                ));
                code = 1;
            }
        }
    }
    CommandOutput::mixed("", err, code)
}

pub fn cmd_pkill(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(pattern) = args.iter().find(|a| !a.starts_with('-')) else {
        return CommandOutput::err("pkill: no matching criteria specified\n", 2);
    };
    let pat = pattern.to_lowercase();
    let before = session.processes.processes.len();
    session
        .processes
        .processes
        .retain(|p| p.pid == 1 || !p.command.to_lowercase().contains(&pat));
    if session.processes.processes.len() < before {
        CommandOutput::ok_empty()
    } else {
        CommandOutput::err("", 1)
    }
}

pub fn cmd_top(session: &ShellSession) -> CommandOutput {
    let mut out = format!(
        "top - NexShell Simulated System Monitor ({})\nTasks: {} total,   1 running, {} sleeping\n%Cpu(s):  2.4 us,  0.8 sy, 96.8 id\nMiB Mem :   8000.0 total,   5188.0 free,   1480.0 used,   1332.0 buff/cache\n\n  PID USER      %CPU %MEM     TIME+ COMMAND\n",
        session.profile.hostname,
        session.processes.processes.len(),
        session.processes.processes.len().saturating_sub(1)
    );
    for p in &session.processes.processes {
        out.push_str(&format!(
            "{:>5} {:<8} {:>5.1} {:>4.1} {:>9} {}\n",
            p.pid, p.user, p.cpu, p.mem, p.time, p.command
        ));
    }
    CommandOutput::ok(out)
}

pub fn cmd_free(args: &[String]) -> CommandOutput {
    let human = args.iter().any(|a| a.contains('h'));
    let mb = args.iter().any(|a| a.contains('m'));
    if human {
        CommandOutput::ok(
            "               total        used        free      shared  buff/cache   available\n\
             Mem:           7.8Gi       1.4Gi       5.1Gi       128Mi       1.3Gi       6.2Gi\n\
             Swap:          2.0Gi          0B       2.0Gi\n",
        )
    } else if mb {
        CommandOutput::ok(
            "               total        used        free      shared  buff/cache   available\n\
             Mem:            8000        1480        5188         128        1332        6337\n\
             Swap:           2048           0        2048\n",
        )
    } else {
        CommandOutput::ok(
            "               total        used        free      shared  buff/cache   available\n\
             Mem:         8192000     1515520     5312512      131072     1363968     6489088\n\
             Swap:        2097152           0     2097152\n",
        )
    }
}

pub fn cmd_df(session: &ShellSession, args: &[String]) -> CommandOutput {
    let human = args.iter().any(|a| a.contains('h'));
    let show_type = args.iter().any(|a| a.contains('T'));
    let (size_bytes, used_bytes, avail_bytes, pct, total_kb, vfs_used_kb, avail_kb) =
        if let Some(cap_bytes) = session.vfs.max_bytes() {
            let used = session.vfs.disk_usage("/", "/").unwrap_or(0);
            let avail = cap_bytes.saturating_sub(used);
            let p = if cap_bytes == 0 {
                100
            } else {
                ((used as f64 / cap_bytes as f64) * 100.0).ceil().min(100.0) as u32
            };
            (
                cap_bytes,
                used,
                avail,
                p,
                cap_bytes.div_ceil(1024),
                used.div_ceil(1024),
                avail / 1024,
            )
        } else {
            let vfs_used = session.vfs.disk_usage("/", "/").unwrap_or(2_400_000) / 1024 + 4_200_000;
            let total = 50_331_648u64;
            let avail = total.saturating_sub(vfs_used);
            let p = ((vfs_used as f64 / total as f64) * 100.0).round() as u32;
            (
                48 * 1024 * 1024 * 1024,
                vfs_used * 1024,
                avail * 1024,
                p,
                total,
                vfs_used,
                avail,
            )
        };

    if human {
        let size_lbl = if session.vfs.max_bytes().is_some() {
            human_size(size_bytes)
        } else {
            "48G".to_string()
        };
        if show_type {
            CommandOutput::ok(format!(
                "Filesystem     Type      Size  Used Avail Use% Mounted on\n\
                 /dev/sda1      ext4      {:>4}   {:>3}   {:>3}  {:>2}% /\n\
                 tmpfs          tmpfs     3.9G  1.2M  3.9G   1% /tmp\n\
                 devtmpfs       devtmpfs  3.9G     0  3.9G   0% /dev\n",
                size_lbl,
                human_size(used_bytes),
                human_size(avail_bytes),
                pct
            ))
        } else {
            CommandOutput::ok(format!(
                "Filesystem      Size  Used Avail Use% Mounted on\n\
                 /dev/sda1       {:>4}   {:>3}   {:>3}  {:>2}% /\n\
                 tmpfs           3.9G  1.2M  3.9G   1% /tmp\n\
                 devtmpfs        3.9G     0  3.9G   0% /dev\n",
                size_lbl,
                human_size(used_bytes),
                human_size(avail_bytes),
                pct
            ))
        }
    } else {
        CommandOutput::ok(format!(
            "Filesystem     1K-blocks    Used Available Use% Mounted on\n\
             /dev/sda1       {} {}  {}  {:>2}% /\n\
             tmpfs            4096000    1228   4094772   1% /tmp\n",
            total_kb, vfs_used_kb, avail_kb, pct
        ))
    }
}

pub fn cmd_du(session: &ShellSession, args: &[String]) -> CommandOutput {
    let mut human = false;
    let mut summarize = false;
    let mut max_depth: Option<usize> = None;
    let mut targets = Vec::new();
    for a in args {
        if let Some(d) = a.strip_prefix("--max-depth=") {
            max_depth = d.parse().ok();
        } else if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'h' => human = true,
                    's' => summarize = true,
                    'a' => {}
                    _ => {}
                }
            }
        } else {
            targets.push(a.clone());
        }
    }
    if targets.is_empty() {
        targets.push(".".to_string());
    }
    let mut out = String::new();
    let mut err = String::new();
    let mut code = 0;

    for t in targets {
        let abs = resolve_arg_path(session, &t);
        if summarize || max_depth == Some(0) {
            match session.vfs.disk_usage("/", &abs) {
                Ok(bytes) => {
                    let s = if human {
                        human_size(bytes)
                    } else {
                        format!("{}", bytes.div_ceil(1024))
                    };
                    out.push_str(&format!("{}\t{}\n", s, t));
                }
                Err(e) => {
                    err.push_str(&format!("du: {}\n", e));
                    code = 1;
                }
            }
        } else {
            du_walk(
                session,
                &abs,
                &t,
                0,
                max_depth.unwrap_or(16),
                human,
                &mut out,
            );
        }
    }
    CommandOutput::mixed(out, err, code)
}

fn du_walk(
    session: &ShellSession,
    abs: &str,
    disp: &str,
    depth: usize,
    max_depth: usize,
    human: bool,
    out: &mut String,
) {
    if depth < max_depth {
        if let Ok(entries) = session.vfs.list_dir("/", abs, &session.user) {
            for e in entries {
                if e.kind.is_dir() {
                    let ca = format!("{}/{}", abs.trim_end_matches('/'), e.name);
                    let cd = format!("{}/{}", disp.trim_end_matches('/'), e.name);
                    du_walk(session, &ca, &cd, depth + 1, max_depth, human, out);
                }
            }
        }
    }
    if let Ok(bytes) = session.vfs.disk_usage("/", abs) {
        let s = if human {
            human_size(bytes)
        } else {
            format!("{}", bytes.div_ceil(1024))
        };
        out.push_str(&format!("{}\t{}\n", s, disp));
    }
}

pub fn cmd_lsblk() -> CommandOutput {
    CommandOutput::ok(
        "NAME   MAJ:MIN RM  SIZE RO TYPE MOUNTPOINTS\n\
         sda      8:0    0   50G  0 disk\n\
         ├─sda1   8:1    0   48G  0 part /\n\
         └─sda2   8:2    0    2G  0 part [SWAP]\n",
    )
}
