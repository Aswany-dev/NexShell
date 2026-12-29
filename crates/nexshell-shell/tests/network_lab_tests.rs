use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;

#[test]
fn network_state_stays_internally_consistent_across_interface_route_dns_and_firewall() {
    let mut s = ShellSession::new(DistroId::Ubuntu);

    // Default state works
    assert_eq!(s.execute("ping -c 1 web-prod.local").exit_code, 0);
    assert_eq!(s.execute("traceroute web-prod.local").exit_code, 0);
    assert_eq!(s.execute("curl -s http://localhost").exit_code, 0);

    // Dropping eth0 breaks ping & traceroute
    assert_eq!(s.execute("sudo ip link set eth0 down").exit_code, 0);
    assert_ne!(s.execute("ping -c 1 web-prod.local").exit_code, 0);
    assert_ne!(s.execute("traceroute web-prod.local").exit_code, 0);
    assert_eq!(s.execute("sudo ip link set eth0 up").exit_code, 0);
    assert_eq!(s.execute("ping -c 1 web-prod.local").exit_code, 0);

    // Changing eth0 IP to a mismatched subnet breaks reachability to 10.10.0.5
    assert_eq!(
        s.execute("sudo ip addr add 192.168.50.10/24 dev eth0")
            .exit_code,
        0
    );
    assert!(s.execute("ip addr").stdout.contains("192.168.50.10/24"));
    assert_ne!(s.execute("ping -c 1 10.10.0.5").exit_code, 0);

    // Restore subnet
    assert_eq!(
        s.execute("sudo ip addr add 10.10.0.2/24 dev eth0")
            .exit_code,
        0
    );
    assert_eq!(s.execute("ping -c 1 10.10.0.5").exit_code, 0);

    // /etc/hosts overrides DNS resolution
    assert_eq!(
        s.execute("sudo sh -c 'echo \"10.10.0.77 custom.lab\" >> /etc/hosts'")
            .exit_code,
        0
    );
    assert!(s.execute("dig custom.lab").stdout.contains("10.10.0.77"));

    // Firewall blocks localhost HTTP when 80/tcp is denied
    assert_eq!(s.execute("sudo ufw deny 80/tcp").exit_code, 0);
    assert!(s.execute("sudo ufw status").stdout.contains("80/tcp"));
    assert_ne!(s.execute("curl -s http://localhost").exit_code, 0);
    assert_eq!(s.execute("sudo ufw allow 80/tcp").exit_code, 0);
    assert_eq!(s.execute("curl -s http://localhost").exit_code, 0);
}
