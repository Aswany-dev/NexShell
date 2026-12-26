use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;

#[test]
fn quoting_variables_and_command_substitution() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("export NAME=\"Nex Shell\"").exit_code, 0);
    assert_eq!(s.execute("echo \"$NAME\"").stdout, "Nex Shell\n");
    assert_eq!(s.execute("echo '$NAME'").stdout, "$NAME\n");
    assert_eq!(s.execute("echo $(whoami)").stdout, "learner\n");
    s.execute("false");
    assert_eq!(s.execute("echo $?").stdout, "1\n");
    assert_eq!(s.execute("true && echo ok || echo no").stdout, "ok\n");
    assert_eq!(
        s.execute("false && echo ok || echo fallback").stdout,
        "fallback\n"
    );
}

#[test]
fn pipes_redirections_and_text_processing() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    s.execute("printf \"b\\na\\nb\\nc\\na\\nb\\n\" > items.txt");
    let res = s.execute("cat items.txt | sort | uniq -c | sort -rn | head -n 1");
    assert_eq!(res.exit_code, 0);
    assert!(res.stdout.contains("3 b"), "got: {}", res.stdout);

    // stderr redirection to /dev/null
    let r2 = s.execute("cat nonexistent_file 2> /dev/null");
    assert_eq!(r2.exit_code, 1);
    assert!(r2.stderr.is_empty());

    // append
    s.execute("echo first > log.txt && echo second >> log.txt");
    assert_eq!(s.execute("wc -l log.txt").stdout.trim(), "2 log.txt");

    // cut, sed, awk, diff, xargs
    assert_eq!(s.execute("echo 'a:b:c' | cut -d: -f2").stdout, "b\n");
    assert_eq!(
        s.execute("echo 'hello world world' | sed 's/world/linux/g'")
            .stdout,
        "hello linux linux\n"
    );
    assert_eq!(
        s.execute("awk -F, 'NR>1 {print $1}' ~/Documents/servers.csv | head -n 2")
            .stdout,
        "web-01\nweb-02\n"
    );
    let diff = s.execute("echo a > f1 && echo b > f2 && diff -u f1 f2");
    assert_eq!(diff.exit_code, 1);
    assert!(diff.stdout.contains("-a") && diff.stdout.contains("+b"));
    assert_eq!(
        s.execute("echo 'one two' | xargs echo prefix").stdout,
        "prefix one two\n"
    );
}

#[test]
fn bash_scripting_and_permissions() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    let blocked = s.execute("~/scripts/hello.sh");
    assert_eq!(blocked.exit_code, 126);
    assert!(blocked.stderr.contains("Permission denied"));

    assert_eq!(s.execute("chmod +x ~/scripts/hello.sh").exit_code, 0);
    let ok = s.execute("~/scripts/hello.sh");
    assert_eq!(ok.exit_code, 0);
    assert!(ok.stdout.contains("Hello from NexShell, learner!"));

    let loop_res = s.execute("for x in alpha beta gamma; do echo item:$x; done");
    assert_eq!(loop_res.stdout, "item:alpha\nitem:beta\nitem:gamma\n");

    let if_res = s.execute("if [ -d ~/Documents ]; then echo exists; else echo missing; fi");
    assert_eq!(if_res.stdout, "exists\n");
}

#[test]
fn real_in_memory_tar_and_gzip_roundtrip() {
    let mut s = ShellSession::new(DistroId::Debian);
    s.execute("mkdir -p work && echo secret-data > work/data.txt");
    assert_eq!(s.execute("tar -czf backup.tar.gz work").exit_code, 0);
    let listed = s.execute("tar -tzf backup.tar.gz");
    assert!(
        listed.stdout.contains("work/data.txt"),
        "listed: {}",
        listed.stdout
    );

    s.execute("rm -rf work");
    assert_eq!(s.execute("test -d work").exit_code, 1);

    assert_eq!(s.execute("tar -xzf backup.tar.gz").exit_code, 0);
    assert_eq!(s.execute("cat work/data.txt").stdout, "secret-data\n");

    s.execute("echo compress-me > single.txt && gzip single.txt");
    assert_eq!(s.execute("test -f single.txt.gz").exit_code, 0);
    assert_eq!(
        s.execute("gunzip single.txt.gz && cat single.txt").stdout,
        "compress-me\n"
    );
}

#[test]
fn processes_systemd_and_distro_package_managers() {
    let mut ubuntu = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(
        ubuntu.execute("systemctl is-active nginx").stdout.trim(),
        "active"
    );
    assert_eq!(ubuntu.execute("systemctl stop nginx").exit_code, 0);
    assert_eq!(
        ubuntu.execute("systemctl is-active nginx").stdout.trim(),
        "inactive"
    );
    assert_eq!(ubuntu.execute("curl http://localhost").exit_code, 7);
    assert_eq!(ubuntu.execute("systemctl start nginx").exit_code, 0);
    assert!(ubuntu
        .execute("curl http://localhost")
        .stdout
        .contains("Welcome to nginx"));
    assert!(ubuntu
        .execute("journalctl -u nginx -n 5")
        .stdout
        .contains("nginx"));

    // Process table + kill
    assert!(ubuntu.execute("ps aux").stdout.contains("worker.py"));
    assert_eq!(ubuntu.execute("kill 1388").exit_code, 0);
    assert!(!ubuntu.execute("ps aux").stdout.contains("worker.py"));

    // Distro package manager enforcement
    assert_eq!(ubuntu.execute("pacman -S htop").exit_code, 127);
    assert_eq!(ubuntu.execute("sudo apt install htop").exit_code, 0);
    assert!(ubuntu
        .execute("dpkg -s htop")
        .stdout
        .contains("install ok installed"));

    let mut arch = ShellSession::new(DistroId::Arch);
    assert_eq!(arch.execute("apt install htop").exit_code, 127);
    assert_eq!(arch.execute("sudo pacman -S htop").exit_code, 0);
    assert!(arch.execute("pacman -Q").stdout.contains("htop"));
    assert_eq!(arch.execute("yay -S paru").exit_code, 0);

    let mut fedora = ShellSession::new(DistroId::Fedora);
    assert_eq!(fedora.execute("apt update").exit_code, 127);
    assert_eq!(fedora.execute("sudo dnf install btop").exit_code, 0);
    assert!(fedora.execute("dnf list installed").stdout.contains("btop"));
}

#[test]
fn host_isolation_and_path_traversal_safety() {
    let mut s = ShellSession::new(DistroId::Kali);
    s.execute("cd ../../../../../../../etc");
    assert_eq!(s.cwd, "/etc");
    assert_eq!(s.execute("rm -rf /").exit_code, 1);
    assert!(s.vfs.exists("/", "/etc/passwd"));
    // Lab-only nmap rejects arbitrary external targets
    assert_eq!(s.execute("nmap 8.8.8.8").exit_code, 1);
    assert!(s.execute("nmap 10.10.0.5").stdout.contains("22/tcp"));
}
