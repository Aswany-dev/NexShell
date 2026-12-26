use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::DistroId;

/// Metadata for a simulated package in a distribution repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageSpec {
    pub name: String,
    pub version: String,
    pub size_kb: u32,
    pub description: String,
    pub section: String,
    pub dependencies: Vec<String>,
    pub aur: bool,
}

/// Persisted simulated package database for a distribution profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageDatabase {
    pub distro: DistroId,
    pub installed: BTreeMap<String, String>,
    pub available: BTreeMap<String, PackageSpec>,
    pub last_updated: Option<String>,
}

impl PackageDatabase {
    pub fn for_distro(distro: DistroId) -> Self {
        let specs = default_catalog(distro);
        let mut available = BTreeMap::new();
        let mut installed = BTreeMap::new();

        let base_installed: &[&str] = match distro {
            DistroId::Ubuntu => &[
                "coreutils",
                "bash",
                "grep",
                "sed",
                "gawk",
                "findutils",
                "tar",
                "gzip",
                "openssh-client",
                "curl",
                "wget",
                "nginx",
                "git",
                "python3",
                "nano",
                "vim",
                "net-tools",
                "ufw",
                "cron",
            ],
            DistroId::Kali => &[
                "coreutils",
                "bash",
                "zsh",
                "grep",
                "sed",
                "gawk",
                "findutils",
                "tar",
                "gzip",
                "openssh-client",
                "curl",
                "wget",
                "git",
                "python3",
                "vim",
                "net-tools",
                "nmap-sim",
                "tcpdump-sim",
                "wireshark-cli-sim",
            ],
            DistroId::Arch => &[
                "coreutils",
                "bash",
                "grep",
                "sed",
                "gawk",
                "findutils",
                "tar",
                "gzip",
                "openssh",
                "curl",
                "wget",
                "git",
                "python",
                "vim",
                "pacman",
                "systemd",
            ],
            DistroId::Debian => &[
                "coreutils",
                "bash",
                "grep",
                "sed",
                "gawk",
                "findutils",
                "tar",
                "gzip",
                "openssh-client",
                "curl",
                "nano",
                "cron",
                "systemd",
            ],
            DistroId::Fedora => &[
                "coreutils",
                "bash",
                "grep",
                "sed",
                "gawk",
                "findutils",
                "tar",
                "gzip",
                "openssh-clients",
                "curl",
                "wget",
                "git",
                "python3",
                "vim-enhanced",
                "dnf",
                "systemd",
            ],
        };

        for spec in specs {
            if base_installed.contains(&spec.name.as_str()) {
                installed.insert(spec.name.clone(), spec.version.clone());
            }
            available.insert(spec.name.clone(), spec);
        }

        Self {
            distro,
            installed,
            available,
            last_updated: None,
        }
    }

    pub fn is_installed(&self, name: &str) -> bool {
        self.installed.contains_key(name)
    }

    pub fn search(&self, query: &str) -> Vec<&PackageSpec> {
        let q = query.to_lowercase();
        self.available
            .values()
            .filter(|p| {
                p.name.to_lowercase().contains(&q) || p.description.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn install(&mut self, name: &str) -> Result<PackageSpec, String> {
        let spec =
            self.available.get(name).cloned().ok_or_else(|| {
                format!("Package '{}' not found in configured repositories", name)
            })?;
        self.installed
            .insert(spec.name.clone(), spec.version.clone());
        Ok(spec)
    }

    pub fn remove(&mut self, name: &str) -> Result<String, String> {
        self.installed
            .remove(name)
            .ok_or_else(|| format!("Package '{}' is not installed", name))
    }
}

fn pkg(
    name: &str,
    version: &str,
    size_kb: u32,
    section: &str,
    description: &str,
    deps: &[&str],
    aur: bool,
) -> PackageSpec {
    PackageSpec {
        name: name.to_string(),
        version: version.to_string(),
        size_kb,
        section: section.to_string(),
        description: description.to_string(),
        dependencies: deps.iter().map(|d| (*d).to_string()).collect(),
        aur,
    }
}

fn default_catalog(distro: DistroId) -> Vec<PackageSpec> {
    let ssh_name = match distro {
        DistroId::Arch => "openssh",
        DistroId::Fedora => "openssh-clients",
        _ => "openssh-client",
    };
    let py_name = if distro == DistroId::Arch {
        "python"
    } else {
        "python3"
    };
    let vim_name = if distro == DistroId::Fedora {
        "vim-enhanced"
    } else {
        "vim"
    };

    let mut list = vec![
        pkg(
            "coreutils",
            "9.5-1",
            2840,
            "base",
            "GNU core utilities (ls, cp, mv, cat, chmod)",
            &[],
            false,
        ),
        pkg(
            "bash",
            "5.2.21-2",
            1420,
            "shells",
            "GNU Bourne Again SHell",
            &["coreutils"],
            false,
        ),
        pkg(
            "zsh",
            "5.9-4",
            1980,
            "shells",
            "Shell with interactive completion features",
            &[],
            false,
        ),
        pkg(
            "grep",
            "3.11-4",
            460,
            "utils",
            "GNU grep pattern matching utilities",
            &[],
            false,
        ),
        pkg(
            "sed",
            "4.9-2",
            340,
            "utils",
            "GNU stream editor for filtering text",
            &[],
            false,
        ),
        pkg(
            "gawk",
            "5.2.1-2",
            910,
            "interpreters",
            "GNU awk pattern scanning language",
            &[],
            false,
        ),
        pkg(
            "findutils",
            "4.9.0-5",
            640,
            "utils",
            "Utilities for finding files (find, xargs)",
            &[],
            false,
        ),
        pkg(
            "tar",
            "1.35-1",
            820,
            "utils",
            "GNU version of the tar archiving utility",
            &[],
            false,
        ),
        pkg(
            "gzip",
            "1.12-1",
            190,
            "utils",
            "GNU compression utilities",
            &[],
            false,
        ),
        pkg(
            ssh_name,
            "9.7p1-1",
            1640,
            "net",
            "Secure Shell (SSH) client tools",
            &[],
            false,
        ),
        pkg(
            "curl",
            "8.7.1-2",
            520,
            "web",
            "Command line tool for transferring data with URL syntax",
            &[],
            false,
        ),
        pkg(
            "wget",
            "1.24.5-1",
            780,
            "web",
            "Retrieves files from the web",
            &[],
            false,
        ),
        pkg(
            "nginx",
            "1.26.1-1",
            2150,
            "httpd",
            "High-performance HTTP server and reverse proxy",
            &[],
            false,
        ),
        pkg(
            "git",
            "2.45.2-1",
            6420,
            "vcs",
            "Fast, scalable, distributed revision control system",
            &["curl"],
            false,
        ),
        pkg(
            py_name,
            "3.12.4-1",
            14200,
            "lang",
            "Interactive high-level object-oriented language",
            &[],
            false,
        ),
        pkg(
            vim_name,
            "9.1.049-1",
            3120,
            "editors",
            "Vi IMproved - enhanced vi editor",
            &[],
            false,
        ),
        pkg(
            "nano",
            "7.2-2",
            610,
            "editors",
            "Small, friendly text editor inspired by Pico",
            &[],
            false,
        ),
        pkg(
            "htop",
            "3.3.0-1",
            380,
            "admin",
            "Interactive process viewer for Unix systems",
            &[],
            false,
        ),
        pkg(
            "btop",
            "1.3.2-1",
            890,
            "admin",
            "Modern resource monitor showing CPU, memory, and network",
            &[],
            false,
        ),
        pkg(
            "tree",
            "2.1.1-2",
            110,
            "utils",
            "Displays directory trees in a depth-indented format",
            &[],
            false,
        ),
        pkg(
            "jq",
            "1.7.1-1",
            490,
            "utils",
            "Lightweight command-line JSON processor",
            &[],
            false,
        ),
        pkg(
            "net-tools",
            "2.10-1",
            320,
            "net",
            "Classic networking utilities (ifconfig, netstat)",
            &[],
            false,
        ),
        pkg(
            "ufw",
            "0.36.2-3",
            280,
            "admin",
            "Uncomplicated Firewall frontend for iptables",
            &[],
            false,
        ),
        pkg(
            "cron",
            "3.0pl1-184",
            160,
            "admin",
            "Process scheduling daemon",
            &[],
            false,
        ),
        pkg(
            "systemd",
            "256.2-1",
            5800,
            "admin",
            "System and service manager",
            &[],
            false,
        ),
        pkg(
            "postgresql",
            "16.3-1",
            18400,
            "database",
            "Object-relational SQL database server",
            &[],
            false,
        ),
        pkg(
            "docker",
            "27.0.3-1",
            34200,
            "admin",
            "Linux container runtime engine",
            &[],
            false,
        ),
        pkg(
            "ripgrep",
            "14.1.0-1",
            2140,
            "utils",
            "Fast recursive line-oriented search tool (rg)",
            &[],
            false,
        ),
        pkg(
            "fd",
            "10.1.0-1",
            1280,
            "utils",
            "Simple, fast alternative to find",
            &[],
            false,
        ),
        pkg(
            "bat",
            "0.24.0-1",
            2890,
            "utils",
            "cat clone with syntax highlighting",
            &[],
            false,
        ),
        pkg(
            "neofetch",
            "7.1.0-4",
            140,
            "utils",
            "Command-line system information tool",
            &[],
            false,
        ),
        pkg(
            "tmux",
            "3.4-1",
            720,
            "utils",
            "Terminal multiplexer for persistent sessions",
            &[],
            false,
        ),
        pkg(
            "nmap-sim",
            "7.95-sim",
            4800,
            "security",
            "Simulated educational network port explorer (lab only)",
            &[],
            false,
        ),
        pkg(
            "tcpdump-sim",
            "4.99.4-sim",
            920,
            "security",
            "Simulated packet capture trainer",
            &[],
            false,
        ),
        pkg(
            "wireshark-cli-sim",
            "4.2.5-sim",
            6400,
            "security",
            "Simulated terminal packet analysis lab tool",
            &[],
            false,
        ),
    ];

    match distro {
        DistroId::Arch => {
            list.push(pkg(
                "pacman",
                "6.1.0-3",
                1200,
                "base",
                "Arch Linux package manager",
                &[],
                false,
            ));
            list.push(pkg(
                "yay",
                "12.3.5-1",
                3400,
                "aur",
                "AUR helper written in Go",
                &["git"],
                true,
            ));
            list.push(pkg(
                "visual-studio-code-bin",
                "1.92.0-1",
                98000,
                "aur",
                "Visual Studio Code (simulated AUR package)",
                &[],
                true,
            ));
            list.push(pkg(
                "paru",
                "2.0.3-1",
                3900,
                "aur",
                "Feature-packed AUR helper",
                &["git"],
                true,
            ));
        }
        DistroId::Fedora => {
            list.push(pkg(
                "dnf",
                "4.20.0-1",
                2400,
                "base",
                "Dandified YUM package manager",
                &[],
                false,
            ));
        }
        _ => {}
    }

    list
}
