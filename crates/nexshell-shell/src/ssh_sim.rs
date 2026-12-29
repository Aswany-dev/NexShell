use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteHost {
    pub hostname: String,
    pub ip: String,
    pub user: String,
    pub banner: String,
    pub fingerprint: String,
    pub key_only: bool,
    pub sshd_running: bool,
    pub authorized_keys: Vec<String>,
    pub files: BTreeMap<String, String>,
    pub services: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SshState {
    pub hosts: BTreeMap<String, RemoteHost>,
    pub connection_log: Vec<String>,
}

impl Default for SshState {
    fn default() -> Self {
        let mut hosts = BTreeMap::new();

        let mut web_files = BTreeMap::new();
        web_files.insert("/etc/hostname".into(), "web-prod\n".into());
        web_files.insert(
            "/var/www/index.html".into(),
            "<h1>NexShell Web Production</h1>\n".into(),
        );
        web_files.insert(
            "/var/log/nginx/access.log".into(),
            "10.10.0.2 GET / HTTP/1.1 200\n".into(),
        );
        let mut web_svcs = BTreeMap::new();
        web_svcs.insert("nginx".into(), "active (running)".into());
        web_svcs.insert("sshd".into(), "active (running)".into());
        hosts.insert(
            "web-prod.local".into(),
            RemoteHost {
                hostname: "web-prod.local".into(),
                ip: "10.10.0.5".into(),
                user: "admin".into(),
                banner: "Ubuntu 24.04 LTS (OpenSSH_9.6p1)".into(),
                fingerprint: "SHA256:9xK2WebProdSimFingerprint001".into(),
                key_only: false,
                sshd_running: true,
                authorized_keys: Vec::new(),
                files: web_files,
                services: web_svcs,
            },
        );

        let mut db_files = BTreeMap::new();
        db_files.insert("/etc/hostname".into(), "db-internal\n".into());
        db_files.insert(
            "/etc/postgresql/pg.conf".into(),
            "listen_addresses = '10.10.0.10'\nmax_connections = 100\n".into(),
        );
        let mut db_svcs = BTreeMap::new();
        db_svcs.insert("postgresql".into(), "active (running)".into());
        db_svcs.insert("sshd".into(), "active (running)".into());
        hosts.insert(
            "db-internal.local".into(),
            RemoteHost {
                hostname: "db-internal.local".into(),
                ip: "10.10.0.10".into(),
                user: "dba".into(),
                banner: "Debian 12 (OpenSSH_9.2p1) — key-only auth".into(),
                fingerprint: "SHA256:4pL7DbInternalSimFingerprint002".into(),
                key_only: true,
                sshd_running: true,
                authorized_keys: Vec::new(),
                files: db_files,
                services: db_svcs,
            },
        );

        let mut bastion_files = BTreeMap::new();
        bastion_files.insert("/etc/hostname".into(), "bastion\n".into());
        bastion_files.insert(
            "/etc/motd".into(),
            "Authorized jump host access only.\n".into(),
        );
        let mut bastion_svcs = BTreeMap::new();
        bastion_svcs.insert("sshd".into(), "active (running)".into());
        hosts.insert(
            "bastion.local".into(),
            RemoteHost {
                hostname: "bastion.local".into(),
                ip: "10.10.0.25".into(),
                user: "ops".into(),
                banner: "Alpine Linux 3.20 (OpenSSH_9.7p1 Jump Host)".into(),
                fingerprint: "SHA256:7mN1BastionSimFingerprint003".into(),
                key_only: false,
                sshd_running: true,
                authorized_keys: Vec::new(),
                files: bastion_files,
                services: bastion_svcs,
            },
        );

        Self {
            hosts,
            connection_log: Vec::new(),
        }
    }
}

impl SshState {
    pub fn find_host(&self, host_or_ip: &str) -> Option<&RemoteHost> {
        let low = host_or_ip.trim().to_ascii_lowercase();
        self.hosts
            .values()
            .find(|h| h.hostname.eq_ignore_ascii_case(&low) || h.ip == low)
    }

    pub fn find_host_mut(&mut self, host_or_ip: &str) -> Option<&mut RemoteHost> {
        let key = self.find_host(host_or_ip)?.hostname.clone();
        self.hosts.get_mut(&key)
    }

    pub fn record_log(&mut self, line: impl Into<String>) {
        self.connection_log.push(line.into());
        if self.connection_log.len() > 40 {
            let drain = self.connection_log.len() - 40;
            self.connection_log.drain(0..drain);
        }
    }
}
