use std::collections::BTreeMap;

use chrono::Utc;
use serde::{Deserialize, Serialize};

/// Simulated running Linux process entry for `ps`, `kill`, `pkill`, `top`, and `htop`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimProcess {
    pub pid: u32,
    pub ppid: u32,
    pub user: String,
    pub cpu: f32,
    pub mem: f32,
    pub vsz_kb: u32,
    pub rss_kb: u32,
    pub tty: String,
    pub stat: String,
    pub start: String,
    pub time: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessTable {
    pub next_pid: u32,
    pub processes: Vec<SimProcess>,
}

impl ProcessTable {
    pub fn default_for(user: &str, shell: &str) -> Self {
        Self {
            next_pid: 1450,
            processes: vec![
                SimProcess {
                    pid: 1,
                    ppid: 0,
                    user: "root".into(),
                    cpu: 0.1,
                    mem: 0.2,
                    vsz_kb: 168420,
                    rss_kb: 12480,
                    tty: "?".into(),
                    stat: "Ss".into(),
                    start: "09:00".into(),
                    time: "0:03".into(),
                    command: "/sbin/init splash".into(),
                },
                SimProcess {
                    pid: 245,
                    ppid: 1,
                    user: "root".into(),
                    cpu: 0.0,
                    mem: 0.3,
                    vsz_kb: 98400,
                    rss_kb: 24120,
                    tty: "?".into(),
                    stat: "Ss".into(),
                    start: "09:00".into(),
                    time: "0:01".into(),
                    command: "/lib/systemd/systemd-journald".into(),
                },
                SimProcess {
                    pid: 412,
                    ppid: 1,
                    user: "root".into(),
                    cpu: 0.0,
                    mem: 0.1,
                    vsz_kb: 15420,
                    rss_kb: 9120,
                    tty: "?".into(),
                    stat: "Ss".into(),
                    start: "09:00".into(),
                    time: "0:00".into(),
                    command: "sshd: /usr/sbin/sshd -D [listener]".into(),
                },
                SimProcess {
                    pid: 518,
                    ppid: 1,
                    user: "root".into(),
                    cpu: 0.2,
                    mem: 0.2,
                    vsz_kb: 55210,
                    rss_kb: 14800,
                    tty: "?".into(),
                    stat: "Ss".into(),
                    start: "09:00".into(),
                    time: "0:00".into(),
                    command: "nginx: master process /usr/sbin/nginx".into(),
                },
                SimProcess {
                    pid: 519,
                    ppid: 518,
                    user: "www-data".into(),
                    cpu: 0.4,
                    mem: 0.4,
                    vsz_kb: 58300,
                    rss_kb: 28400,
                    tty: "?".into(),
                    stat: "S".into(),
                    start: "09:00".into(),
                    time: "0:02".into(),
                    command: "nginx: worker process".into(),
                },
                SimProcess {
                    pid: 620,
                    ppid: 1,
                    user: "root".into(),
                    cpu: 0.0,
                    mem: 0.1,
                    vsz_kb: 11200,
                    rss_kb: 4120,
                    tty: "?".into(),
                    stat: "Ss".into(),
                    start: "09:00".into(),
                    time: "0:00".into(),
                    command: "/usr/sbin/cron -f".into(),
                },
                SimProcess {
                    pid: 1102,
                    ppid: 1,
                    user: user.into(),
                    cpu: 0.3,
                    mem: 0.5,
                    vsz_kb: 24600,
                    rss_kb: 18200,
                    tty: "pts/0".into(),
                    stat: "Ss".into(),
                    start: "09:10".into(),
                    time: "0:01".into(),
                    command: format!("-{}", shell),
                },
                SimProcess {
                    pid: 1388,
                    ppid: 1102,
                    user: user.into(),
                    cpu: 1.8,
                    mem: 0.9,
                    vsz_kb: 142000,
                    rss_kb: 68400,
                    tty: "pts/0".into(),
                    stat: "S+".into(),
                    start: "09:15".into(),
                    time: "0:04".into(),
                    command: "python3 /opt/apps/worker.py".into(),
                },
            ],
        }
    }

    pub const MAX_PROCESSES: usize = 256;

    pub fn spawn(&mut self, user: &str, command: &str) -> u32 {
        if self.processes.len() >= Self::MAX_PROCESSES {
            if let Some(pos) = self.processes.iter().position(|p| p.pid >= 1450) {
                self.processes.remove(pos);
            } else if let Some(pos) = self.processes.iter().position(|p| p.pid > 1) {
                self.processes.remove(pos);
            }
        }
        let pid = self.next_pid;
        self.next_pid += 1;
        self.processes.push(SimProcess {
            pid,
            ppid: 1102,
            user: user.into(),
            cpu: 0.5,
            mem: 0.3,
            vsz_kb: 32000,
            rss_kb: 12000,
            tty: "pts/0".into(),
            stat: "S".into(),
            start: Utc::now().format("%H:%M").to_string(),
            time: "0:00".into(),
            command: command.into(),
        });
        pid
    }

    pub fn kill_pid(&mut self, pid: u32) -> Result<SimProcess, String> {
        if pid == 1 {
            return Err("kill: (1) - Operation not permitted (init)".to_string());
        }
        if let Some(pos) = self.processes.iter().position(|p| p.pid == pid) {
            Ok(self.processes.remove(pos))
        } else {
            Err(format!("kill: ({}) - No such process", pid))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceUnit {
    pub name: String,
    pub description: String,
    pub active: bool,
    pub enabled: bool,
    pub main_pid: Option<u32>,
    pub listen_port: Option<(u16, String)>,
    pub memory_mb: f32,
    #[serde(default)]
    pub failed: bool,
    #[serde(default)]
    pub failed_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub timestamp: String,
    pub unit: String,
    pub priority: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceManager {
    pub units: BTreeMap<String, ServiceUnit>,
    pub journal: Vec<JournalEntry>,
}

impl ServiceManager {
    pub fn default_for(hostname: &str) -> Self {
        let mut units = BTreeMap::new();
        let add = |m: &mut BTreeMap<String, ServiceUnit>,
                   name: &str,
                   desc: &str,
                   active: bool,
                   enabled: bool,
                   pid: Option<u32>,
                   port: Option<(u16, &str)>,
                   mem: f32| {
            m.insert(
                name.to_string(),
                ServiceUnit {
                    name: name.to_string(),
                    description: desc.to_string(),
                    active,
                    enabled,
                    main_pid: pid,
                    listen_port: port.map(|(p, proto)| (p, proto.to_string())),
                    memory_mb: mem,
                    failed: false,
                    failed_reason: None,
                },
            );
        };
        add(
            &mut units,
            "ssh.service",
            "OpenBSD Secure Shell server",
            true,
            true,
            Some(412),
            Some((22, "tcp")),
            8.9,
        );
        add(
            &mut units,
            "nginx.service",
            "A high performance web server and reverse proxy",
            true,
            true,
            Some(518),
            Some((80, "tcp")),
            27.8,
        );
        add(
            &mut units,
            "cron.service",
            "Regular background program processing daemon",
            true,
            true,
            Some(620),
            None,
            4.0,
        );
        add(
            &mut units,
            "systemd-journald.service",
            "Journal Logging Service",
            true,
            true,
            Some(245),
            None,
            23.5,
        );
        add(
            &mut units,
            "ufw.service",
            "Uncomplicated firewall",
            true,
            true,
            None,
            None,
            0.0,
        );
        add(
            &mut units,
            "postgresql.service",
            "PostgreSQL Cluster 16-main",
            false,
            false,
            None,
            Some((5432, "tcp")),
            0.0,
        );
        add(
            &mut units,
            "docker.service",
            "Docker Application Container Engine",
            false,
            false,
            None,
            None,
            0.0,
        );

        let now = Utc::now().format("%b %d %H:%M:%S").to_string();
        let journal = vec![
            JournalEntry {
                timestamp: now.clone(),
                unit: "systemd-journald.service".into(),
                priority: "info".into(),
                message: format!(
                    "{} systemd-journald[245]: Runtime journal initialized (simulated).",
                    hostname
                ),
            },
            JournalEntry {
                timestamp: now.clone(),
                unit: "ssh.service".into(),
                priority: "info".into(),
                message: format!(
                    "{} sshd[412]: Server listening on 0.0.0.0 port 22.",
                    hostname
                ),
            },
            JournalEntry {
                timestamp: now.clone(),
                unit: "ssh.service".into(),
                priority: "warning".into(),
                message: format!(
                    "{} sshd[901]: Failed password for invalid user admin from 198.51.100.23",
                    hostname
                ),
            },
            JournalEntry {
                timestamp: now.clone(),
                unit: "nginx.service".into(),
                priority: "info".into(),
                message: format!(
                    "{} nginx[518]: Started A high performance web server.",
                    hostname
                ),
            },
            JournalEntry {
                timestamp: now.clone(),
                unit: "nginx.service".into(),
                priority: "err".into(),
                message: format!(
                    "{} nginx[519]: upstream backend timed out on /login",
                    hostname
                ),
            },
            JournalEntry {
                timestamp: now.clone(),
                unit: "cron.service".into(),
                priority: "info".into(),
                message: format!("{} cron[620]: (CRON) INFO (Running @reboot jobs)", hostname),
            },
            JournalEntry {
                timestamp: now,
                unit: "postgresql.service".into(),
                priority: "info".into(),
                message: format!(
                    "{} systemd[1]: postgresql.service is currently inactive (dead).",
                    hostname
                ),
            },
        ];

        Self { units, journal }
    }

    pub fn normalize_unit(name: &str) -> String {
        if name.ends_with(".service") {
            name.to_string()
        } else {
            format!("{}.service", name)
        }
    }

    pub fn log(&mut self, hostname: &str, unit: &str, priority: &str, msg: &str) {
        self.journal.push(JournalEntry {
            timestamp: Utc::now().format("%b %d %H:%M:%S").to_string(),
            unit: unit.to_string(),
            priority: priority.to_string(),
            message: format!("{} {}", hostname, msg),
        });
        if self.journal.len() > 200 {
            self.journal.drain(0..self.journal.len() - 200);
        }
    }
}

/// Simulated host definition for `curl`, `wget`, `ssh`, `ping`, `dig`, `nmap`.
#[derive(Debug, Clone)]
pub struct LabHost {
    pub hostname: &'static str,
    pub ip: &'static str,
    pub open_ports: &'static [(u16, &'static str, &'static str)],
    pub banner: &'static str,
}

pub fn lab_hosts() -> &'static [LabHost] {
    &[
        LabHost {
            hostname: "web-prod.local",
            ip: "10.10.0.5",
            open_ports: &[
                (22, "ssh", "OpenSSH 9.6p1"),
                (80, "http", "nginx 1.26.1"),
                (443, "https", "nginx 1.26.1"),
            ],
            banner: "web-prod.local — Simulated Production Frontend (Ubuntu 24.04)",
        },
        LabHost {
            hostname: "db-internal.local",
            ip: "10.10.0.10",
            open_ports: &[
                (22, "ssh", "OpenSSH 9.6p1"),
                (5432, "postgresql", "PostgreSQL 16.3"),
            ],
            banner: "db-internal.local — Simulated Database Server (Debian 13)",
        },
        LabHost {
            hostname: "api.nexshell.local",
            ip: "10.10.0.20",
            open_ports: &[
                (80, "http", "NexAPI 1.0"),
                (8080, "http-alt", "NexAPI Metrics"),
            ],
            banner: "api.nexshell.local — Simulated JSON REST Fixture",
        },
    ]
}

pub fn find_lab_host(target: &str) -> Option<&'static LabHost> {
    let t = target.trim().to_lowercase();
    lab_hosts().iter().find(|h| h.hostname == t || h.ip == t)
}
