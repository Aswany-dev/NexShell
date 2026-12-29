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

pub fn sync_killed_service(
    session: &mut ShellSession,
    proc_info: &crate::runtime::SimProcess,
    signal: &str,
) {
    let Some(unit_name) = proc_info.service_unit.clone() else {
        return;
    };
    let is_main = session
        .services
        .units
        .get(&unit_name)
        .is_some_and(|u| u.main_pid == Some(proc_info.pid));
    let any_remaining = session
        .processes
        .processes
        .iter()
        .any(|p| p.service_unit.as_deref() == Some(unit_name.as_str()));

    if is_main {
        session.processes.remove_service_processes(&unit_name);
    }
    if is_main || !any_remaining {
        if let Some(u) = session.services.units.get_mut(&unit_name) {
            u.active = false;
            u.failed = true;
            u.failed_reason = Some(format!("signal ({})", signal));
            u.main_pid = None;
            u.memory_mb = 0.0;
        }
        session.services.log(
            &session.profile.hostname,
            &unit_name,
            "warning",
            &format!(
                "systemd[1]: {}: Main process PID {} exited via {}.",
                unit_name, proc_info.pid, signal
            ),
        );
    }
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
                    sync_killed_service(session, &proc_info, signal);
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
    let mut signal = "SIGTERM";
    let mut pattern: Option<&str> = None;
    for a in args {
        if let Some(sig) = a.strip_prefix('-') {
            signal = match sig {
                "9" | "KILL" | "SIGKILL" => "SIGKILL",
                "15" | "TERM" | "SIGTERM" => "SIGTERM",
                "1" | "HUP" | "SIGHUP" => "SIGHUP",
                _ => signal,
            };
        } else {
            pattern = Some(a.as_str());
        }
    }
    let Some(pattern) = pattern else {
        return CommandOutput::err("pkill: no matching criteria specified\n", 2);
    };
    let pat = pattern.to_lowercase();
    let mut killed = Vec::new();
    let mut kept = Vec::with_capacity(session.processes.processes.len());
    for p in session.processes.processes.drain(..) {
        if p.pid != 1 && p.command.to_lowercase().contains(&pat) {
            killed.push(p);
        } else {
            kept.push(p);
        }
    }
    session.processes.processes = kept;
    if !killed.is_empty() {
        for p in &killed {
            sync_killed_service(session, p, signal);
        }
        CommandOutput::ok_empty()
    } else {
        CommandOutput::err("", 1)
    }
}

pub fn cmd_top(session: &ShellSession) -> CommandOutput {
    let total_cpu: f32 = session
        .processes
        .processes
        .iter()
        .map(|p| p.cpu)
        .sum::<f32>()
        .min(100.0);
    let user_cpu = (total_cpu * 0.78).min(100.0);
    let sys_cpu = (total_cpu - user_cpu).max(0.0);
    let idle_cpu = (100.0 - total_cpu).max(0.0);
    let total_rss_mb: f32 = session
        .processes
        .processes
        .iter()
        .map(|p| p.rss_kb as f32 / 1024.0)
        .sum();
    let mem_used_mb = (total_rss_mb + 1280.0).min(8000.0);
    let mem_cache_mb = 1332.0_f32;
    let mem_free_mb = (8000.0 - mem_used_mb - mem_cache_mb).max(0.0);
    let running = session
        .processes
        .processes
        .iter()
        .filter(|p| p.stat.starts_with('R'))
        .count()
        .max(1);
    let sleeping = session.processes.processes.len().saturating_sub(running);

    let mut out = format!(
        "top - NexShell Simulated System Monitor ({})\nTasks: {} total, {:>3} running, {} sleeping\n%Cpu(s): {:>4.1} us, {:>4.1} sy, {:>4.1} id\nMiB Mem :   8000.0 total, {:>8.1} free, {:>8.1} used, {:>8.1} buff/cache\n\n  PID USER      NI  %CPU %MEM     TIME+ COMMAND\n",
        session.profile.hostname,
        session.processes.processes.len(),
        running,
        sleeping,
        user_cpu,
        sys_cpu,
        idle_cpu,
        mem_free_mb,
        mem_used_mb,
        mem_cache_mb
    );
    for p in &session.processes.processes {
        out.push_str(&format!(
            "{:>5} {:<8} {:>3} {:>5.1} {:>4.1} {:>9} {}\n",
            p.pid, p.user, p.nice, p.cpu, p.mem, p.time, p.command
        ));
    }
    CommandOutput::ok(out)
}

pub fn cmd_nice(
    session: &mut ShellSession,
    args: &[String],
    stdin: &str,
    depth: usize,
) -> CommandOutput {
    if args.is_empty() {
        return CommandOutput::ok("0\n");
    }
    let mut adj: i8 = 10;
    let mut idx = 0;
    if args[0] == "-n" || args[0] == "--adjustment" {
        let Some(val) = args.get(1) else {
            return CommandOutput::err("nice: option requires an argument -- 'n'\n", 125);
        };
        adj = match val.parse::<i8>() {
            Ok(n) => n.clamp(-20, 19),
            Err(_) => {
                return CommandOutput::err(format!("nice: invalid adjustment '{}'\n", val), 125)
            }
        };
        idx = 2;
    } else if let Some(rest) = args[0].strip_prefix("--adjustment=") {
        adj = match rest.parse::<i8>() {
            Ok(n) => n.clamp(-20, 19),
            Err(_) => {
                return CommandOutput::err(format!("nice: invalid adjustment '{}'\n", rest), 125)
            }
        };
        idx = 1;
    } else if args[0].starts_with('-') && args[0].len() > 1 {
        if let Ok(n) = args[0][1..].parse::<i8>() {
            adj = n.clamp(-20, 19);
            idx = 1;
        }
    }
    if idx >= args.len() {
        return CommandOutput::ok(format!("{}\n", adj));
    }
    if adj < 0 && !session.user.is_root() {
        return CommandOutput::err(
            "nice: cannot set niceness: Permission denied (root required for negative nice)\n",
            125,
        );
    }
    let cmd_name = args[idx].clone();
    let cmd_args = args[idx + 1..].to_vec();
    let before_next = session.processes.next_pid;
    let out = crate::commands::dispatch_command(session, &cmd_name, &cmd_args, stdin, depth + 1);
    for p in &mut session.processes.processes {
        if p.pid >= before_next {
            p.nice = adj;
        }
    }
    out
}

pub fn cmd_renice(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    if args.is_empty() {
        return CommandOutput::err("renice: usage: renice [-n] priority [-p] pid ...\n", 1);
    }
    let mut i = 0;
    let mut priority: Option<i8> = None;
    let mut pids = Vec::new();
    while i < args.len() {
        match args[i].as_str() {
            "-n" => {
                let Some(v) = args.get(i + 1) else {
                    return CommandOutput::err("renice: option requires an argument -- 'n'\n", 1);
                };
                match v.parse::<i8>() {
                    Ok(n) => priority = Some(n),
                    Err(_) => {
                        return CommandOutput::err(
                            format!("renice: invalid integer argument: '{}'\n", v),
                            1,
                        );
                    }
                }
                i += 2;
            }
            "-p" => {
                i += 1;
            }
            other if priority.is_none() => {
                match other.parse::<i8>() {
                    Ok(n) => priority = Some(n),
                    Err(_) => {
                        return CommandOutput::err(
                            format!("renice: invalid integer argument: '{}'\n", other),
                            1,
                        );
                    }
                }
                i += 1;
            }
            other => {
                pids.push(other.to_string());
                i += 1;
            }
        }
    }
    let Some(prio) = priority else {
        return CommandOutput::err("renice: missing priority\n", 1);
    };
    if pids.is_empty() {
        return CommandOutput::err("renice: not enough arguments\n", 1);
    }
    let mut out = String::new();
    let mut err = String::new();
    let mut code = 0;
    let caller = session.user.username.clone();
    let is_root = session.user.is_root();
    for ps in pids {
        match ps.parse::<u32>() {
            Ok(pid) => match session.processes.renice_pid(pid, prio, &caller, is_root) {
                Ok((old, new)) => {
                    out.push_str(&format!(
                        "{} (process ID) old priority {}, new priority {}\n",
                        pid, old, new
                    ));
                }
                Err(e) => {
                    err.push_str(&format!("{}\n", e));
                    code = 1;
                }
            },
            Err(_) => {
                err.push_str(&format!("renice: invalid PID '{}'\n", ps));
                code = 1;
            }
        }
    }
    CommandOutput::mixed(out, err, code)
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
