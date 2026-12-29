use std::collections::{BTreeMap, HashSet};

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
    #[serde(default)]
    pub available_update: Option<String>,
    #[serde(default)]
    pub essential: bool,
}

/// Deterministic dependency resolution plan for installing a package.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstallPlan {
    pub target: String,
    /// Packages to install in dependency-first order (target is last if not yet installed).
    pub to_install: Vec<String>,
    /// Transitive dependencies (or target) that are already installed.
    pub already_installed: Vec<String>,
    /// Unresolvable dependency names missing from the configured catalog.
    pub missing_deps: Vec<String>,
    pub total_download_kb: u32,
}

/// Impact analysis plan for removing an installed package.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemovePlan {
    pub target: String,
    pub installed_version: Option<String>,
    pub blocked_by: Vec<String>,
    pub essential: bool,
    pub can_remove: bool,
}

/// Available upgrade metadata for an installed package.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackageUpgradeInfo {
    pub name: String,
    pub installed_version: String,
    pub candidate_version: String,
    pub size_kb: u32,
}

/// Persisted simulated package database for a distribution profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageDatabase {
    pub distro: DistroId,
    pub installed: BTreeMap<String, String>,
    pub available: BTreeMap<String, PackageSpec>,
    pub last_updated: Option<String>,
}

fn base_installed_for(distro: DistroId) -> &'static [&'static str] {
    match distro {
        DistroId::Ubuntu => &[
            "coreutils",
            "bash",
            "grep",
            "sed",
            "gawk",
            "findutils",
            "tar",
            "gzip",
            "openssl",
            "ca-certificates",
            "pcre2",
            "iptables",
            "libffi",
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
            "openssl",
            "ca-certificates",
            "pcre2",
            "ncurses",
            "libffi",
            "libpcap",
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
            "openssl",
            "ca-certificates",
            "pcre2",
            "libffi",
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
            "openssl",
            "ca-certificates",
            "pcre2",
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
            "openssl",
            "ca-certificates",
            "pcre2",
            "libffi",
            "openssh-clients",
            "curl",
            "wget",
            "git",
            "python3",
            "vim-enhanced",
            "dnf",
            "systemd",
        ],
    }
}

impl PackageDatabase {
    pub fn for_distro(distro: DistroId) -> Self {
        let specs = default_catalog(distro);
        let mut available = BTreeMap::new();
        let mut installed = BTreeMap::new();
        let base_installed = base_installed_for(distro);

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

    /// Refreshes catalog metadata (dependencies, essential flags, updates, newly added libs)
    /// from the embedded distro catalog without overwriting the user's installed state.
    pub fn sync_catalog_metadata(&mut self) {
        let base = base_installed_for(self.distro);
        for spec in default_catalog(self.distro) {
            let is_new = !self.available.contains_key(&spec.name);
            let installed_ver = self.installed.get(&spec.name).cloned();
            let mut merged = spec;
            if let (Some(inst), Some(cand)) = (&installed_ver, &merged.available_update) {
                if inst == cand {
                    merged.version = cand.clone();
                    merged.available_update = None;
                }
            }
            if is_new && base.contains(&merged.name.as_str()) {
                self.installed
                    .insert(merged.name.clone(), merged.version.clone());
            }
            self.available.insert(merged.name.clone(), merged);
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

    /// Computes a deterministic post-order (dependencies-first) install plan with cycle detection.
    pub fn resolve_install_plan(&self, name: &str) -> Result<InstallPlan, String> {
        if !self.available.contains_key(name) {
            return Err(format!(
                "Package '{}' not found in configured repositories",
                name
            ));
        }
        let mut visiting = HashSet::new();
        let mut visited = HashSet::new();
        let mut to_install = Vec::new();
        let mut already_installed = Vec::new();
        let mut missing_deps = Vec::new();

        self.dfs_install(
            name,
            &mut visiting,
            &mut visited,
            &mut to_install,
            &mut already_installed,
            &mut missing_deps,
        );

        let total_download_kb = to_install
            .iter()
            .filter_map(|pkg_name| self.available.get(pkg_name).map(|s| s.size_kb))
            .sum();

        Ok(InstallPlan {
            target: name.to_string(),
            to_install,
            already_installed,
            missing_deps,
            total_download_kb,
        })
    }

    fn dfs_install(
        &self,
        name: &str,
        visiting: &mut HashSet<String>,
        visited: &mut HashSet<String>,
        to_install: &mut Vec<String>,
        already_installed: &mut Vec<String>,
        missing_deps: &mut Vec<String>,
    ) {
        if visited.contains(name) || visiting.contains(name) {
            return;
        }
        let Some(spec) = self.available.get(name) else {
            if !missing_deps.iter().any(|m| m == name) {
                missing_deps.push(name.to_string());
            }
            return;
        };
        visiting.insert(name.to_string());
        for dep in &spec.dependencies {
            self.dfs_install(
                dep,
                visiting,
                visited,
                to_install,
                already_installed,
                missing_deps,
            );
        }
        visiting.remove(name);
        visited.insert(name.to_string());

        if self.installed.contains_key(name) {
            already_installed.push(name.to_string());
        } else {
            to_install.push(name.to_string());
        }
    }

    /// Resolves and installs `name` along with all missing transitive dependencies.
    pub fn install_with_deps(&mut self, name: &str) -> Result<InstallPlan, String> {
        let plan = self.resolve_install_plan(name)?;
        if !plan.missing_deps.is_empty() {
            return Err(format!(
                "Unmet dependencies for '{}': {}",
                name,
                plan.missing_deps.join(", ")
            ));
        }
        for pkg_name in &plan.to_install {
            if let Some(spec) = self.available.get(pkg_name) {
                self.installed
                    .insert(spec.name.clone(), spec.version.clone());
            }
        }
        Ok(plan)
    }

    /// Returns sorted names of currently installed packages that directly depend on `name`.
    pub fn reverse_dependents(&self, name: &str) -> Vec<String> {
        let mut deps: Vec<String> = self
            .installed
            .keys()
            .filter(|inst| {
                *inst != name
                    && self
                        .available
                        .get(*inst)
                        .is_some_and(|spec| spec.dependencies.iter().any(|d| d == name))
            })
            .cloned()
            .collect();
        deps.sort();
        deps
    }

    /// Evaluates whether removing `name` would break installed dependents or an essential package.
    pub fn resolve_remove_plan(&self, name: &str) -> Result<RemovePlan, String> {
        let installed_version = self.installed.get(name).cloned();
        if installed_version.is_none() && !self.available.contains_key(name) {
            return Err(format!(
                "Package '{}' not found in configured repositories",
                name
            ));
        }
        let essential = self.available.get(name).is_some_and(|s| s.essential);
        let blocked_by = self.reverse_dependents(name);
        let can_remove = installed_version.is_some() && !essential && blocked_by.is_empty();
        Ok(RemovePlan {
            target: name.to_string(),
            installed_version,
            blocked_by,
            essential,
            can_remove,
        })
    }

    /// Removes `name` unless it is essential or required by another installed package (override with `force`).
    pub fn remove_safe(&mut self, name: &str, force: bool) -> Result<String, String> {
        if !self.installed.contains_key(name) {
            return Err(format!("Package '{}' is not installed", name));
        }
        let plan = self.resolve_remove_plan(name)?;
        if !force && plan.essential {
            return Err(format!(
                "Refusing to remove essential base package '{}'",
                name
            ));
        }
        if !force && !plan.blocked_by.is_empty() {
            return Err(format!(
                "Cannot remove '{}': required by {}",
                name,
                plan.blocked_by.join(", ")
            ));
        }
        self.remove(name)
    }

    /// Lists all installed packages that have a newer candidate version in the catalog.
    pub fn list_upgradable(&self) -> Vec<PackageUpgradeInfo> {
        self.installed
            .iter()
            .filter_map(|(name, inst_ver)| {
                let spec = self.available.get(name)?;
                let cand = spec.available_update.as_ref()?;
                if inst_ver == cand {
                    return None;
                }
                Some(PackageUpgradeInfo {
                    name: name.clone(),
                    installed_version: inst_ver.clone(),
                    candidate_version: cand.clone(),
                    size_kb: spec.size_kb,
                })
            })
            .collect()
    }

    /// Upgrades either a single package (`Some(name)`) or all upgradable installed packages (`None`).
    /// Returns the upgraded entries; callers may update `last_updated` with a timestamp.
    pub fn upgrade_packages(&mut self, target: Option<&str>) -> Vec<PackageUpgradeInfo> {
        let upgrades: Vec<PackageUpgradeInfo> = self
            .list_upgradable()
            .into_iter()
            .filter(|u| target.is_none_or(|t| t == u.name))
            .collect();
        for u in &upgrades {
            self.installed
                .insert(u.name.clone(), u.candidate_version.clone());
            if let Some(spec) = self.available.get_mut(&u.name) {
                spec.version = u.candidate_version.clone();
                spec.available_update = None;
            }
        }
        upgrades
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
        available_update: None,
        essential: false,
    }
}

fn pkg_essential(
    name: &str,
    version: &str,
    size_kb: u32,
    section: &str,
    description: &str,
    deps: &[&str],
) -> PackageSpec {
    let mut spec = pkg(name, version, size_kb, section, description, deps, false);
    spec.essential = true;
    spec
}

fn pkg_updatable(
    name: &str,
    version: &str,
    candidate: &str,
    size_kb: u32,
    section: &str,
    description: &str,
    deps: &[&str],
) -> PackageSpec {
    let mut spec = pkg(name, version, size_kb, section, description, deps, false);
    spec.available_update = Some(candidate.to_string());
    spec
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
        pkg_essential(
            "coreutils",
            "9.5-1",
            2840,
            "base",
            "GNU core utilities (ls, cp, mv, cat, chmod)",
            &[],
        ),
        pkg_essential(
            "bash",
            "5.2.21-2",
            1420,
            "shells",
            "GNU Bourne Again SHell",
            &["coreutils"],
        ),
        // Shared libraries and runtime components
        pkg_updatable(
            "openssl",
            "3.3.1-1",
            "3.3.1-2",
            2180,
            "libs",
            "Secure Sockets Layer toolkit - cryptographic library",
            &[],
        ),
        pkg(
            "ca-certificates",
            "20240203-1",
            160,
            "libs",
            "Common CA root certificates for TLS verification",
            &["openssl"],
            false,
        ),
        pkg(
            "pcre2",
            "10.43-1",
            640,
            "libs",
            "Perl-compatible regular expression library",
            &[],
            false,
        ),
        pkg(
            "libpq",
            "16.3-1",
            420,
            "libs",
            "PostgreSQL C client library",
            &["openssl"],
            false,
        ),
        pkg(
            "containerd",
            "1.7.19-1",
            19400,
            "libs",
            "Industry-standard container runtime daemon",
            &[],
            false,
        ),
        pkg(
            "iptables",
            "1.8.10-1",
            580,
            "net",
            "Administration tools for packet filtering and NAT",
            &[],
            false,
        ),
        pkg(
            "libpcap",
            "1.10.4-1",
            310,
            "libs",
            "System interface for user-level packet capture",
            &[],
            false,
        ),
        pkg(
            "libffi",
            "3.4.6-1",
            95,
            "libs",
            "Foreign Function Interface runtime library",
            &[],
            false,
        ),
        pkg(
            "ncurses",
            "6.5-1",
            1140,
            "libs",
            "Terminal handling library for full-screen TUIs",
            &[],
            false,
        ),
        pkg(
            "libevent",
            "2.1.12-4",
            410,
            "libs",
            "Asynchronous event notification library",
            &[],
            false,
        ),
        // Core tools and applications
        pkg(
            "zsh",
            "5.9-4",
            1980,
            "shells",
            "Shell with interactive completion features",
            &["ncurses"],
            false,
        ),
        pkg(
            "grep",
            "3.11-4",
            460,
            "utils",
            "GNU grep pattern matching utilities",
            &["pcre2"],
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
            &["openssl"],
            false,
        ),
        pkg_updatable(
            "curl",
            "8.7.1-2",
            "8.8.0-1",
            520,
            "web",
            "Command line tool for transferring data with URL syntax",
            &["openssl", "ca-certificates"],
        ),
        pkg(
            "wget",
            "1.24.5-1",
            780,
            "web",
            "Retrieves files from the web",
            &["openssl", "ca-certificates"],
            false,
        ),
        pkg_updatable(
            "nginx",
            "1.26.1-1",
            "1.26.2-1",
            2150,
            "httpd",
            "High-performance HTTP server and reverse proxy",
            &["openssl", "pcre2"],
        ),
        pkg(
            "git",
            "2.45.2-1",
            6420,
            "vcs",
            "Fast, scalable, distributed revision control system",
            &["curl", "openssl"],
            false,
        ),
        pkg(
            py_name,
            "3.12.4-1",
            14200,
            "lang",
            "Interactive high-level object-oriented language",
            &["libffi", "openssl"],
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
            &["ncurses"],
            false,
        ),
        pkg(
            "btop",
            "1.3.2-1",
            890,
            "admin",
            "Modern resource monitor showing CPU, memory, and network",
            &["ncurses"],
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
            &["iptables"],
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
            &["libpq", "openssl"],
            false,
        ),
        pkg(
            "docker",
            "27.0.3-1",
            34200,
            "admin",
            "Linux container runtime engine",
            &["containerd", "iptables"],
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
            &["libevent", "ncurses"],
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
            &["libpcap"],
            false,
        ),
        pkg(
            "wireshark-cli-sim",
            "4.2.5-sim",
            6400,
            "security",
            "Simulated terminal packet analysis lab tool",
            &["libpcap"],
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
