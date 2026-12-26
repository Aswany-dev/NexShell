use serde::{Deserialize, Serialize};

/// Supported simulated Linux distribution identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DistroId {
    Ubuntu,
    Kali,
    Arch,
    Debian,
    Fedora,
}

impl DistroId {
    pub fn as_str(self) -> &'static str {
        match self {
            DistroId::Ubuntu => "ubuntu",
            DistroId::Kali => "kali",
            DistroId::Arch => "arch",
            DistroId::Debian => "debian",
            DistroId::Fedora => "fedora",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "ubuntu" => Some(DistroId::Ubuntu),
            "kali" | "kalilinux" => Some(DistroId::Kali),
            "arch" | "archlinux" => Some(DistroId::Arch),
            "debian" => Some(DistroId::Debian),
            "fedora" => Some(DistroId::Fedora),
            _ => None,
        }
    }

    pub fn all() -> &'static [DistroId] {
        &[
            DistroId::Ubuntu,
            DistroId::Kali,
            DistroId::Arch,
            DistroId::Debian,
            DistroId::Fedora,
        ]
    }
}

/// Complete profile metadata and visual identity for a simulated Linux distribution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistroProfile {
    pub id: DistroId,
    pub name: String,
    pub version: String,
    pub codename: String,
    pub tagline: String,
    pub default_user: String,
    pub hostname: String,
    pub shell_name: String,
    pub package_manager: String,
    pub supported_pkg_tools: Vec<String>,
    pub pkg_quick_ref: Vec<String>,
    pub accent_color: String,
    pub secondary_color: String,
    pub theme_id: String,
    pub prompt_style: String,
    pub os_release: String,
    pub motd: String,
    pub ascii_art: String,
    pub simulation_notice: String,
    pub tutorial_lesson_ids: Vec<String>,
    pub kernel_release: String,
    #[serde(default)]
    pub repositories: Vec<String>,
    #[serde(default)]
    pub config_files: Vec<String>,
    #[serde(default)]
    pub default_directories: Vec<String>,
    #[serde(default)]
    pub available_tools: Vec<String>,
    #[serde(default)]
    pub recommended_scenario_ids: Vec<String>,
}

impl DistroProfile {
    /// Renders an ANSI-colored prompt string matching the distribution's authentic style.
    pub fn render_prompt(&self, user: &str, cwd: &str) -> String {
        let home = if user == "root" {
            "/root".to_string()
        } else {
            format!("/home/{}", user)
        };
        let display_cwd = if cwd == home {
            "~".to_string()
        } else if let Some(rest) = cwd.strip_prefix(&format!("{}/", home)) {
            format!("~/{}", rest)
        } else {
            cwd.to_string()
        };
        let sigil = if user == "root" { "#" } else { "$" };

        match self.id {
            DistroId::Ubuntu => format!(
                "\x1b[1;32m{}@{}\x1b[0m:\x1b[1;34m{}\x1b[0m{} ",
                user, self.hostname, display_cwd, sigil
            ),
            DistroId::Kali => {
                let color = if user == "root" { "31" } else { "34" };
                format!(
                    "\x1b[1;{}m┌──(\x1b[1;36m{}㉿{}\x1b[1;{}m)-[\x1b[0;37m{}\x1b[1;{}m]\n└─\x1b[1;36m{}\x1b[0m ",
                    color, user, self.hostname, color, display_cwd, color, sigil
                )
            }
            DistroId::Arch => format!(
                "\x1b[1;36m[{}@{} \x1b[1;37m{}\x1b[1;36m]{}\x1b[0m ",
                user,
                self.hostname,
                if display_cwd == "/" {
                    "/"
                } else if display_cwd == "~" {
                    "~"
                } else {
                    display_cwd.rsplit('/').next().unwrap_or(&display_cwd)
                },
                sigil
            ),
            DistroId::Debian => format!(
                "\x1b[1;35m{}@{}\x1b[0m:\x1b[1;34m{}\x1b[0m{} ",
                user, self.hostname, display_cwd, sigil
            ),
            DistroId::Fedora => format!(
                "\x1b[1;34m[{}@{} \x1b[1;37m{}\x1b[1;34m]{}\x1b[0m ",
                user,
                self.hostname,
                if display_cwd == "/" {
                    "/"
                } else if display_cwd == "~" {
                    "~"
                } else {
                    display_cwd.rsplit('/').next().unwrap_or(&display_cwd)
                },
                sigil
            ),
        }
    }

    pub fn home_dir(&self, user: &str) -> String {
        if user == "root" {
            "/root".to_string()
        } else {
            format!("/home/{}", user)
        }
    }
}

pub fn all_profiles() -> Vec<DistroProfile> {
    DistroId::all().iter().map(|id| get_profile(*id)).collect()
}

pub fn get_profile(id: DistroId) -> DistroProfile {
    let notice = "Simulated Linux environment powered by NexShell — no real kernel, VM, or host shell commands run here.".to_string();
    match id {
        DistroId::Ubuntu => DistroProfile {
            id,
            name: "Ubuntu".to_string(),
            version: "24.04.2 LTS".to_string(),
            codename: "noble".to_string(),
            tagline: "Beginner-friendly LTS desktop & cloud standard with apt/dpkg.".to_string(),
            default_user: "learner".to_string(),
            hostname: "ubuntu-sim".to_string(),
            shell_name: "bash".to_string(),
            package_manager: "apt".to_string(),
            supported_pkg_tools: vec!["apt".into(), "apt-get".into(), "dpkg".into()],
            pkg_quick_ref: vec![
                "sudo apt update".into(),
                "sudo apt install htop".into(),
                "apt search json".into(),
                "dpkg -l".into(),
            ],
            accent_color: "#e95420".to_string(),
            secondary_color: "#77216f".to_string(),
            theme_id: "ubuntu-yaru".to_string(),
            prompt_style: "learner@ubuntu-sim:~$".to_string(),
            kernel_release: "6.8.0-51-generic".to_string(),
            os_release: "PRETTY_NAME=\"Ubuntu 24.04.2 LTS (Simulated)\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nVERSION=\"24.04.2 LTS (Noble Numbat)\"\nID=ubuntu\nID_LIKE=debian\nHOME_URL=\"https://github.com/Aswany-dev/NexShell\"\n".to_string(),
            motd: "Welcome to Ubuntu 24.04.2 LTS (NexShell Simulated Environment)\nType 'help' for available commands or open the Academy to start Level 1.\n".to_string(),
            ascii_art: "        _\n    ---(_)\n_/  ---  \\\n(_) |   |\n  \\  --- _/\n    ---(_)".to_string(),
            simulation_notice: notice,
            tutorial_lesson_ids: vec!["l1-intro".into(), "l1-nav".into(), "l5-packages".into()],
            repositories: vec![
                "archive.ubuntu.com noble main/restricted/universe".into(),
                "security.ubuntu.com noble-security".into(),
            ],
            config_files: vec![
                "/etc/apt/sources.list".into(),
                "/etc/apt/apt.conf.d/20auto-upgrades".into(),
                "/etc/ufw/ufw.conf".into(),
            ],
            default_directories: vec![
                "/var/snap".into(),
                "/etc/apt/sources.list.d".into(),
                "/etc/apt/apt.conf.d".into(),
                "/etc/ufw".into(),
                "/srv/www".into(),
            ],
            available_tools: vec![
                "apt".into(), "apt-get".into(), "dpkg".into(), "bash".into(), "systemctl".into(), "ufw".into(),
            ],
            recommended_scenario_ids: vec![
                "ch-fix-script-perms".into(), "ch-disk-space".into(), "ch-service-troubleshoot".into(),
            ],
        },
        DistroId::Kali => DistroProfile {
            id,
            name: "Kali Linux".to_string(),
            version: "2026.1".to_string(),
            codename: "kali-rolling".to_string(),
            tagline: "Security research aesthetic with two-line prompt & lab-only network tools.".to_string(),
            default_user: "kali".to_string(),
            hostname: "kali-sim".to_string(),
            shell_name: "zsh".to_string(),
            package_manager: "apt".to_string(),
            supported_pkg_tools: vec!["apt".into(), "apt-get".into(), "dpkg".into()],
            pkg_quick_ref: vec![
                "sudo apt update".into(),
                "apt list --installed".into(),
                "nmap 10.10.0.5  (lab target only)".into(),
                "grep 'Failed password' /var/log/auth.log".into(),
            ],
            accent_color: "#2777ff".to_string(),
            secondary_color: "#00d4ff".to_string(),
            theme_id: "kali-tactical".to_string(),
            prompt_style: "┌──(kali㉿kali-sim)-[~]\n└─$".to_string(),
            kernel_release: "6.11.2-amd64".to_string(),
            os_release: "PRETTY_NAME=\"Kali GNU/Linux Rolling 2026.1 (Simulated)\"\nNAME=\"Kali GNU/Linux\"\nVERSION_ID=\"2026.1\"\nID=kali\nID_LIKE=debian\n".to_string(),
            motd: "Kali Linux 2026.1 Rolling (NexShell Safe Security Lab)\nAll network tools run strictly against local simulated lab fixtures.\n".to_string(),
            ascii_art: "  ,----..\n /   /   \\\n|   :     :\n.   |  ;  /\n \\   \\  -'\n  `----'".to_string(),
            simulation_notice: notice,
            tutorial_lesson_ids: vec!["l5-network".into(), "l6-auth-forensics".into()],
            repositories: vec!["http.kali.org kali-rolling main/contrib/non-free".into()],
            config_files: vec![
                "/etc/apt/sources.list".into(),
                "/etc/kali-tools.conf".into(),
                "/etc/ssh/sshd_config".into(),
            ],
            default_directories: vec![
                "/usr/share/wordlists".into(),
                "/opt/tools".into(),
                "/etc/apt/sources.list.d".into(),
            ],
            available_tools: vec![
                "apt".into(), "dpkg".into(), "zsh".into(), "nmap".into(), "ss".into(), "dig".into(), "curl".into(),
            ],
            recommended_scenario_ids: vec![
                "ch-network-troubleshoot".into(), "ch-log-investigation".into(), "ch-user-permissions".into(),
            ],
        },
        DistroId::Arch => DistroProfile {
            id,
            name: "Arch Linux".to_string(),
            version: "Rolling".to_string(),
            codename: "rolling".to_string(),
            tagline: "Minimalist rolling-release environment powered by pacman & yay (AUR).".to_string(),
            default_user: "archuser".to_string(),
            hostname: "arch-sim".to_string(),
            shell_name: "bash".to_string(),
            package_manager: "pacman".to_string(),
            supported_pkg_tools: vec!["pacman".into(), "yay".into()],
            pkg_quick_ref: vec![
                "sudo pacman -Sy".into(),
                "sudo pacman -S htop".into(),
                "pacman -Q".into(),
                "yay -Ss paru".into(),
            ],
            accent_color: "#1793d1".to_string(),
            secondary_color: "#88c0d0".to_string(),
            theme_id: "arch-nord".to_string(),
            prompt_style: "[archuser@arch-sim ~]$".to_string(),
            kernel_release: "6.12.4-arch1-1".to_string(),
            os_release: "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux (Simulated)\"\nID=arch\nBUILD_ID=rolling\n".to_string(),
            motd: "Arch Linux Rolling (NexShell Simulated Environment)\nKeep it simple. Use 'pacman' or 'yay' to manage simulated packages.\n".to_string(),
            ascii_art: "      /\\\n     /  \\\n    /\\   \\\n   /      \\\n  /   ,,   \\\n /   |  |  -\\\n/_-''    ''-_\\".to_string(),
            simulation_notice: notice,
            tutorial_lesson_ids: vec!["l4-pipes".into(), "l5-packages".into()],
            repositories: vec!["core".into(), "extra".into(), "multilib".into(), "AUR (via yay)".into()],
            config_files: vec![
                "/etc/pacman.conf".into(),
                "/etc/pacman.d/mirrorlist".into(),
                "/etc/locale.conf".into(),
            ],
            default_directories: vec![
                "/etc/pacman.d".into(),
                "/var/cache/pacman/pkg".into(),
                "/opt/aur".into(),
            ],
            available_tools: vec![
                "pacman".into(), "yay".into(), "bash".into(), "systemctl".into(), "journalctl".into(),
            ],
            recommended_scenario_ids: vec![
                "ch-runaway-process".into(), "ch-bash-log-rotator".into(), "ch-service-troubleshoot".into(),
            ],
        },
        DistroId::Debian => DistroProfile {
            id,
            name: "Debian".to_string(),
            version: "13".to_string(),
            codename: "trixie".to_string(),
            tagline: "Rock-solid universal server base ideal for sysadmin & scripting practice.".to_string(),
            default_user: "debian".to_string(),
            hostname: "debian-sim".to_string(),
            shell_name: "bash".to_string(),
            package_manager: "apt".to_string(),
            supported_pkg_tools: vec!["apt".into(), "apt-get".into(), "dpkg".into()],
            pkg_quick_ref: vec![
                "sudo apt-get update".into(),
                "sudo apt-get install tree".into(),
                "dpkg -s coreutils".into(),
                "systemctl list-units".into(),
            ],
            accent_color: "#d70a53".to_string(),
            secondary_color: "#a80030".to_string(),
            theme_id: "nexshell-dark".to_string(),
            prompt_style: "debian@debian-sim:~$".to_string(),
            kernel_release: "6.12.6-amd64".to_string(),
            os_release: "PRETTY_NAME=\"Debian GNU/Linux 13 (trixie) (Simulated)\"\nNAME=\"Debian GNU/Linux\"\nVERSION_ID=\"13\"\nVERSION=\"13 (trixie)\"\nID=debian\n".to_string(),
            motd: "Debian GNU/Linux 13 (trixie) — NexShell Simulated Server Environment\nStable, minimal, and predictable for mastering administration.\n".to_string(),
            ascii_art: "   _____\n ,'  _  `.\n/  .' \\   \\\n|  |  _\\  |\n\\  `._   /\n `.___,-'".to_string(),
            simulation_notice: notice,
            tutorial_lesson_ids: vec!["l3-services".into(), "l6-disk-backup".into()],
            repositories: vec![
                "deb.debian.org trixie main/contrib/non-free-firmware".into(),
                "security.debian.org trixie-security".into(),
            ],
            config_files: vec![
                "/etc/apt/sources.list".into(),
                "/etc/debian_version".into(),
                "/etc/apt/preferences.d/stable.pref".into(),
            ],
            default_directories: vec![
                "/etc/apt/sources.list.d".into(),
                "/etc/apt/preferences.d".into(),
                "/srv/www".into(),
            ],
            available_tools: vec![
                "apt".into(), "apt-get".into(), "dpkg".into(), "bash".into(), "systemctl".into(), "cron".into(),
            ],
            recommended_scenario_ids: vec![
                "ch-service-troubleshoot".into(), "ch-disk-space".into(), "ch-user-permissions".into(),
            ],
        },
        DistroId::Fedora => DistroProfile {
            id,
            name: "Fedora".to_string(),
            version: "42".to_string(),
            codename: "workstation".to_string(),
            tagline: "Modern RPM workstation showcasing dnf package management & systemd.".to_string(),
            default_user: "fedora".to_string(),
            hostname: "fedora-sim".to_string(),
            shell_name: "bash".to_string(),
            package_manager: "dnf".to_string(),
            supported_pkg_tools: vec!["dnf".into()],
            pkg_quick_ref: vec![
                "sudo dnf check-update".into(),
                "sudo dnf install btop".into(),
                "dnf search ripgrep".into(),
                "dnf list installed".into(),
            ],
            accent_color: "#51a2da".to_string(),
            secondary_color: "#294172".to_string(),
            theme_id: "arch-nord".to_string(),
            prompt_style: "[fedora@fedora-sim ~]$".to_string(),
            kernel_release: "6.12.5-200.fc42.x86_64".to_string(),
            os_release: "NAME=\"Fedora Linux\"\nVERSION=\"42 (Workstation Edition)\"\nID=fedora\nVERSION_ID=42\nPRETTY_NAME=\"Fedora Linux 42 (Simulated)\"\n".to_string(),
            motd: "Fedora Linux 42 Workstation (NexShell Simulated Environment)\nExplore RPM-style workflows with 'dnf' and systemd unit inspection.\n".to_string(),
            ascii_art: "        _____\n       /   __)\\\n       |  /  \\ \\\n    ___|  |__/ /\n   /  _   ____/\n  /  / |  |\n  \\__\\_|__|".to_string(),
            simulation_notice: notice,
            tutorial_lesson_ids: vec!["l5-scripting".into(), "l5-packages".into()],
            repositories: vec!["fedora 42".into(), "fedora-updates 42".into(), "rpmfusion-free".into()],
            config_files: vec![
                "/etc/dnf/dnf.conf".into(),
                "/etc/yum.repos.d/fedora.repo".into(),
                "/etc/redhat-release".into(),
            ],
            default_directories: vec![
                "/etc/yum.repos.d".into(),
                "/var/cache/dnf".into(),
                "/opt/workstation".into(),
            ],
            available_tools: vec![
                "dnf".into(), "bash".into(), "systemctl".into(), "journalctl".into(), "ss".into(),
            ],
            recommended_scenario_ids: vec![
                "ch-bash-log-rotator".into(), "ch-network-troubleshoot".into(), "ch-runaway-process".into(),
            ],
        },
    }
}
