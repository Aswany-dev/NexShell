use nexshell_academy::{
    apply_setup, verify_checks_with_history, CheckRule, LessonCatalog, UserProgress,
};
use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;
use nexshell_vfs::UserContext;

#[test]
fn all_twelve_troubleshooting_scenarios_solve_across_all_five_distros() {
    let mut catalog = LessonCatalog::new(None);
    let scenarios = catalog
        .troubleshooting_scenarios()
        .expect("parse troubleshooting.json");
    assert_eq!(scenarios.len(), 12);

    let distros = [
        DistroId::Ubuntu,
        DistroId::Kali,
        DistroId::Arch,
        DistroId::Debian,
        DistroId::Fedora,
    ];

    for distro in distros {
        for sc in &scenarios {
            let mut session = ShellSession::new(distro);
            apply_setup(&mut session, &sc.setup_vfs);

            // Sanity: before applying fix, scenario should NOT already be solved.
            let initial_exec = session.execute("true");
            let initial_rep = verify_checks_with_history(&session, &initial_exec, &[], &sc.checks);
            assert!(
                !initial_rep.passed,
                "scenario '{}' unexpectedly passed before fix on {:?}",
                sc.id, distro
            );

            let commands: Vec<String> = if sc.id == "ts-missing-package-tool" {
                match distro {
                    DistroId::Arch => vec!["sudo pacman -S tree".to_string()],
                    DistroId::Fedora => vec!["sudo dnf install -y tree".to_string()],
                    _ => vec!["sudo apt install -y tree".to_string()],
                }
            } else {
                sc.solution_commands.clone()
            };

            let mut lab_cmds = Vec::new();
            let mut last_exec = initial_exec;
            for cmd in &commands {
                last_exec = session.execute(cmd);
                lab_cmds.extend(last_exec.parsed_commands.clone());
            }

            let rep = verify_checks_with_history(&session, &last_exec, &lab_cmds, &sc.checks);
            assert!(
                rep.passed,
                "scenario '{}' failed on {:?}: {:?}",
                sc.id, distro, rep.checks
            );
            assert!(!sc.root_cause.trim().is_empty());
            assert!(!sc.why_solution_works.trim().is_empty());
            assert!(!sc.symptoms.trim().is_empty());
        }
    }
}

#[test]
fn multi_solution_acceptance_works_for_alternate_valid_fixes() {
    let mut catalog = LessonCatalog::new(None);

    // 1. ts-locked-deploy-script: chmod 750 instead of chmod +x
    let sc1 = catalog
        .get_troubleshooting_scenario("ts-locked-deploy-script")
        .unwrap();
    let mut s1 = ShellSession::new(DistroId::Ubuntu);
    apply_setup(&mut s1, &sc1.setup_vfs);
    let mut last = s1.execute("sudo chmod 750 /opt/ops/backup.sh");
    assert_eq!(last.exit_code, 0);
    last = s1.execute("sudo /opt/ops/backup.sh");
    assert_eq!(last.exit_code, 0);
    assert!(verify_checks_with_history(&s1, &last, &[], &sc1.checks).passed);

    // 2. ts-broken-config-symlink: rm + ln -s instead of ln -sfn
    let sc2 = catalog
        .get_troubleshooting_scenario("ts-broken-config-symlink")
        .unwrap();
    let mut s2 = ShellSession::new(DistroId::Ubuntu);
    apply_setup(&mut s2, &sc2.setup_vfs);
    let _ = s2.execute("sudo rm /etc/nexapp/current.conf");
    let last2 = s2.execute("sudo ln -s /opt/nexapp/v2.conf /etc/nexapp/current.conf");
    assert_eq!(last2.exit_code, 0);
    assert!(verify_checks_with_history(&s2, &last2, &[], &sc2.checks).passed);

    // 3. ts-ownership-lockout: chmod 644 instead of 640
    let sc3 = catalog
        .get_troubleshooting_scenario("ts-ownership-lockout")
        .unwrap();
    let mut s3 = ShellSession::new(DistroId::Ubuntu);
    apply_setup(&mut s3, &sc3.setup_vfs);
    let _ = s3.execute("sudo chown www-data:www-data /srv/webapp/app.conf /srv/webapp/secret.key");
    let _ = s3.execute("sudo chmod 600 /srv/webapp/secret.key");
    let last3 = s3.execute("sudo chmod 644 /srv/webapp/app.conf");
    assert!(verify_checks_with_history(&s3, &last3, &[], &sc3.checks).passed);

    // 4. ts-runaway-process-and-lockfile: kill <PID> instead of pkill
    let sc4 = catalog
        .get_troubleshooting_scenario("ts-runaway-process-and-lockfile")
        .unwrap();
    let mut s4 = ShellSession::new(DistroId::Ubuntu);
    apply_setup(&mut s4, &sc4.setup_vfs);
    let pid = s4
        .processes
        .processes
        .iter()
        .find(|p| p.command.contains("stuck_sync.py"))
        .expect("stuck worker spawned")
        .pid;
    let _ = s4.execute(&format!("kill -9 {}", pid));
    let _ = s4.execute("sudo rm /var/run/nexsync.lock");
    let last4 = s4.execute("sudo systemctl start cron");
    assert!(verify_checks_with_history(&s4, &last4, &[], &sc4.checks).passed);
}

#[test]
fn disk_full_enforces_enospc_and_df_updates_dynamically() {
    let mut catalog = LessonCatalog::new(None);
    let sc = catalog
        .get_troubleshooting_scenario("ts-disk-full-enospc")
        .unwrap();
    let mut s = ShellSession::new(DistroId::Ubuntu);
    apply_setup(&mut s, &sc.setup_vfs);

    let df_full = s.execute("df -h");
    assert!(df_full.stdout.contains("100%"), "df={}", df_full.stdout);

    let fail_write = s.execute("echo test > /tmp/blocked.txt");
    assert_ne!(fail_write.exit_code, 0);
    assert!(
        fail_write.stderr.contains("No space left on device"),
        "stderr={}",
        fail_write.stderr
    );

    let _ = s.execute("sudo rm /var/tmp/crash_dump_1.bin /var/tmp/crash_dump_2.bin");
    let df_after = s.execute("df -h");
    assert!(
        !df_after.stdout.contains("100%"),
        "df after delete should drop below 100%: {}",
        df_after.stdout
    );

    let ok_write = s.execute("echo OK > /tmp/disk_fixed.txt");
    assert_eq!(ok_write.exit_code, 0, "stderr={}", ok_write.stderr);
    assert!(verify_checks_with_history(&s, &ok_write, &[], &sc.checks).passed);
}

#[test]
fn broken_path_blocks_external_cmds_while_builtins_and_abs_paths_recover() {
    let mut catalog = LessonCatalog::new(None);
    let sc = catalog
        .get_troubleshooting_scenario("ts-corrupted-path")
        .unwrap();
    let mut s = ShellSession::new(DistroId::Ubuntu);
    apply_setup(&mut s, &sc.setup_vfs);

    let blocked = s.execute("ls");
    assert_eq!(blocked.exit_code, 127);
    assert!(blocked.stderr.contains("PATH"));

    let which_bare = s.execute("which ls");
    assert_eq!(which_bare.exit_code, 127);

    let which_abs = s.execute("/usr/bin/which ls");
    assert_eq!(which_abs.exit_code, 1);

    let builtin_echo = s.execute("echo $PATH");
    assert_eq!(builtin_echo.exit_code, 0);
    assert!(builtin_echo.stdout.contains("/opt/broken/bin"));

    let abs_ls = s.execute("/usr/bin/ls /");
    assert_eq!(abs_ls.exit_code, 0, "stderr={}", abs_ls.stderr);
    assert!(abs_ls.stdout.contains("etc"));

    let _ = s.execute("export PATH=/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin");
    let ok_ls = s.execute("ls");
    assert_eq!(ok_ls.exit_code, 0);
    assert!(verify_checks_with_history(&s, &ok_ls, &ok_ls.parsed_commands, &sc.checks).passed);
}

#[test]
fn service_failed_status_renders_clearly_and_clears_on_start() {
    let mut catalog = LessonCatalog::new(None);
    let sc = catalog
        .get_troubleshooting_scenario("ts-stopped-nginx")
        .unwrap();
    let mut s = ShellSession::new(DistroId::Ubuntu);
    apply_setup(&mut s, &sc.setup_vfs);

    let st = s.execute("systemctl status nginx");
    assert_eq!(st.exit_code, 3);
    assert!(st.stdout.contains("failed (Result: exit-code)"));

    let is_act = s.execute("systemctl is-active nginx");
    assert_eq!(is_act.stdout, "failed\n");

    let start = s.execute("sudo systemctl start nginx");
    assert_eq!(start.exit_code, 0);
    let st2 = s.execute("systemctl status nginx");
    assert_eq!(st2.exit_code, 0);
    assert!(st2.stdout.contains("active (running)"));
}

#[test]
fn composite_check_rules_and_legacy_progress_migration() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    let exec = s.execute("echo ok");
    let not_rule = CheckRule::Not {
        label: Some("root is not gone".into()),
        rule: Box::new(CheckRule::FileNotExists {
            value: "/etc/passwd".into(),
        }),
    };
    let all_rule = CheckRule::AllOf {
        label: None,
        rules: vec![
            CheckRule::FileExists {
                value: "/etc/passwd".into(),
            },
            not_rule,
        ],
    };
    assert!(verify_checks_with_history(&s, &exec, &[], &[all_rule]).passed);

    // Lookup uid/gid for www-data resolves to 33 from VFS/fallback
    let root = UserContext::root();
    let _ = s.vfs.write_file_as(
        "/tmp/ucheck",
        b"x",
        nexshell_vfs::Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );
    s.vfs
        .chown(
            "/",
            "/tmp/ucheck",
            Some("www-data"),
            Some("www-data"),
            false,
            &root,
        )
        .unwrap();
    let st = s.vfs.stat("/", "/tmp/ucheck").unwrap();
    assert_eq!(st.meta.uid, 33);
    assert_eq!(st.meta.gid, 33);

    // Legacy v1.0.0 progress.json missing newer fields deserializes cleanly without data loss
    let legacy_json = r#"{
        "xp": 420,
        "daily_xp_goal": 150,
        "daily_log": {"2026-12-20": 100},
        "current_streak": 4,
        "longest_streak": 7,
        "last_active_date": "2026-12-20",
        "total_commands": 19,
        "total_successes": 17,
        "distros_visited": ["ubuntu", "arch"],
        "completed_exercises": ["l1-intro-e1"],
        "completed_challenges": ["l1-intro-ch"],
        "passed_assessments": ["l1-intro"],
        "completed_lessons": ["l1-intro"],
        "command_mastery": {
            "ls": {"executions": 5, "successes": 5, "errors": 0, "flags_used": ["-la"], "last_used": null}
        },
        "achievements": []
    }"#;
    let mut prog: UserProgress = serde_json::from_str(legacy_json).expect("legacy load");
    assert_eq!(prog.xp, 420);
    assert_eq!(prog.completed_lessons.len(), 1);
    assert!(prog.completed_troubleshooting.is_empty());

    // First solve awards base_xp + 25 zero-hint bonus; repeat solve awards 0
    let (is_new, earned, _) = prog.record_troubleshooting_complete(
        "ts-locked-deploy-script",
        "Unexecutable Backup Script",
        "Beginner",
        45,
        0,
        100,
        &["chmod".into()],
    );
    assert!(is_new);
    assert_eq!(earned, 125);
    assert_eq!(prog.summary().troubleshooting_completed, 1);

    let (is_dup, earned_dup, _) = prog.record_troubleshooting_complete(
        "ts-locked-deploy-script",
        "Unexecutable Backup Script",
        "Beginner",
        20,
        0,
        100,
        &["chmod".into()],
    );
    assert!(!is_dup);
    assert_eq!(earned_dup, 0);
}
