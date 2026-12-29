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
    #[serde(default)]
    pub nice: i8,
    #[serde(default)]
    pub service_unit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetActivityRecord {
    pub timestamp: String,
    pub tool: String,
    pub target: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetStats {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    #[serde(default)]
    pub recent: Vec<NetActivityRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessTable {
    pub next_pid: u32,
    pub processes: Vec<SimProcess>,
    #[serde(default)]
    pub net_stats: NetStats,
}

impl ProcessTable {
    pub fn default_for(user: &str, shell: &str) -> Self {
        Self {
            next_pid: 1450,
            net_stats: NetStats::default(),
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
                    nice: 0,
                    service_unit: None,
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
                    nice: 0,
                    service_unit: Some("systemd-journald.service".into()),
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
                    nice: 0,
                    service_unit: Some("ssh.service".into()),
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
                    nice: 0,
                    service_unit: Some("nginx.service".into()),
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
                    nice: 0,
                    service_unit: Some("nginx.service".into()),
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
                    nice: 0,
                    service_unit: Some("cron.service".into()),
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
                    nice: 0,
                    service_unit: None,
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
                    nice: 0,
                    service_unit: None,
                },
            ],
        }
    }

    pub const MAX_PROCESSES: usize = 256;

    pub fn spawn(&mut self, user: &str, command: &str) -> u32 {
        self.spawn_detailed(user, command, 1102, 0.5, 0.3, 12000, 0, "pts/0", "S", None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_detailed(
        &mut self,
        user: &str,
        command: &str,
        ppid: u32,
        cpu: f32,
        mem: f32,
        rss_kb: u32,
        nice: i8,
        tty: &str,
        stat: &str,
        service_unit: Option<&str>,
    ) -> u32 {
        if self.processes.len() >= Self::MAX_PROCESSES {
            if let Some(pos) = self.processes.iter().position(|p| p.pid >= 1450) {
                self.processes.remove(pos);
            } else if let Some(pos) = self.processes.iter().position(|p| p.pid > 1) {
                self.processes.remove(pos);
            }
        }
        let pid = self.next_pid;
        self.next_pid += 1;
        let clamped_nice = nice.clamp(-20, 19);
        let eff_stat = if clamped_nice < 0 && !stat.contains('<') {
            format!("{}<", stat)
        } else if clamped_nice > 0 && !stat.contains('N') {
            format!("{}N", stat)
        } else {
            stat.to_string()
        };
        self.processes.push(SimProcess {
            pid,
            ppid,
            user: user.into(),
            cpu,
            mem,
            vsz_kb: rss_kb.saturating_mul(2).max(16384),
            rss_kb,
            tty: tty.into(),
            stat: eff_stat,
            start: Utc::now().format("%H:%M").to_string(),
            time: "0:00".into(),
            command: command.into(),
            nice: clamped_nice,
            service_unit: service_unit.map(str::to_string),
        });
        pid
    }

    pub fn remove_service_processes(&mut self, unit: &str) -> Vec<SimProcess> {
        let mut removed = Vec::new();
        let mut kept = Vec::with_capacity(self.processes.len());
        for p in self.processes.drain(..) {
            if p.service_unit.as_deref() == Some(unit) {
                removed.push(p);
            } else {
                kept.push(p);
            }
        }
        self.processes = kept;
        removed
    }

    pub fn renice_pid(
        &mut self,
        pid: u32,
        nice: i8,
        caller_user: &str,
        is_root: bool,
    ) -> Result<(i8, i8), String> {
        let target_nice = nice.clamp(-20, 19);
        if target_nice < 0 && !is_root {
            return Err(format!(
                "renice: failed to set priority for {} (process ID): Permission denied (root required for negative nice)",
                pid
            ));
        }
        let Some(p) = self.processes.iter_mut().find(|p| p.pid == pid) else {
            return Err(format!(
                "renice: failed to get priority for {} (process ID): No such process",
                pid
            ));
        };
        if !is_root && p.user != caller_user {
            return Err(format!(
                "renice: failed to set priority for {} (process ID): Operation not permitted",
                pid
            ));
        }
        let old = p.nice;
        p.nice = target_nice;
        let base_stat: String = p.stat.chars().filter(|c| *c != '<' && *c != 'N').collect();
        p.stat = if target_nice < 0 {
            format!("{}<", base_stat)
        } else if target_nice > 0 {
            format!("{}N", base_stat)
        } else {
            base_stat
        };
        Ok((old, target_nice))
    }

    pub fn record_net_activity(&mut self, tool: &str, target: &str, rx_bytes: u64, tx_bytes: u64) {
        self.net_stats.rx_bytes = self.net_stats.rx_bytes.saturating_add(rx_bytes);
        self.net_stats.tx_bytes = self.net_stats.tx_bytes.saturating_add(tx_bytes);
        self.net_stats.rx_packets = self
            .net_stats
            .rx_packets
            .saturating_add((rx_bytes / 512).max(1));
        self.net_stats.tx_packets = self
            .net_stats
            .tx_packets
            .saturating_add((tx_bytes / 512).max(1));
        self.net_stats.recent.push(NetActivityRecord {
            timestamp: Utc::now().format("%H:%M:%S").to_string(),
            tool: tool.to_string(),
            target: target.to_string(),
            rx_bytes,
            tx_bytes,
        });
        if self.net_stats.recent.len() > 30 {
            let drain = self.net_stats.recent.len() - 30;
            self.net_stats.recent.drain(0..drain);
        }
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
