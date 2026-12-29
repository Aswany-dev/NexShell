use nexshell_vfs::{DeviceKind, Mode, ProcKind, UserContext, Vfs};

use crate::profiles::{DistroId, DistroProfile};

/// Constructs a rich, authentic initial virtual Linux filesystem for the given distribution profile.
pub fn build_initial_vfs(profile: &DistroProfile) -> Vfs {
    let mut vfs = Vfs::new(profile.id.as_str(), &profile.name, &profile.hostname);
    let root = UserContext::root();
    let user = &profile.default_user;
    let home = profile.home_dir(user);

    // Core Linux FHS directories
    let dirs: &[(&str, u16)] = &[
        ("/bin", 0o755),
        ("/boot", 0o755),
        ("/dev", 0o755),
        ("/etc", 0o755),
        ("/etc/ssh", 0o755),
        ("/etc/nginx", 0o755),
        ("/etc/nginx/sites-available", 0o755),
        ("/etc/nginx/sites-enabled", 0o755),
        ("/home", 0o755),
        ("/lib", 0o755),
        ("/opt", 0o755),
        ("/opt/apps", 0o755),
        ("/proc", 0o555),
        ("/root", 0o700),
        ("/run", 0o755),
        ("/sbin", 0o755),
        ("/sys", 0o555),
        ("/sys/class/net/eth0", 0o555),
        ("/tmp", 0o1777),
        ("/usr", 0o755),
        ("/usr/bin", 0o755),
        ("/usr/local/bin", 0o755),
        ("/usr/share/doc", 0o755),
        ("/var", 0o755),
        ("/var/cache", 0o755),
        ("/var/log", 0o755),
        ("/var/log/nginx", 0o755),
        ("/var/tmp", 0o1777),
        ("/var/www/html", 0o755),
    ];

    for (path, mode) in dirs {
        let _ = vfs.mkdir_all("/", path, Mode::new(*mode), &root);
    }

    // Virtual devices
    let _ = vfs.create_device("/dev/null", DeviceKind::Null, Mode::new(0o666));
    let _ = vfs.create_device("/dev/zero", DeviceKind::Zero, Mode::new(0o666));
    let _ = vfs.create_device("/dev/random", DeviceKind::Random, Mode::new(0o666));
    let _ = vfs.create_device("/dev/urandom", DeviceKind::Urandom, Mode::new(0o666));
    let _ = vfs.create_device("/dev/tty", DeviceKind::Tty, Mode::new(0o666));

    // Virtual /proc files
    let _ = vfs.create_proc_file("/proc/cpuinfo", ProcKind::CpuInfo);
    let _ = vfs.create_proc_file("/proc/meminfo", ProcKind::MemInfo);
    let _ = vfs.create_proc_file("/proc/uptime", ProcKind::Uptime);
    let _ = vfs.create_proc_file("/proc/version", ProcKind::Version);
    let _ = vfs.create_proc_file("/proc/loadavg", ProcKind::LoadAvg);
    let _ = vfs.create_proc_file("/proc/sys/kernel/ostype", ProcKind::OsType);
    let _ = vfs.create_proc_file("/proc/partitions", ProcKind::Partitions);

    // Virtual /sys files
    let _ = vfs.create_sys_file("/sys/class/net/eth0/operstate", "up\n");
    let _ = vfs.create_sys_file("/sys/class/net/eth0/mtu", "1500\n");

    // Standard /etc files
    let _ = vfs.write_file_as(
        "/etc/os-release",
        profile.os_release.as_bytes(),
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );
    let _ = vfs.write_file_as(
        "/etc/hostname",
        format!("{}\n", profile.hostname).as_bytes(),
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );
    let _ = vfs.write_file_as(
        "/etc/motd",
        profile.motd.as_bytes(),
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );
    let _ = vfs.write_file_as(
        "/etc/hosts",
        format!(
            "127.0.0.1\tlocalhost\n127.0.1.1\t{}\n10.10.0.5\tweb-prod.local\n10.10.0.10\tdb-internal.local\n::1\t\tip6-localhost ip6-loopback\n",
            profile.hostname
        )
        .as_bytes(),
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );
    let _ = vfs.write_file_as(
        "/etc/passwd",
        format!(
            "root:x:0:0:root:/root:/bin/bash\n\
             daemon:x:1:1:daemon:/usr/sbin:/usr/sbin/nologin\n\
             www-data:x:33:33:www-data:/var/www:/usr/sbin/nologin\n\
             sshd:x:108:65534::/run/sshd:/usr/sbin/nologin\n\
             {}:x:1000:1000:{}:/home/{}:/bin/{}\n",
            user, user, user, profile.shell_name
        )
        .as_bytes(),
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );
    let _ = vfs.write_file_as(
        "/etc/group",
        format!(
            "root:x:0:\nsudo:x:27:{}\nwww-data:x:33:{}\ndev:x:1001:{}\n{}:x:1000:\n",
            user, user, user, user
        )
        .as_bytes(),
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );
    let _ = vfs.write_file_as(
        "/etc/shadow",
        b"root:!:20000:0:99999:7:::\n# Simulated shadow file (unreadable by non-root users)\n",
        Mode::new(0o640),
        "root",
        "root",
        0,
        0,
    );
    let _ = vfs.write_file_as(
        "/etc/ssh/sshd_config",
        b"Port 22\nPermitRootLogin no\nPasswordAuthentication yes\nPubkeyAuthentication yes\nMaxAuthTries 4\n",
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );
    let _ = vfs.write_file_as(
        "/etc/nginx/sites-available/default",
        b"server {\n    listen 80 default_server;\n    server_name _;\n    root /var/www/html;\n    index index.html;\n}\n",
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );
    let _ = vfs.create_symlink(
        "/",
        "/etc/nginx/sites-available/default",
        "/etc/nginx/sites-enabled/default",
        &root,
    );

    // Distro-specific package manager configs
    match profile.id {
        DistroId::Ubuntu => {
            let _ = vfs.write_file_as(
                "/etc/apt/sources.list",
                b"deb http://archive.ubuntu.com/ubuntu noble main restricted universe\ndeb http://security.ubuntu.com/ubuntu noble-security main universe\n",
                Mode::new(0o644), "root", "root", 0, 0,
            );
        }
        DistroId::Kali => {
            let _ = vfs.write_file_as(
                "/etc/apt/sources.list",
                b"deb http://http.kali.org/kali kali-rolling main contrib non-free non-free-firmware\n",
                Mode::new(0o644), "root", "root", 0, 0,
            );
        }
        DistroId::Debian => {
            let _ = vfs.write_file_as(
                "/etc/apt/sources.list",
                b"deb http://deb.debian.org/debian trixie main contrib non-free-firmware\ndeb http://security.debian.org/debian-security trixie-security main\n",
                Mode::new(0o644), "root", "root", 0, 0,
            );
        }
        DistroId::Arch => {
            let _ = vfs.write_file_as(
                "/etc/pacman.conf",
                b"[options]\nHoldPkg = pacman glibc\nColor\nParallelDownloads = 5\n\n[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n",
                Mode::new(0o644), "root", "root", 0, 0,
            );
        }
        DistroId::Fedora => {
            let _ = vfs.write_file_as(
                "/etc/dnf/dnf.conf",
                b"[main]\ngpgcheck=True\ninstallonly_limit=3\nclean_requirements_on_remove=True\nfastestmirror=True\n",
                Mode::new(0o644), "root", "root", 0, 0,
            );
        }
    }

    // Populated system logs for text-processing & incident labs
    let _ = vfs.write_file_as(
        "/var/log/syslog",
        format!(
            "Dec 25 09:00:01 {} systemd[1]: Started systemd-journald.service.\n\
             Dec 25 09:00:02 {} systemd[1]: Started ssh.service - OpenBSD Secure Shell server.\n\
             Dec 25 09:00:03 {} systemd[1]: Started cron.service - Regular background program processing daemon.\n\
             Dec 25 09:05:12 {} nginx[412]: Worker process initialized (simulated).\n\
             Dec 25 09:12:44 {} kernel: [    0.000000] NexShell virtual kernel initialized.\n\
             Dec 25 09:18:22 {} CRON[804]: (root) CMD (cd / && run-parts --report /etc/cron.hourly)\n",
            profile.hostname, profile.hostname, profile.hostname, profile.hostname, profile.hostname, profile.hostname
        )
        .as_bytes(),
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );

    let _ = vfs.write_file_as(
        "/var/log/auth.log",
        format!(
            "Dec 25 08:41:02 {h} sshd[901]: Failed password for invalid user admin from 198.51.100.23 port 51204 ssh2\n\
             Dec 25 08:41:05 {h} sshd[901]: Failed password for invalid user admin from 198.51.100.23 port 51206 ssh2\n\
             Dec 25 08:41:08 {h} sshd[901]: Failed password for root from 198.51.100.23 port 51209 ssh2\n\
             Dec 25 08:41:11 {h} sshd[901]: Failed password for root from 198.51.100.23 port 51212 ssh2\n\
             Dec 25 08:42:14 {h} sshd[915]: Failed password for invalid user test from 203.0.113.44 port 44102 ssh2\n\
             Dec 25 08:42:19 {h} sshd[915]: Failed password for invalid user guest from 203.0.113.44 port 44108 ssh2\n\
             Dec 25 08:43:01 {h} sshd[922]: Accepted publickey for {u} from 10.10.0.2 port 55210 ssh2\n\
             Dec 25 08:44:30 {h} sudo: {u} : TTY=pts/0 ; PWD=/home/{u} ; USER=root ; COMMAND=/usr/bin/systemctl status ssh\n\
             Dec 25 08:49:10 {h} sshd[940]: Failed password for root from 198.51.100.23 port 51880 ssh2\n",
            h = profile.hostname,
            u = user
        )
        .as_bytes(),
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );

    let _ = vfs.write_file_as(
        "/var/log/nginx/access.log",
        b"10.10.0.2 - - [25/Dec/2026:09:00:12 +0000] \"GET / HTTP/1.1\" 200 612 \"-\" \"curl/8.7.1\"\n\
          10.10.0.5 - - [25/Dec/2026:09:01:04 +0000] \"GET /api/health HTTP/1.1\" 200 42 \"-\" \"NexProbe/1.0\"\n\
          198.51.100.23 - - [25/Dec/2026:09:02:18 +0000] \"GET /admin HTTP/1.1\" 404 162 \"-\" \"Mozilla/5.0\"\n\
          198.51.100.23 - - [25/Dec/2026:09:02:19 +0000] \"GET /.env HTTP/1.1\" 403 148 \"-\" \"Mozilla/5.0\"\n\
          10.10.0.2 - - [25/Dec/2026:09:03:55 +0000] \"GET /docs HTTP/1.1\" 200 1842 \"-\" \"Mozilla/5.0\"\n\
          203.0.113.44 - - [25/Dec/2026:09:04:11 +0000] \"POST /login HTTP/1.1\" 500 220 \"-\" \"curl/8.7.1\"\n\
          10.10.0.2 - - [25/Dec/2026:09:05:01 +0000] \"GET / HTTP/1.1\" 200 612 \"-\" \"Mozilla/5.0\"\n",
        Mode::new(0o644),
        "www-data",
        "www-data",
        33,
        33,
    );

    let _ = vfs.write_file_as(
        "/var/log/nginx/error.log",
        b"2026/12/25 09:02:19 [error] 412#412: *14 open() \"/var/www/html/.env\" forbidden\n\
          2026/12/25 09:04:11 [crit] 412#412: *21 upstream backend timed out on /login\n",
        Mode::new(0o644),
        "www-data",
        "www-data",
        33,
        33,
    );

    let _ = vfs.write_file_as(
        "/var/www/html/index.html",
        format!(
            "<!doctype html>\n<html><head><title>NexShell — {}</title></head>\n<body><h1>Welcome to nginx on {} (Simulated)</h1></body></html>\n",
            profile.name, profile.hostname
        )
        .as_bytes(),
        Mode::new(0o644),
        "www-data",
        "www-data",
        33,
        33,
    );

    // Populate user home directory
    let _ = vfs.mkdir_all("/", &home, Mode::new(0o755), &root);
    let _ = vfs.chown("/", &home, Some(user), Some(user), false, &root);
    for sub in ["Documents", "Downloads", "projects", "scripts"] {
        let p = format!("{}/{}", home, sub);
        let _ = vfs.mkdir_all("/", &p, Mode::new(0o755), &root);
        let _ = vfs.chown("/", &p, Some(user), Some(user), false, &root);
    }

    let rc_file = if profile.shell_name == "zsh" {
        ".zshrc"
    } else {
        ".bashrc"
    };
    let rc_content = format!(
        "# ~/.{} — {} default shell config (NexShell simulated)\n\
         export EDITOR=nano\n\
         export PAGER=cat\n\
         export PATH=/usr/local/bin:/usr/bin:/bin\n\
         alias ll='ls -la'\n\
         alias la='ls -A'\n",
        rc_file.trim_start_matches('.'),
        profile.name
    );
    let _ = vfs.write_file_as(
        &format!("{}/{}", home, rc_file),
        rc_content.as_bytes(),
        Mode::new(0o644),
        user,
        user,
        1000,
        1000,
    );
    let _ = vfs.write_file_as(
        &format!("{}/.hidden_note", home),
        b"You found a hidden dotfile! In Linux, filenames starting with '.' are hidden unless you pass -a to ls.\n",
        Mode::new(0o644), user, user, 1000, 1000,
    );
    let _ = vfs.write_file_as(
        &format!("{}/README.txt", home),
        format!(
            "Welcome to NexShell ({} {} — Simulated Environment)!\n\n\
             Quick tips:\n\
               ls -la              List all files including hidden dotfiles\n\
               cat /etc/os-release View distribution metadata\n\
               help                Explore supported Linux commands\n\
               man chmod           Read a concise command manual page\n\
               neofetch            Show simulated system info\n\n\
             Everything happens safely inside this virtual filesystem.\n",
            profile.name, profile.version
        )
        .as_bytes(),
        Mode::new(0o644),
        user,
        user,
        1000,
        1000,
    );
    let _ = vfs.write_file_as(
        &format!("{}/Documents/notes.txt", home),
        b"Linux Study Notes:\n1. Everything is a file (even /dev and /proc).\n2. Permissions use r(4) w(2) x(1).\n3. Pipes connect stdout of one command to stdin of the next.\n4. Always test rm paths carefully before using -r!\n",
        Mode::new(0o644), user, user, 1000, 1000,
    );
    let _ = vfs.write_file_as(
        &format!("{}/Documents/servers.csv", home),
        b"host,role,ip,status\nweb-01,frontend,10.10.0.5,running\nweb-02,frontend,10.10.0.6,running\ndb-01,postgres,10.10.0.10,running\nworker-01,queue,10.10.0.15,degraded\ncache-01,redis,10.10.0.20,running\n",
        Mode::new(0o644), user, user, 1000, 1000,
    );
    let _ = vfs.write_file_as(
        &format!("{}/scripts/hello.sh", home),
        b"#!/bin/bash\n# Sample greeting script - try: chmod +x ~/scripts/hello.sh && ~/scripts/hello.sh\necho \"Hello from NexShell, $USER!\"\necho \"Current directory: $(pwd)\"\n",
        Mode::new(0o644), user, user, 1000, 1000,
    );
    let _ = vfs.write_file_as(
        &format!("{}/projects/app.log", home),
        b"2026-12-25 09:00:01 INFO Server listening on port 8080\n\
          2026-12-25 09:01:14 INFO Health check passed\n\
          2026-12-25 09:02:09 WARN Cache miss rate elevated (42%)\n\
          2026-12-25 09:03:33 ERROR Failed to connect to upstream db-01:5432\n\
          2026-12-25 09:03:40 INFO Retrying connection (1/3)\n\
          2026-12-25 09:03:42 INFO Connected to db-01:5432\n\
          2026-12-25 09:05:00 ERROR Timeout reading /etc/app/secret.conf\n",
        Mode::new(0o644),
        user,
        user,
        1000,
        1000,
    );

    // Populate distro-specific default directories
    for dir in &profile.default_directories {
        let _ = vfs.mkdir_all("/", dir, Mode::new(0o755), &root);
    }

    // Populate simulated /usr/bin placeholders for `which` & `ls /usr/bin`
    for cmd in [
        "ls",
        "cd",
        "pwd",
        "mkdir",
        "touch",
        "cp",
        "mv",
        "rm",
        "cat",
        "echo",
        "grep",
        "find",
        "head",
        "tail",
        "wc",
        "sort",
        "uniq",
        "cut",
        "diff",
        "awk",
        "sed",
        "xargs",
        "chmod",
        "chown",
        "ps",
        "kill",
        "nice",
        "renice",
        "traceroute",
        "ufw",
        "docker",
        "df",
        "du",
        "tar",
        "gzip",
        "curl",
        "wget",
        "ssh",
        "ssh-keygen",
        "ssh-copy-id",
        "scp",
        "git",
        "systemctl",
        "journalctl",
        "bash",
        "sh",
        "env",
        "which",
    ] {
        let _ = vfs.write_file_as(
            &format!("/usr/bin/{}", cmd),
            format!("#!/bin/sh\n# NexShell simulated builtin: {}\n", cmd).as_bytes(),
            Mode::new(0o755),
            "root",
            "root",
            0,
            0,
        );
    }

    for tool in &profile.supported_pkg_tools {
        let _ = vfs.write_file_as(
            &format!("/usr/bin/{}", tool),
            format!(
                "#!/bin/sh\n# NexShell simulated {} package tool: {}\n",
                profile.name, tool
            )
            .as_bytes(),
            Mode::new(0o755),
            "root",
            "root",
            0,
            0,
        );
    }

    // Add distro-specific welcome artifacts and configuration files
    match profile.id {
        DistroId::Ubuntu => {
            let _ = vfs.write_file_as(
                "/etc/apt/apt.conf.d/20auto-upgrades",
                b"APT::Periodic::Update-Package-Lists \"1\";\nAPT::Periodic::Unattended-Upgrade \"1\";\n",
                Mode::new(0o644), "root", "root", 0, 0,
            );
            let _ = vfs.write_file_as(
                "/etc/ufw/ufw.conf",
                b"ENABLED=yes\nLOGLEVEL=low\n",
                Mode::new(0o644),
                "root",
                "root",
                0,
                0,
            );
            let _ = vfs.write_file_as(
                "/var/snap/README",
                b"Simulated snap directory placeholder for Ubuntu 24.04 LTS profile.\n",
                Mode::new(0o644),
                "root",
                "root",
                0,
                0,
            );
        }
        DistroId::Kali => {
            let _ = vfs.write_file_as(
                "/etc/kali-tools.conf",
                b"# Kali NexShell Safe Lab Profile\nLAB_ONLY=true\nALLOW_EXTERNAL_SOCKETS=false\n",
                Mode::new(0o644),
                "root",
                "root",
                0,
                0,
            );
            let _ = vfs.write_file_as(
                "/usr/share/wordlists/rockyou-sim.txt",
                b"# Tiny simulated lab wordlist (safe demo entries only)\nadmin\npassword123\nnexshell\nletmein\n",
                Mode::new(0o644), "root", "root", 0, 0,
            );
            let _ = vfs.write_file_as(
                &format!("{}/Documents/lab-targets.txt", home),
                b"Authorized NexShell Simulated Lab Targets:\n10.10.0.5  web-prod.local (HTTP/SSH)\n10.10.0.10 db-internal.local (SSH/PostgreSQL)\n",
                Mode::new(0o644), user, user, 1000, 1000,
            );
        }
        DistroId::Arch => {
            let _ = vfs.write_file_as(
                "/etc/pacman.d/mirrorlist",
                b"## Arch Linux Simulated Mirrorlist\nServer = https://geo.mirror.pkgbuild.com/$repo/os/$arch\n",
                Mode::new(0o644), "root", "root", 0, 0,
            );
            let _ = vfs.write_file_as(
                "/etc/locale.conf",
                b"LANG=en_US.UTF-8\n",
                Mode::new(0o644),
                "root",
                "root",
                0,
                0,
            );
            let _ = vfs.write_file_as(
                &format!("{}/Documents/arch-guide.txt", home),
                b"Arch Linux Quick Sheet:\npacman -Sy      Sync package database\npacman -S pkg   Install package\npacman -R pkg   Remove package\npacman -Q       List installed packages\nyay -Ss term    Search AUR packages\n",
                Mode::new(0o644), user, user, 1000, 1000,
            );
        }
        DistroId::Debian => {
            let _ = vfs.write_file_as(
                "/etc/debian_version",
                b"13.0 (trixie/simulated)\n",
                Mode::new(0o644),
                "root",
                "root",
                0,
                0,
            );
            let _ = vfs.write_file_as(
                "/etc/apt/preferences.d/stable.pref",
                b"Package: *\nPin: release a=stable\nPin-Priority: 500\n",
                Mode::new(0o644),
                "root",
                "root",
                0,
                0,
            );
        }
        DistroId::Fedora => {
            let _ = vfs.write_file_as(
                "/etc/yum.repos.d/fedora.repo",
                b"[fedora]\nname=Fedora 42 - x86_64 (Simulated)\nenabled=1\ngpgcheck=1\n\n[updates]\nname=Fedora 42 - Updates (Simulated)\nenabled=1\n",
                Mode::new(0o644), "root", "root", 0, 0,
            );
            let _ = vfs.write_file_as(
                "/etc/redhat-release",
                b"Fedora release 42 (Simulated Workstation)\n",
                Mode::new(0o644),
                "root",
                "root",
                0,
                0,
            );
            let _ = vfs.write_file_as(
                &format!("{}/Documents/dnf-guide.txt", home),
                b"Fedora DNF Quick Sheet:\ndnf check-update   Check updates\ndnf install pkg    Install package\ndnf remove pkg     Remove package\ndnf search term    Search repos\n",
                Mode::new(0o644), user, user, 1000, 1000,
            );
        }
    }

    // Fix ownership of root's secret note
    let _ = vfs.write_file_as(
        "/root/admin-note.txt",
        b"You elevated to root! Remember: with great power comes careful use of rm and chmod.\n",
        Mode::new(0o600),
        "root",
        "root",
        0,
        0,
    );

    vfs
}
