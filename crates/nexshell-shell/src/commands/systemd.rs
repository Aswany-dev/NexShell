use crate::commands::CommandOutput;
use crate::runtime::ServiceManager;
use crate::ShellSession;

pub fn cmd_systemctl(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(action) = args.first().map(String::as_str) else {
        return cmd_list_units(session);
    };

    if action == "list-units" {
        return cmd_list_units(session);
    }

    let Some(raw_unit) = args.get(1) else {
        return CommandOutput::err(format!("systemctl: '{}' requires a unit name\n", action), 1);
    };
    let unit_name = ServiceManager::normalize_unit(raw_unit);
    let hostname = session.profile.hostname.clone();

    match action {
        "status" => {
            let Some(u) = session.services.units.get(&unit_name) else {
                return CommandOutput::err(format!("Unit {} could not be found.\n", unit_name), 4);
            };
            let state_badge = if u.active {
                "\x1b[1;32mactive (running)\x1b[0m".to_string()
            } else if u.failed {
                let reason = u.failed_reason.as_deref().unwrap_or("exit-code");
                format!("\x1b[1;31mfailed (Result: {})\x1b[0m", reason)
            } else {
                "\x1b[1;31minactive (dead)\x1b[0m".to_string()
            };
            let enabled = if u.enabled { "enabled" } else { "disabled" };
            let pid_line = u
                .main_pid
                .map(|p| format!("   Main PID: {}\n", p))
                .unwrap_or_default();
            let mut recent_logs: Vec<String> = session
                .services
                .journal
                .iter()
                .filter(|j| j.unit == unit_name)
                .rev()
                .take(3)
                .map(|j| format!("{} {}", j.timestamp, j.message))
                .collect();
            recent_logs.reverse();
            let log_block = if recent_logs.is_empty() {
                String::new()
            } else {
                format!("\n{}", recent_logs.join("\n"))
            };
            CommandOutput::mixed(
                format!(
                    "● {} - {}\n     Loaded: loaded (/lib/systemd/system/{}; {})\n     Active: {} (NexShell simulated)\n{}     Memory: {:.1}M{}\n",
                    u.name, u.description, u.name, enabled, state_badge, pid_line, u.memory_mb, log_block
                ),
                "",
                if u.active { 0 } else { 3 },
            )
        }
        "is-active" => {
            let state = match session.services.units.get(&unit_name) {
                Some(u) if u.active => ("active\n", 0),
                Some(u) if u.failed => ("failed\n", 3),
                _ => ("inactive\n", 3),
            };
            CommandOutput::mixed(state.0, "", state.1)
        }
        "start" | "restart" => {
            if !session.services.units.contains_key(&unit_name) {
                return CommandOutput::err(
                    format!("Failed to {} {}: Unit not found.\n", action, unit_name),
                    5,
                );
            }
            let (main_pid, mem_mb) = spawn_service_procs(session, &unit_name);
            let desc = {
                let u = session
                    .services
                    .units
                    .get_mut(&unit_name)
                    .expect("unit exists");
                u.active = true;
                u.failed = false;
                u.failed_reason = None;
                u.main_pid = Some(main_pid);
                u.memory_mb = mem_mb;
                u.description.clone()
            };
            session.services.log(
                &hostname,
                &unit_name,
                "info",
                &format!(
                    "systemd[1]: {} {} - {}.",
                    if action == "restart" {
                        "Restarted"
                    } else {
                        "Started"
                    },
                    unit_name,
                    desc
                ),
            );
            CommandOutput::ok_empty()
        }
        "stop" => {
            let Some(u) = session.services.units.get_mut(&unit_name) else {
                return CommandOutput::err(
                    format!("Failed to stop {}: Unit not found.\n", unit_name),
                    5,
                );
            };
            u.active = false;
            u.failed = false;
            u.failed_reason = None;
            u.main_pid = None;
            u.memory_mb = 0.0;
            session.processes.remove_service_processes(&unit_name);
            session.services.log(
                &hostname,
                &unit_name,
                "info",
                &format!("systemd[1]: Stopped {}.", unit_name),
            );
            CommandOutput::ok_empty()
        }
        "enable" => {
            let Some(u) = session.services.units.get_mut(&unit_name) else {
                return CommandOutput::err(format!("Unit {} could not be found.\n", unit_name), 1);
            };
            u.enabled = true;
            CommandOutput::ok(format!("Created symlink /etc/systemd/system/multi-user.target.wants/{} → /lib/systemd/system/{}.\n", unit_name, unit_name))
        }
        "disable" => {
            let Some(u) = session.services.units.get_mut(&unit_name) else {
                return CommandOutput::err(format!("Unit {} could not be found.\n", unit_name), 1);
            };
            u.enabled = false;
            CommandOutput::ok(format!(
                "Removed /etc/systemd/system/multi-user.target.wants/{}.\n",
                unit_name
            ))
        }
        other => CommandOutput::err(format!("Unknown command verb '{}'.\n", other), 1),
    }
}

fn cmd_list_units(session: &ShellSession) -> CommandOutput {
    let mut out =
        String::from("  UNIT                       LOAD   ACTIVE   SUB     DESCRIPTION\n");
    for u in session.services.units.values() {
        let (act, sub) = if u.active {
            ("active", "running")
        } else if u.failed {
            ("failed", "failed")
        } else {
            ("inactive", "dead")
        };
        out.push_str(&format!(
            "  {:<26} loaded {:<8} {:<7} {}\n",
            u.name, act, sub, u.description
        ));
    }
    out.push_str(&format!(
        "\n{} loaded units listed (simulated).\n",
        session.services.units.len()
    ));
    CommandOutput::ok(out)
}

pub fn cmd_journalctl(session: &ShellSession, args: &[String]) -> CommandOutput {
    let mut unit_filter: Option<String> = None;
    let mut prio_filter: Option<String> = None;
    let mut limit: usize = 50;
    let mut reverse = false;
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "-u" | "--unit" => {
                if let Some(u) = args.get(i + 1) {
                    unit_filter = Some(ServiceManager::normalize_unit(u));
                    i += 1;
                }
            }
            "-n" | "--lines" => {
                if let Some(n) = args.get(i + 1) {
                    limit = n.parse().unwrap_or(50);
                    i += 1;
                }
            }
            "-p" | "--priority" => {
                if let Some(p) = args.get(i + 1) {
                    prio_filter = Some(p.to_lowercase());
                    i += 1;
                }
            }
            "-r" | "--reverse" => reverse = true,
            "--no-pager" | "-b" => {}
            _ => {}
        }
        i += 1;
    }

    let mut entries: Vec<_> = session
        .services
        .journal
        .iter()
        .filter(|e| {
            let u_ok = unit_filter.as_ref().is_none_or(|u| &e.unit == u);
            let p_ok = prio_filter.as_ref().is_none_or(|p| {
                if p == "err" || p == "error" || p == "3" {
                    e.priority == "err"
                } else if p == "warning" || p == "warn" || p == "4" {
                    e.priority == "warning" || e.priority == "err"
                } else {
                    true
                }
            });
            u_ok && p_ok
        })
        .collect();

    if reverse {
        entries.reverse();
    } else if entries.len() > limit {
        entries = entries[entries.len() - limit..].to_vec();
    }

    if entries.is_empty() {
        return CommandOutput::ok("-- No entries --\n");
    }

    let mut out = String::new();
    for e in entries.into_iter().take(limit) {
        let line = format!("{} {}\n", e.timestamp, e.message);
        if e.priority == "err" {
            out.push_str(&format!("\x1b[1;31m{}\x1b[0m", line));
        } else if e.priority == "warning" {
            out.push_str(&format!("\x1b[33m{}\x1b[0m", line));
        } else {
            out.push_str(&line);
        }
    }
    CommandOutput::ok(out)
}

pub fn spawn_service_procs(session: &mut ShellSession, unit_name: &str) -> (u32, f32) {
    session.processes.remove_service_processes(unit_name);
    match unit_name {
        "nginx.service" => {
            let master = session.processes.spawn_detailed(
                "root",
                "nginx: master process /usr/sbin/nginx",
                1,
                0.2,
                0.2,
                14800,
                0,
                "?",
                "Ss",
                Some(unit_name),
            );
            let _worker = session.processes.spawn_detailed(
                "www-data",
                "nginx: worker process",
                master,
                0.4,
                0.4,
                28400,
                0,
                "?",
                "S",
                Some(unit_name),
            );
            (master, 27.8)
        }
        "ssh.service" => {
            let pid = session.processes.spawn_detailed(
                "root",
                "sshd: /usr/sbin/sshd -D [listener]",
                1,
                0.0,
                0.1,
                9120,
                0,
                "?",
                "Ss",
                Some(unit_name),
            );
            (pid, 8.9)
        }
        "cron.service" => {
            let pid = session.processes.spawn_detailed(
                "root",
                "/usr/sbin/cron -f",
                1,
                0.0,
                0.1,
                4120,
                0,
                "?",
                "Ss",
                Some(unit_name),
            );
            (pid, 4.0)
        }
        "systemd-journald.service" => {
            let pid = session.processes.spawn_detailed(
                "root",
                "/lib/systemd/systemd-journald",
                1,
                0.0,
                0.3,
                24120,
                0,
                "?",
                "Ss",
                Some(unit_name),
            );
            (pid, 23.5)
        }
        "postgresql.service" => {
            let pid = session.processes.spawn_detailed(
                "postgres",
                "/usr/lib/postgresql/16/bin/postgres -D /var/lib/postgresql/16/main",
                1,
                0.6,
                1.2,
                98304,
                0,
                "?",
                "Ss",
                Some(unit_name),
            );
            (pid, 96.0)
        }
        "docker.service" => {
            let pid = session.processes.spawn_detailed(
                "root",
                "/usr/bin/dockerd -H fd://",
                1,
                0.5,
                0.9,
                73728,
                0,
                "?",
                "Ssl",
                Some(unit_name),
            );
            (pid, 72.0)
        }
        other => {
            let base = other.trim_end_matches(".service");
            let pid = session.processes.spawn_detailed(
                "root",
                &format!("/usr/sbin/{}", base),
                1,
                0.1,
                0.2,
                18840,
                0,
                "?",
                "Ss",
                Some(other),
            );
            (pid, 18.4)
        }
    }
}
