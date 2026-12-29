use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;

#[test]
fn ssh_keygen_copy_id_perms_config_known_hosts_scp_and_network_integration() {
    let mut s = ShellSession::new(DistroId::Ubuntu);

    // Default web-prod.local keeps "Simulated SSH" contract
    let basic = s.execute("ssh admin@web-prod.local");
    assert_eq!(basic.exit_code, 0, "stderr={}", basic.stderr);
    assert!(basic.stdout.contains("Simulated SSH"));

    // db-internal.local is key-only: fails before keygen/copy-id
    let denied = s.execute("ssh dba@db-internal.local");
    assert_ne!(denied.exit_code, 0);
    assert!(denied.stderr.contains("publickey"));

    // Generate keypair and verify bad perms get blocked until chmod 600
    assert_eq!(s.execute("ssh-keygen -t ed25519").exit_code, 0);
    assert_eq!(s.execute("chmod 644 ~/.ssh/id_ed25519").exit_code, 0);
    let bad_perm = s.execute("ssh dba@db-internal.local");
    assert_ne!(bad_perm.exit_code, 0);
    assert!(bad_perm.stderr.contains("UNPROTECTED PRIVATE KEY FILE"));
    assert_eq!(s.execute("chmod 600 ~/.ssh/id_ed25519").exit_code, 0);

    // Copy public key -> remote exec succeeds
    assert_eq!(s.execute("ssh-copy-id dba@db-internal.local").exit_code, 0);
    let remote = s.execute("ssh dba@db-internal.local hostname");
    assert_eq!(remote.exit_code, 0, "stderr={}", remote.stderr);
    assert_eq!(remote.stdout.trim(), "db-internal.local");

    // ~/.ssh/config alias support
    assert_eq!(
        s.execute("echo 'Host prod-db\n  HostName db-internal.local\n  User dba' > ~/.ssh/config")
            .exit_code,
        0
    );
    let via_cfg = s.execute("ssh prod-db whoami");
    assert_eq!(via_cfg.exit_code, 0, "stderr={}", via_cfg.stderr);
    assert_eq!(via_cfg.stdout.trim(), "dba");

    // SCP upload & download
    assert_eq!(s.execute("echo hello-remote > /tmp/up.txt").exit_code, 0);
    assert_eq!(
        s.execute("scp /tmp/up.txt admin@web-prod.local:/tmp/uploaded.txt")
            .exit_code,
        0
    );
    assert_eq!(
        s.execute("scp admin@web-prod.local:/tmp/uploaded.txt /tmp/down.txt")
            .exit_code,
        0
    );
    assert!(s
        .execute("cat /tmp/down.txt")
        .stdout
        .contains("hello-remote"));

    // Stale known_hosts triggers mismatch error
    assert_eq!(
        s.execute("echo 'web-prod.local SHA256:STALEKEY' > ~/.ssh/known_hosts")
            .exit_code,
        0
    );
    let mismatch = s.execute("ssh admin@web-prod.local");
    assert_ne!(mismatch.exit_code, 0);
    assert!(mismatch
        .stderr
        .contains("REMOTE HOST IDENTIFICATION HAS CHANGED"));

    // Bringing eth0 down blocks SSH through shared NetworkState
    assert_eq!(s.execute("sudo ip link set eth0 down").exit_code, 0);
    let down = s.execute("ssh admin@bastion.local");
    assert_ne!(down.exit_code, 0);
}
