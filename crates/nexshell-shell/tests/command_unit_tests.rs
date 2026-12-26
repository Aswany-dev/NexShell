use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use chrono::{Datelike, NaiveDate, Utc};
use nexshell_distro::DistroId;
use nexshell_shell::registry::{
    all_command_specs, all_invocable_names, command_counts, find_command_spec,
};
use nexshell_shell::ShellSession;

fn extract_dispatched_names() -> BTreeSet<String> {
    let mod_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands/mod.rs");
    let src = fs::read_to_string(mod_path).expect("read commands/mod.rs");
    let match_block = src
        .split("match name {")
        .nth(1)
        .expect("find match name block")
        .split("other =>")
        .next()
        .expect("find fallback arm");

    let mut names = BTreeSet::new();
    for line in match_block.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        let lhs = trimmed.split("=>").next().unwrap_or("");
        for part in lhs.split('|') {
            let p = part.trim();
            if p.starts_with('"') && p.ends_with('"') && p.len() >= 2 {
                names.insert(p[1..p.len() - 1].to_string());
            }
        }
    }
    names
}

#[test]
fn registry_matches_dispatcher_bijectively_with_no_duplicates() {
    let dispatched = extract_dispatched_names();
    let invocable = all_invocable_names();
    let invocable_set: BTreeSet<String> = invocable.iter().map(|s| (*s).to_string()).collect();

    assert_eq!(
        invocable.len(),
        invocable_set.len(),
        "duplicate names found in command registry"
    );
    let missing_in_registry: Vec<_> = dispatched.difference(&invocable_set).collect();
    let extra_in_registry: Vec<_> = invocable_set.difference(&dispatched).collect();
    assert!(
        missing_in_registry.is_empty() && extra_in_registry.is_empty(),
        "registry drift! missing={:?} extra={:?}",
        missing_in_registry,
        extra_in_registry
    );

    let counts = command_counts();
    assert_eq!(counts.canonical + counts.aliases, counts.total_invocable);
    assert_eq!(
        counts.implemented + counts.partial + counts.simulated,
        counts.canonical
    );

    for spec in all_command_specs() {
        assert!(!spec.name.is_empty());
        assert!(!spec.summary.is_empty(), "{} missing summary", spec.name);
        assert!(!spec.syntax.is_empty(), "{} missing syntax", spec.name);
        assert!(!spec.examples.is_empty(), "{} missing examples", spec.name);
        assert!(
            !spec.status_note.is_empty(),
            "{} missing status_note",
            spec.name
        );
        assert_eq!(find_command_spec(spec.name).unwrap().name, spec.name);
        for alias in spec.aliases {
            assert_eq!(find_command_spec(alias).unwrap().name, spec.name);
        }
    }
}

#[test]
fn every_registered_command_and_alias_is_invocable() {
    for name in all_invocable_names() {
        let distro = match name {
            "pacman" | "yay" => DistroId::Arch,
            "dnf" => DistroId::Fedora,
            _ => DistroId::Ubuntu,
        };
        let mut s = ShellSession::new(distro);
        let cmd = if name == "[" {
            "[ -d /etc ]".to_string()
        } else if name == "." {
            ". ~/scripts/hello.sh".to_string()
        } else {
            name.to_string()
        };
        let res = s.execute(&cmd);
        assert_ne!(
            res.exit_code, 127,
            "command `{}` returned 127 (not found): stderr={}",
            name, res.stderr
        );
    }
}

#[test]
fn unit_navigation_commands() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("pwd").stdout, "/home/learner\n");
    assert_eq!(s.execute("cd /var/log").exit_code, 0);
    assert_eq!(s.execute("pwd").stdout, "/var/log\n");
    assert_eq!(s.execute("cd -").stdout, "/home/learner\n");
    assert_eq!(s.execute("cd /nonexistent_dir").exit_code, 1);

    let ls_la = s.execute("ls -la -h -S -r");
    assert_eq!(ls_la.exit_code, 0);
    assert!(ls_la.stdout.contains("total "));
    assert!(ls_la.stdout.contains(".hidden_note"));
    assert_eq!(s.execute("ls -Z").exit_code, 2);
    assert_eq!(s.execute("ls -1 /etc").exit_code, 0);

    let tree = s.execute("tree -a -L 1 ~");
    assert_eq!(tree.exit_code, 0);
    assert!(tree.stdout.contains("directories"));
    assert_eq!(s.execute("realpath ../learner").stdout, "/home/learner\n");
    assert_eq!(s.execute("realpath").exit_code, 1);
    assert_eq!(s.execute("basename /var/log/app.log .log").stdout, "app\n");
    assert_eq!(s.execute("basename").exit_code, 1);
    assert_eq!(
        s.execute("dirname /etc/nginx/nginx.conf").stdout,
        "/etc/nginx\n"
    );
    assert_eq!(s.execute("dirname foo.txt").stdout, ".\n");
    assert_eq!(s.execute("dirname").exit_code, 1);
}

#[test]
fn unit_file_commands() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("mkdir -p work/sub").exit_code, 0);
    assert_eq!(s.execute("mkdir").exit_code, 1);
    assert_eq!(s.execute("mkdir -m 700 work/priv").exit_code, 0);
    assert_eq!(s.execute("touch work/a.txt").exit_code, 0);
    assert_eq!(s.execute("touch").exit_code, 1);
    assert!(s
        .execute("cp -v work/a.txt work/b.txt")
        .stdout
        .contains("->"));
    assert_eq!(s.execute("cp -r work work_copy").exit_code, 0);
    assert_eq!(s.execute("cp only_one").exit_code, 1);
    assert_eq!(s.execute("mv -v work/b.txt work/c.txt").exit_code, 0);
    s.execute("echo original > work/keep.txt");
    s.execute("echo new > work/src.txt");
    assert_eq!(s.execute("mv -n work/src.txt work/keep.txt").exit_code, 0);
    assert_eq!(s.execute("cat work/keep.txt").stdout, "original\n");

    assert_eq!(
        s.execute("ln -s /home/learner/work/a.txt work/link_a")
            .exit_code,
        0
    );
    assert_eq!(
        s.execute("readlink work/link_a").stdout,
        "/home/learner/work/a.txt\n"
    );
    assert_eq!(
        s.execute("readlink -f work/link_a").stdout,
        "/home/learner/work/a.txt\n"
    );
    assert!(s.execute("stat work/a.txt").stdout.contains("Inode:"));
    assert!(s.execute("file work/a.txt").stdout.contains("empty"));
    assert!(s
        .execute("file ~/scripts/hello.sh")
        .stdout
        .contains("shell script"));

    let found = s.execute("find work -type f -name '*.txt'");
    assert!(found.stdout.contains("work/a.txt"));
    assert!(s.execute("find work -empty").stdout.contains("work/a.txt"));
    assert_eq!(s.execute("find /nope").exit_code, 1);

    assert_eq!(
        s.execute("mkdir work/empty_d && rmdir work/empty_d")
            .exit_code,
        0
    );
    assert_eq!(s.execute("rmdir work").exit_code, 1);
    assert!(s.execute("rm -v work/c.txt").stdout.contains("removed"));
    assert_eq!(s.execute("rm -rf work_copy work").exit_code, 0);
    assert_eq!(s.execute("rm -rf").exit_code, 0);
    assert_eq!(s.execute("rm").exit_code, 1);
}

#[test]
fn unit_text_commands_and_aliases() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("echo -n hi").stdout, "hi");
    assert_eq!(s.execute("echo -e 'a\\tb'").stdout, "a\tb\n");
    assert_eq!(s.execute("printf '%s=%d\\n' score 42").stdout, "score=42\n");

    s.execute("printf 'alpha\\n\\nbeta\\ngamma\\nalpha\\n' > t.txt");
    assert!(s.execute("cat -n t.txt").stdout.contains("1\talpha"));
    assert!(s.execute("cat -b t.txt").stdout.contains("2\tbeta"));
    assert!(s.execute("cat -E t.txt").stdout.contains("alpha$"));
    assert_eq!(s.execute("head -n 2 t.txt").stdout, "alpha\n\n");
    assert_eq!(s.execute("head -c 5 t.txt").stdout, "alpha");
    assert_eq!(s.execute("tail -n 1 t.txt").stdout, "alpha\n");
    assert_eq!(s.execute("wc -l t.txt").stdout.trim(), "5 t.txt");
    assert_eq!(s.execute("wc -w t.txt").stdout.trim(), "4 t.txt");

    assert_eq!(s.execute("grep -c alpha t.txt").stdout, "2\n");
    assert_eq!(s.execute("egrep -w 'beta|gamma' t.txt").exit_code, 0);
    assert_eq!(s.execute("grep -l alpha t.txt").stdout, "t.txt\n");
    assert_eq!(s.execute("grep -v alpha t.txt").exit_code, 0);
    assert_eq!(s.execute("grep -o bet t.txt").stdout, "bet\n");
    assert_eq!(s.execute("grep").exit_code, 2);

    assert_eq!(
        s.execute("sort -u t.txt | tr -d '\\n'").stdout,
        "alphabetagamma"
    );
    assert_eq!(
        s.execute("printf '10\\n2\\n1\\n' | sort -n | head -n 1")
            .stdout,
        "1\n"
    );
    assert_eq!(s.execute("sort t.txt | uniq -d").stdout, "alpha\n");
    assert_eq!(s.execute("echo '1:2:3' | cut -d: -f1,3").stdout, "1:3\n");
    assert_eq!(s.execute("echo 'abcdef' | cut -c 2-4").stdout, "bcd\n");
    assert_eq!(s.execute("echo 'a   b' | tr -s ' '").stdout, "a b\n");

    s.execute("printf 'one\\ntwo\\n' > d1.txt && printf 'one\\nthree\\n' > d2.txt");
    assert_eq!(s.execute("diff -q d1.txt d2.txt").exit_code, 1);
    assert!(s
        .execute("diff -u d1.txt d2.txt")
        .stdout
        .contains("--- d1.txt"));
    assert_eq!(s.execute("diff d1.txt d1.txt").exit_code, 0);

    assert_eq!(s.execute("echo hello | tee tee.txt").stdout, "hello\n");
    assert_eq!(
        s.execute("echo world | tee -a tee.txt > /dev/null")
            .exit_code,
        0
    );
    assert_eq!(s.execute("cat tee.txt").stdout, "hello\nworld\n");

    assert_eq!(
        s.execute("printf 'x\\ny\\n' | xargs -I {} echo [{}]")
            .stdout,
        "[x]\n[y]\n"
    );
    assert_eq!(s.execute("sed -n '2p' d1.txt").stdout, "two\n");
    assert_eq!(s.execute("sed -i 's/two/TWO/' d1.txt").exit_code, 0);
    assert_eq!(s.execute("cat d1.txt").stdout, "one\nTWO\n");
    assert_eq!(
        s.execute("printf '10\\n20\\n' | gawk '{s+=$1} END {print s}'")
            .stdout,
        "30\n"
    );
}

#[test]
fn unit_permissions_and_identity_commands() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    s.execute("touch perm.txt");
    assert_eq!(s.execute("chmod 640 perm.txt").exit_code, 0);
    assert_eq!(
        s.vfs
            .stat("/", "/home/learner/perm.txt")
            .unwrap()
            .meta
            .mode
            .bits(),
        0o640
    );
    assert_eq!(
        s.execute("sudo chown www-data:www-data perm.txt").exit_code,
        0
    );
    assert_eq!(s.execute("sudo chgrp dev perm.txt").exit_code, 0);
    let st = s.vfs.stat("/", "/home/learner/perm.txt").unwrap();
    assert_eq!(st.meta.owner, "www-data");
    assert_eq!(st.meta.group, "dev");

    assert_eq!(s.execute("umask").stdout, "0022\n");
    assert_eq!(s.execute("umask 027").exit_code, 0);
    assert_eq!(s.execute("umask").stdout, "0027\n");
    assert!(s.execute("id").stdout.contains("uid=1000(learner)"));
    assert!(s.execute("id root").stdout.contains("uid=0(root)"));
    assert!(s.execute("groups").stdout.contains("sudo"));
    assert_eq!(s.execute("whoami").stdout, "learner\n");
    assert_eq!(s.execute("su root").exit_code, 0);
    assert_eq!(s.execute("whoami").stdout, "root\n");
    assert_eq!(s.execute("exit").stdout, "logout\n");
    assert_eq!(s.execute("whoami").stdout, "learner\n");
}

#[test]
fn unit_system_builtins_and_cal_regression() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("hostname").stdout, "ubuntu-sim\n");
    assert_eq!(s.execute("hostname -I").stdout.trim(), "10.10.0.2");
    assert!(s.execute("uname -a").stdout.contains("NexShell Simulated"));
    assert!(s.execute("date +%Y").stdout.trim().len() == 4);
    assert!(s.execute("uptime").stdout.contains("load average"));

    // Regression test: cal computes exact real UTC month alignment and last day
    let now = Utc::now().date_naive();
    let first = NaiveDate::from_ymd_opt(now.year(), now.month(), 1).unwrap();
    let next = if now.month() == 12 {
        NaiveDate::from_ymd_opt(now.year() + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(now.year(), now.month() + 1, 1).unwrap()
    };
    let expected_days = (next - first).num_days() as u32;
    let cal_out = s.execute("cal").stdout;
    assert!(cal_out.contains(&first.format("%B %Y").to_string()));
    assert!(cal_out.contains(&format!("{}", expected_days)));
    if expected_days < 31 {
        assert!(!cal_out.contains("31"));
    }

    assert_eq!(s.execute("printenv USER").stdout, "learner\n");
    assert_eq!(s.execute("export FOO=bar").exit_code, 0);
    assert_eq!(s.execute("env FOO").stdout, "bar\n");
    assert_eq!(s.execute("unset FOO").exit_code, 0);
    assert_eq!(s.execute("env FOO").exit_code, 1);

    assert_eq!(s.execute("alias greet='echo hi'").exit_code, 0);
    assert_eq!(s.execute("greet").stdout, "hi\n");
    assert_eq!(s.execute("unalias greet").exit_code, 0);
    assert_eq!(s.execute("greet").exit_code, 127);

    assert!(s.execute("history").stdout.contains("hostname"));
    assert_eq!(s.execute("history -c").exit_code, 0);
    assert!(s.execute("clear").cleared);
    assert_eq!(s.execute("which grep").stdout, "/usr/bin/grep\n");
    assert_eq!(s.execute("which nonexistent_xyz").exit_code, 1);
    assert!(s.execute("type cd").stdout.contains("shell builtin"));
    assert!(s.execute("type ll").stdout.contains("aliased"));
    assert!(s.execute("help").stdout.contains("canonical commands"));
    assert!(s.execute("man chmod").stdout.contains("STATUS"));
    assert_eq!(s.execute("man nonexistent_xyz").exit_code, 16);
    assert!(s.execute("neofetch").stdout.contains("Ubuntu"));
    assert_eq!(s.execute("true").exit_code, 0);
    assert_eq!(s.execute("false").exit_code, 1);
    assert_eq!(s.execute("exit 7").exit_code, 7);
    assert_eq!(s.execute("sleep 1").exit_code, 0);
    assert_eq!(s.execute("test -d /etc").exit_code, 0);
    assert_eq!(s.execute("[ 5 -gt 3 ]").exit_code, 0);
    assert_eq!(s.execute("seq 1 2 5").stdout, "1\n3\n5\n");
    assert_eq!(s.execute("expr 6 + 7").stdout, "13\n");
    assert_eq!(s.execute("expr 6 / 0").exit_code, 2);
}

#[test]
fn unit_proc_archive_systemd_network_and_pkg_regression() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert!(s.execute("ps -ef").stdout.contains("PPID"));
    assert!(s.execute("kill -l").stdout.contains("SIGKILL"));
    assert_eq!(s.execute("kill 1").exit_code, 1);
    assert_eq!(s.execute("pkill worker").exit_code, 0);
    assert!(s.execute("top").stdout.contains("Tasks:"));
    assert!(s.execute("htop").stdout.contains("Tasks:"));
    assert!(s.execute("free -m").stdout.contains("8000"));
    assert!(s.execute("df -hT").stdout.contains("ext4"));
    assert!(s.execute("du -sh /var/log").stdout.contains("/var/log"));
    assert!(s.execute("lsblk").stdout.contains("sda1"));

    s.execute("echo data > arc.txt && gzip -k arc.txt");
    assert_eq!(s.execute("gunzip -c arc.txt.gz").stdout, "data\n");
    s.execute("tar -czf a.tar.gz arc.txt");
    assert!(s.execute("tar -tzf a.tar.gz").stdout.contains("arc.txt"));
    assert_eq!(s.execute("tar -xzf a.tar.gz -C /tmp").exit_code, 0);

    // Regression: absolute paths in tar -czf strip leading '/' like GNU tar
    s.execute("echo abs-payload > /tmp/abs.txt");
    assert_eq!(
        s.execute("tar -czf /tmp/abs.tar.gz /tmp/abs.txt").exit_code,
        0
    );
    assert_eq!(
        s.execute("tar -tzf /tmp/abs.tar.gz").stdout.trim(),
        "tmp/abs.txt"
    );
    assert_eq!(
        s.execute("tar -xzf /tmp/abs.tar.gz -C /tmp/abs_out")
            .exit_code,
        0
    );
    assert_eq!(
        s.execute("cat /tmp/abs_out/tmp/abs.txt").stdout,
        "abs-payload\n"
    );

    assert!(s
        .execute("systemctl list-units")
        .stdout
        .contains("nginx.service"));
    assert_eq!(s.execute("systemctl disable nginx").exit_code, 0);
    assert_eq!(s.execute("systemctl enable nginx").exit_code, 0);
    assert!(s.execute("journalctl -p err -n 5").stdout.contains("nginx"));

    assert!(s
        .execute("curl -I http://api.nexshell.local")
        .stdout
        .contains("200 OK"));
    assert_eq!(
        s.execute("wget -q -O /tmp/w.txt http://api.nexshell.local/x")
            .exit_code,
        0
    );
    assert!(s
        .execute("ssh admin@web-prod.local")
        .stdout
        .contains("Simulated SSH"));
    assert!(s
        .execute("ping -c 2 web-prod.local")
        .stdout
        .contains("2 packets transmitted"));
    assert!(s.execute("ip route").stdout.contains("default via"));
    assert!(s.execute("ifconfig").stdout.contains("eth0"));
    assert!(s.execute("ss -tuln").stdout.contains("LISTEN"));
    assert!(s.execute("netstat -tuln").stdout.contains("LISTEN"));
    assert!(s.execute("dig web-prod.local").stdout.contains("10.10.0.5"));
    assert!(s
        .execute("nslookup db-internal.local")
        .stdout
        .contains("10.10.0.10"));
    assert!(s.execute("nmap 10.10.0.5").stdout.contains("open"));

    assert_eq!(s.execute("apt update").exit_code, 0);
    assert_eq!(s.execute("apt-get install -y tree").exit_code, 0);
    assert!(s.execute("dpkg -l").stdout.contains("tree"));
    assert_eq!(s.execute("apt remove tree").exit_code, 0);

    // Regression: pacman -S paru must reject AUR package WITHOUT adding it to installed DB
    let mut arch = ShellSession::new(DistroId::Arch);
    assert_eq!(arch.execute("pacman -S paru").exit_code, 1);
    assert!(
        !arch.packages.is_installed("paru"),
        "AUR package paru must NOT be installed by pacman!"
    );
    assert!(!arch.execute("pacman -Q").stdout.contains("paru"));
}
