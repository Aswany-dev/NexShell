use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;

fn make_session() -> ShellSession {
    ShellSession::new(DistroId::Ubuntu)
}

#[test]
fn systemctl_start_stop_restart_syncs_process_table_pids() {
    let mut s = make_session();
    assert!(
        !s.processes
            .processes
            .iter()
            .any(|p| p.service_unit.as_deref() == Some("postgresql.service")),
        "postgresql starts inactive with no process"
    );

    let start = s.execute("systemctl start postgresql");
    assert_eq!(start.exit_code, 0);
    let pg_pid = s.services.units["postgresql.service"]
        .main_pid
        .expect("start must assign main_pid");
    assert!(
        s.processes
            .processes
            .iter()
            .any(|p| p.pid == pg_pid && p.service_unit.as_deref() == Some("postgresql.service")),
        "process table must contain spawned postgres PID"
    );

    let restart = s.execute("systemctl restart postgresql");
    assert_eq!(restart.exit_code, 0);
    let new_pid = s.services.units["postgresql.service"]
        .main_pid
        .expect("restart must assign new main_pid");
    assert_ne!(pg_pid, new_pid);
    assert!(!s.processes.processes.iter().any(|p| p.pid == pg_pid));

    let stop = s.execute("systemctl stop postgresql");
    assert_eq!(stop.exit_code, 0);
    assert!(s.services.units["postgresql.service"].main_pid.is_none());
    assert!(!s
        .processes
        .processes
        .iter()
        .any(|p| p.service_unit.as_deref() == Some("postgresql.service")));
}

#[test]
fn kill_service_main_pid_marks_unit_failed_and_cleans_children() {
    let mut s = make_session();
    let nginx_pid = s.services.units["nginx.service"]
        .main_pid
        .expect("nginx running");
    let kill_res = s.execute(&format!("sudo kill -9 {}", nginx_pid));
    assert_eq!(kill_res.exit_code, 0);

    let unit = &s.services.units["nginx.service"];
    assert!(!unit.active);
    assert!(unit.failed);
    assert!(unit.main_pid.is_none());
    assert!(
        !s.processes
            .processes
            .iter()
            .any(|p| p.service_unit.as_deref() == Some("nginx.service")),
        "killing master nginx process should clean worker too"
    );

    let status = s.execute("systemctl status nginx");
    assert_eq!(status.exit_code, 3);
    assert!(status.stdout.contains("failed"));
}

#[test]
fn nice_and_renice_enforce_root_boundary_for_negative_priority() {
    let mut s = make_session();
    let denied_nice = s.execute("nice -n -5 echo hi");
    assert_ne!(denied_nice.exit_code, 0);
    assert!(denied_nice.stderr.contains("Permission denied"));

    let ok_nice = s.execute("sudo nice -n -5 echo hi");
    assert_eq!(ok_nice.exit_code, 0);
    assert_eq!(ok_nice.stdout, "hi\n");

    let denied_renice = s.execute("renice -n -5 -p 1388");
    assert_ne!(denied_renice.exit_code, 0);
    assert!(denied_renice.stderr.contains("Permission denied"));

    let ok_pos = s.execute("renice -n 12 -p 1388");
    assert_eq!(ok_pos.exit_code, 0);
    let p = s
        .processes
        .processes
        .iter()
        .find(|p| p.pid == 1388)
        .unwrap();
    assert_eq!(p.nice, 12);
    assert!(p.stat.contains('N'));

    let ok_neg = s.execute("sudo renice -n -4 -p 1388");
    assert_eq!(ok_neg.exit_code, 0);
    let p2 = s
        .processes
        .processes
        .iter()
        .find(|p| p.pid == 1388)
        .unwrap();
    assert_eq!(p2.nice, -4);
    assert!(p2.stat.contains('<'));
}

#[test]
fn background_cpu_workload_and_network_commands_update_telemetry() {
    let mut s = make_session();
    let cpu_before: f32 = s.processes.processes.iter().map(|p| p.cpu).sum();
    let bg = s.execute("yes &");
    assert_eq!(bg.exit_code, 0);
    assert!(bg.stdout.starts_with("[1] "));
    let cpu_after: f32 = s.processes.processes.iter().map(|p| p.cpu).sum();
    assert!(cpu_after > cpu_before + 30.0);
    assert!(s
        .processes
        .processes
        .iter()
        .any(|p| p.command == "yes" && p.stat.starts_with('R')));

    let top = s.execute("top");
    assert_eq!(top.exit_code, 0);
    assert!(top.stdout.contains("NI"));
    assert!(top.stdout.contains("yes"));

    assert_eq!(s.processes.net_stats.rx_bytes, 0);
    assert_eq!(s.execute("ping -c 3 web-prod.local").exit_code, 0);
    assert_eq!(s.execute("dig web-prod.local").exit_code, 0);
    assert_eq!(s.execute("curl -s http://api.nexshell.local").exit_code, 0);
    assert!(s.processes.net_stats.rx_bytes > 400);
    assert!(s.processes.net_stats.tx_bytes > 300);
    assert_eq!(s.processes.net_stats.recent.len(), 3);
}
