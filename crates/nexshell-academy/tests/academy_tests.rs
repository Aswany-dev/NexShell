use chrono::NaiveDate;
use nexshell_academy::{
    all_commands_ref, analyze_input, apply_setup, diagnose_error, find_command_ref, verify_checks,
    AssistantMode, LessonCatalog, MasteryTier, SkillLevel, UserProgress,
};
use nexshell_distro::DistroId;
use nexshell_shell::registry::command_counts;
use nexshell_shell::ShellSession;
use tempfile::tempdir;

#[test]
fn all_six_levels_and_24_lessons_have_all_ten_required_fields() {
    let mut catalog = LessonCatalog::new(None);
    let idx = catalog.index().unwrap();
    assert_eq!(idx.len(), 6, "Expected 6 core curriculum levels");
    let core_count: usize = idx.iter().map(|l| l.lesson_count).sum();
    assert_eq!(core_count, 24, "Expected 24 core lessons (4 per level)");

    let lessons = catalog.all_lessons().unwrap();
    assert_eq!(
        lessons.len(),
        30,
        "Expected 30 total lessons (24 core + 6 track expansion)"
    );

    let tracks = catalog.tracks().unwrap();
    assert_eq!(tracks.len(), 12, "Expected 12 structured learning tracks");
    for (i, t) in tracks.iter().enumerate() {
        assert_eq!(t.order as usize, i + 1, "Track order should be sequential");
        assert!(
            t.lesson_summaries.len() >= 2,
            "Track '{}' should have at least 2 lessons",
            t.id
        );
    }

    let scenarios = catalog.scenarios().unwrap();
    assert_eq!(
        scenarios.len(),
        8,
        "Expected 8 realistic challenge scenarios"
    );
    for (i, sc) in scenarios.iter().enumerate() {
        assert_eq!(sc.number as usize, i + 1);
        assert!(!sc.scenario.trim().is_empty(), "{} missing scenario", sc.id);
        assert!(!sc.prompt.trim().is_empty(), "{} missing prompt", sc.id);
        assert!(!sc.hints.is_empty(), "{} missing hints", sc.id);
        assert!(
            !sc.solution_explanation.trim().is_empty(),
            "{} missing solution_explanation",
            sc.id
        );
        assert!(
            !sc.solution_commands.is_empty(),
            "{} missing solution_commands",
            sc.id
        );
        assert!(!sc.checks.is_empty(), "{} missing checks", sc.id);
    }

    for l in &lessons {
        assert!(
            !l.explanation.trim().is_empty(),
            "{} missing explanation",
            l.id
        );
        assert!(
            !l.why_it_exists.trim().is_empty(),
            "{} missing why_it_exists",
            l.id
        );
        assert!(!l.syntax.is_empty(), "{} missing syntax", l.id);
        assert!(!l.examples.is_empty(), "{} missing examples", l.id);
        assert!(!l.exercises.is_empty(), "{} missing exercises", l.id);
        assert!(!l.hints.is_empty(), "{} missing hints", l.id);
        assert!(
            !l.expected_output.trim().is_empty(),
            "{} missing expected_output",
            l.id
        );
        assert!(
            !l.common_mistakes.is_empty(),
            "{} missing common_mistakes",
            l.id
        );
        assert!(
            !l.challenge.prompt.trim().is_empty(),
            "{} missing challenge",
            l.id
        );
        assert!(!l.assessment.is_empty(), "{} missing assessment", l.id);
    }
}

#[test]
fn command_db_is_synced_to_registry_with_alias_lookup() {
    let counts = command_counts();
    assert_eq!(all_commands_ref().len(), counts.canonical);
    assert_eq!(find_command_ref("egrep").unwrap().name, "grep");
    assert_eq!(find_command_ref("gawk").unwrap().name, "awk");
    assert_eq!(find_command_ref("htop").unwrap().name, "top");
    assert_eq!(find_command_ref("netstat").unwrap().name, "ss");
    assert_eq!(find_command_ref("printenv").unwrap().name, "env");
}

#[test]
fn verifier_checks_real_exercises_across_all_six_levels() {
    let mut catalog = LessonCatalog::new(None);
    let scenarios = [
        ("l1-intro", 0, "pwd"),
        ("l2-perms", 1, "chmod 600 /tmp/perms/id_ed25519"),
        ("l3-services", 0, "systemctl status nginx"),
        ("l4-redir", 0, "echo hello > /tmp/out.txt"),
        ("l5-packages", 0, "sudo apt install htop"),
        ("l6-nginx-triage", 0, "systemctl start nginx"),
    ];

    for (lesson_id, ex_idx, cmd) in scenarios {
        let lesson = catalog.get_lesson(lesson_id).unwrap();
        let ex = &lesson.exercises[ex_idx];
        let mut session = ShellSession::new(DistroId::Ubuntu);
        apply_setup(&mut session, &ex.setup_vfs);
        let exec = session.execute(cmd);
        let rep = verify_checks(&session, &exec, &ex.checks);
        assert!(
            !rep.checks.is_empty(),
            "{} ex {} should define verification checks",
            lesson_id,
            ex_idx
        );
    }

    // Strict pass/fail verification on l2-perms exercise 2
    let perms_lesson = catalog.get_lesson("l2-perms").unwrap();
    let ex2 = &perms_lesson.exercises[1];
    let mut session = ShellSession::new(DistroId::Ubuntu);
    apply_setup(&mut session, &ex2.setup_vfs);
    let fail_exec = session.execute("ls -l /tmp/perms/id_ed25519");
    assert!(!verify_checks(&session, &fail_exec, &ex2.checks).passed);
    let ok_exec = session.execute("chmod 600 /tmp/perms/id_ed25519");
    assert!(verify_checks(&session, &ok_exec, &ex2.checks).passed);
}

#[test]
fn assistant_hints_autocomplete_modes_and_diagnoses() {
    let session = ShellSession::new(DistroId::Ubuntu);

    let analysis = analyze_input(
        "chmod -R ",
        9,
        &session.cwd,
        DistroId::Ubuntu,
        &session.vfs,
        &session.env,
        AssistantMode::Guided,
    );
    let hint = analysis.hint.expect("chmod hint expected");
    assert!(hint.syntax.contains("MODE FILE"));
    assert!(!hint.args.is_empty());
    assert!(hint.active_flags.iter().any(|f| f.flag.contains("-R")));

    // Subtle mode omits verbose args/flag expansion
    let subtle = analyze_input(
        "chmod -R ",
        9,
        &session.cwd,
        DistroId::Ubuntu,
        &session.vfs,
        &session.env,
        AssistantMode::Subtle,
    );
    assert!(subtle.hint.unwrap().args.is_empty());

    // Ghost completion on partial command
    let partial = analyze_input(
        "chm",
        3,
        &session.cwd,
        DistroId::Ubuntu,
        &session.vfs,
        &session.env,
        AssistantMode::Guided,
    );
    assert_eq!(partial.ghost_completion.as_deref(), Some("od"));

    // Alias-aware lookup works
    let egrep = analyze_input(
        "egrep ",
        6,
        &session.cwd,
        DistroId::Ubuntu,
        &session.vfs,
        &session.env,
        AssistantMode::Guided,
    );
    assert_eq!(egrep.hint.unwrap().command, "grep");

    // Typo diagnosis: sl -> ls
    let mut s = ShellSession::new(DistroId::Ubuntu);
    let res = s.execute("sl");
    let diag = diagnose_error("sl", &res, &s.cwd, DistroId::Ubuntu, &s.vfs).unwrap();
    assert!(diag.headline.contains("ls"), "headline: {}", diag.headline);
    assert_eq!(diag.suggested_command.as_deref(), Some("ls"));

    // Cross-distro package manager diagnosis: pacman on Ubuntu -> apt
    let res2 = s.execute("pacman -S htop");
    let diag2 = diagnose_error("pacman -S htop", &res2, &s.cwd, DistroId::Ubuntu, &s.vfs).unwrap();
    assert!(diag2
        .suggested_command
        .as_deref()
        .is_some_and(|c| c.starts_with("apt ")));

    // Off mode suppresses hints
    let off = analyze_input(
        "chmod ",
        6,
        &session.cwd,
        DistroId::Ubuntu,
        &session.vfs,
        &session.env,
        AssistantMode::Off,
    );
    assert!(off.hint.is_none());
}

#[test]
fn progress_xp_streaks_reset_mastery_dedup_and_persistence() {
    let mut p = UserProgress::default();
    let d1 = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
    let d2 = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let d3 = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
    let d_gap = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();

    // Mastery progression Novice -> Practicing -> Proficient -> Mastered
    p.record_command("ls", &["ls".into()], 0);
    assert_eq!(p.command_mastery["ls"].tier(), MasteryTier::Novice);
    p.record_command("ls", &["ls".into()], 0);
    assert_eq!(p.command_mastery["ls"].tier(), MasteryTier::Practicing);
    for _ in 0..4 {
        p.record_command("ls -l", &["ls".into()], 0);
    }
    assert_eq!(p.command_mastery["ls"].tier(), MasteryTier::Proficient);
    for _ in 0..10 {
        p.record_command("ls -la -h", &["ls".into()], 0);
    }
    assert_eq!(p.command_mastery["ls"].tier(), MasteryTier::Mastered);

    // needs_practice triggers on repeated errors
    p.record_command("grep bad", &["grep".into()], 2);
    p.record_command("grep bad", &["grep".into()], 2);
    assert!(p.command_mastery["grep"].needs_practice());

    // Distro hopper achievement does not duplicate on repeat visits
    p.record_distro_visit("kali");
    let hop = p.record_distro_visit("arch");
    assert!(hop.iter().any(|a| a.id == "distro_hopper"));
    let hop2 = p.record_distro_visit("fedora");
    assert!(!hop2.iter().any(|a| a.id == "distro_hopper"));

    // Streak increment and reset after gap day
    p.last_active_date = None;
    p.current_streak = 0;
    p.award_xp(40, Some(d1));
    assert_eq!(p.current_streak, 1);
    p.award_xp(40, Some(d2));
    assert_eq!(p.current_streak, 2);
    let unlocked = p.award_xp(80, Some(d3));
    assert_eq!(p.current_streak, 3);
    assert!(unlocked.iter().any(|a| a.id == "streak_3"));
    p.award_xp(20, Some(d_gap));
    assert_eq!(p.current_streak, 1);
    assert_eq!(p.longest_streak, 3);

    // Save/load roundtrip and invalid JSON rejection
    let dir = tempdir().unwrap();
    let file = dir.path().join("progress.json");
    p.save_to_file(&file).unwrap();
    let loaded = UserProgress::load_from_file(&file).unwrap();
    assert_eq!(loaded.xp, p.xp);
    assert_eq!(loaded.longest_streak, 3);

    let bad_file = dir.path().join("bad.json");
    std::fs::write(&bad_file, b"{not json").unwrap();
    assert!(UserProgress::load_from_file(&bad_file).is_err());
}

#[test]
fn learn_while_typing_breakdowns_and_vfs_awareness() {
    use nexshell_academy::{analyze_with_context, AnalysisContext};
    use nexshell_vfs::UserContext;

    let mut s = ShellSession::new(DistroId::Ubuntu);
    let root = UserContext::root();
    s.vfs
        .write_file(
            "/",
            "/home/learner/script.sh",
            b"#!/bin/bash\necho hi\n",
            &root,
        )
        .unwrap();

    let ctx = AnalysisContext {
        cwd: &s.cwd,
        distro: DistroId::Ubuntu,
        vfs: &s.vfs,
        env: &s.env,
        aliases: &s.aliases,
        history: &s.history,
        packages: Some(&s.packages),
        services: Some(&s.services),
        processes: Some(&s.processes),
        user: &s.user,
    };

    // chmod 755 script.sh octal + VFS breakdown
    let a = analyze_with_context("chmod 755 script.sh", 19, &ctx, AssistantMode::Guided);
    let hint = a.hint.expect("chmod hint");
    let mode_bd = hint
        .breakdown
        .iter()
        .find(|b| b.token == "755")
        .expect("755 breakdown");
    assert!(mode_bd
        .details
        .iter()
        .any(|d| d.contains("Owner (7)") && d.contains("Read + Write + Execute")));
    assert!(mode_bd
        .details
        .iter()
        .any(|d| d.contains("Group (5)") && d.contains("Read + Execute")));
    assert!(mode_bd
        .details
        .iter()
        .any(|d| d.contains("Other (5)") && d.contains("Read + Execute")));
    let file_bd = hint
        .breakdown
        .iter()
        .find(|b| b.token == "script.sh")
        .expect("script.sh VFS breakdown");
    assert_eq!(file_bd.role, "file");
    assert!(file_bd.details.iter().any(|d| d.contains("Permissions:")));

    // chmod symbolic + warning for missing file
    let sym = analyze_with_context("chmod u+x,go-w missing.sh", 25, &ctx, AssistantMode::Guided);
    let sym_hint = sym.hint.unwrap();
    let sym_bd = sym_hint
        .breakdown
        .iter()
        .find(|b| b.token == "u+x,go-w")
        .unwrap();
    assert!(sym_bd
        .details
        .iter()
        .any(|d| d.contains("Owner (u)") && d.contains("Execute")));
    assert!(sym_hint
        .breakdown
        .iter()
        .any(|b| b.token == "missing.sh" && b.role == "warning"));

    // chown owner:group breakdown
    let ch = analyze_with_context(
        "chown www-data:dev script.sh",
        28,
        &ctx,
        AssistantMode::Guided,
    );
    let ch_bd = ch
        .hint
        .unwrap()
        .breakdown
        .into_iter()
        .find(|b| b.token == "www-data:dev")
        .unwrap();
    assert!(ch_bd.details.iter().any(|d| d.contains("www-data")));
    assert!(ch_bd.details.iter().any(|d| d.contains("dev")));

    // Combined short flags decomposition (tar -xzvf, ls -la)
    let tar_a = analyze_with_context("tar -xzvf backup.tar.gz", 23, &ctx, AssistantMode::Guided);
    let tar_flags = tar_a.hint.unwrap().active_flags;
    assert!(
        tar_flags.len() >= 3,
        "expected decomposed flags, got {:?}",
        tar_flags
    );

    // Pipe & redirection explanation
    let pipe_a = analyze_with_context(
        "ls -la | grep txt > out.txt",
        27,
        &ctx,
        AssistantMode::Guided,
    );
    let ops: Vec<_> = pipe_a
        .hint
        .unwrap()
        .breakdown
        .into_iter()
        .filter(|b| b.role == "operator")
        .map(|b| b.token)
        .collect();
    assert!(ops.contains(&"|".to_string()));
    assert!(ops.contains(&">".to_string()));
}

#[test]
fn context_aware_autocomplete_works_even_in_off_mode() {
    use nexshell_academy::{analyze_with_context, AnalysisContext};

    let mut s = ShellSession::new(DistroId::Ubuntu);
    s.history.push("grep -in error /var/log/syslog".into());
    s.vfs
        .write_file("/", "/home/learner/plain.txt", b"hi", &s.user)
        .unwrap();
    s.vfs
        .mkdir(
            "/",
            "/home/learner/mydir",
            nexshell_vfs::Mode::new(0o755),
            &s.user,
        )
        .unwrap();

    let ctx = AnalysisContext {
        cwd: &s.cwd,
        distro: DistroId::Ubuntu,
        vfs: &s.vfs,
        env: &s.env,
        aliases: &s.aliases,
        history: &s.history,
        packages: Some(&s.packages),
        services: Some(&s.services),
        processes: Some(&s.processes),
        user: &s.user,
    };

    // `cd ` completes directories only (excludes plain.txt)
    let cd_a = analyze_with_context("cd ", 3, &ctx, AssistantMode::Off);
    assert!(cd_a.hint.is_none());
    assert!(cd_a.completions.iter().any(|c| c.label == "mydir/"));
    assert!(!cd_a.completions.iter().any(|c| c.label == "plain.txt"));

    // `sudo chm` completes command after sudo
    let sudo_a = analyze_with_context("sudo chm", 8, &ctx, AssistantMode::Off);
    assert_eq!(sudo_a.replace_start, 5);
    assert_eq!(sudo_a.replace_end, 8);
    assert!(sudo_a.completions.iter().any(|c| c.insert_text == "chmod"));

    // systemctl live units
    let svc_a = analyze_with_context("systemctl status ng", 19, &ctx, AssistantMode::Guided);
    assert!(svc_a
        .completions
        .iter()
        .any(|c| c.kind == "service" && c.insert_text.contains("nginx")));

    // apt live packages
    let pkg_a = analyze_with_context("apt install ht", 14, &ctx, AssistantMode::Guided);
    assert!(pkg_a
        .completions
        .iter()
        .any(|c| c.kind == "package" && c.insert_text == "htop"));

    // kill live PIDs
    let kill_a = analyze_with_context("kill 5", 6, &ctx, AssistantMode::Guided);
    assert!(kill_a.completions.iter().any(|c| c.kind == "pid"));

    // ${VAR} env completion
    let env_a = analyze_with_context("echo ${HO", 9, &ctx, AssistantMode::Guided);
    assert!(env_a.completions.iter().any(|c| c.insert_text == "${HOME}"));

    // History prefix suggestion with replaces_full_line = true
    let hist_a = analyze_with_context("grep -in", 8, &ctx, AssistantMode::Off);
    assert!(hist_a.completions.iter().any(|c| c.kind == "history"
        && c.replaces_full_line
        && c.insert_text.contains("/var/log/syslog")));
    assert_eq!(
        hist_a.ghost_completion.as_deref(),
        Some(" error /var/log/syslog")
    );
}

#[test]
fn smart_error_explanations_include_parent_check_root_cause_and_resources() {
    let mut s = ShellSession::new(DistroId::Ubuntu);

    // Exact roadmap example: cd /home/nonexistent
    let res = s.execute("cd /home/nonexistent");
    let diag = diagnose_error(
        "cd /home/nonexistent",
        &res,
        &s.cwd,
        DistroId::Ubuntu,
        &s.vfs,
    )
    .expect("diagnosis expected");
    assert!(diag.headline.contains("Directory does not exist"));
    assert!(diag.root_cause.contains("/home/nonexistent"));
    assert_eq!(diag.suggested_command.as_deref(), Some("ls /home"));
    assert!(!diag.related_commands.is_empty());
    assert!(!diag.learning_resources.is_empty());

    // Not a directory
    s.execute("touch file.txt");
    let res_nd = s.execute("cd file.txt");
    let diag_nd = diagnose_error("cd file.txt", &res_nd, &s.cwd, DistroId::Ubuntu, &s.vfs).unwrap();
    assert!(diag_nd.headline.contains("not a directory"));

    // Directory not empty
    s.execute("mkdir non_empty && touch non_empty/a");
    let res_ne = s.execute("rmdir non_empty");
    let diag_ne =
        diagnose_error("rmdir non_empty", &res_ne, &s.cwd, DistroId::Ubuntu, &s.vfs).unwrap();
    assert!(diag_ne.headline.contains("not empty"));
    assert_eq!(
        diag_ne.suggested_command.as_deref(),
        Some("rm -r non_empty")
    );

    // Invalid chmod mode
    let res_im = s.execute("chmod 999 file.txt");
    let diag_im = diagnose_error(
        "chmod 999 file.txt",
        &res_im,
        &s.cwd,
        DistroId::Ubuntu,
        &s.vfs,
    )
    .unwrap();
    assert!(diag_im.headline.contains("Invalid `chmod`"));
}

#[test]
fn all_eight_realistic_challenges_solve_end_to_end() {
    let mut catalog = LessonCatalog::new(None);
    let scenarios = catalog.scenarios().unwrap();
    assert_eq!(scenarios.len(), 8);

    for sc in &scenarios {
        let mut session = ShellSession::new(DistroId::Ubuntu);
        apply_setup(&mut session, &sc.setup_vfs);

        // Verify initial state does NOT already pass
        let init_exec = session.execute("pwd");
        assert!(
            !verify_checks(&session, &init_exec, &sc.checks).passed,
            "Scenario {} should fail before running solution commands",
            sc.id
        );

        let mut last = init_exec;
        for cmd in &sc.solution_commands {
            last = session.execute(cmd);
        }
        let rep = verify_checks(&session, &last, &sc.checks);
        assert!(
            rep.passed,
            "Scenario {} failed after solution_commands {:?}: {:?}",
            sc.id, sc.solution_commands, rep.checks
        );
    }

    // Cross-distro verification: ch-bash-log-rotator uses ~/ so it must pass on Kali (`kali`)
    let ch8 = catalog.get_scenario("ch-bash-log-rotator").unwrap();
    let mut kali = ShellSession::new(DistroId::Kali);
    apply_setup(&mut kali, &ch8.setup_vfs);
    let mut last = kali.execute("pwd");
    for cmd in &ch8.solution_commands {
        last = kali.execute(cmd);
    }
    let rep_kali = verify_checks(&kali, &last, &ch8.checks);
    assert!(
        rep_kali.passed,
        "ch-bash-log-rotator should pass on Kali: {:?}",
        rep_kali.checks
    );
}

#[test]
fn level7_expansion_labs_solve_end_to_end() {
    let mut catalog = LessonCatalog::new(None);
    let pack = catalog.load_level(7).unwrap().clone();
    assert_eq!(pack.lessons.len(), 6);

    for lesson in &pack.lessons {
        for ex in &lesson.exercises {
            let mut session = ShellSession::new(DistroId::Ubuntu);
            apply_setup(&mut session, &ex.setup_vfs);
            let mut last = session.execute("pwd");
            for cmd in &ex.solution_commands {
                last = session.execute(cmd);
            }
            let rep = verify_checks(&session, &last, &ex.checks);
            assert!(
                rep.passed,
                "Exercise {} ({}) failed: {:?}",
                ex.id, ex.title, rep.checks
            );
        }

        let ch = &lesson.challenge;
        let mut session = ShellSession::new(DistroId::Ubuntu);
        apply_setup(&mut session, &ch.setup_vfs);
        let mut last = session.execute("pwd");
        for cmd in &ch.solution_commands {
            last = session.execute(cmd);
        }
        let rep = verify_checks(&session, &last, &ch.checks);
        assert!(
            rep.passed,
            "Challenge {} ({}) failed: {:?}",
            ch.id, ch.title, rep.checks
        );
    }
}

#[test]
fn skill_level_requires_practical_proof_and_analytics_work() {
    let mut catalog = LessonCatalog::new(None);
    let tracks = catalog.tracks().unwrap();
    let scenarios = catalog.scenarios().unwrap();

    let mut p = UserProgress::default();
    // 20 successful runs with flags but ZERO labs/challenges must stay <= Intermediate
    for _ in 0..20 {
        p.record_command("grep -in error app.log", &["grep".into()], 0);
    }
    assert_eq!(
        p.command_mastery["grep"].skill_level(),
        SkillLevel::Intermediate
    );

    // Passing 1 exercise still stays Intermediate (needs 2 exercises or 1 challenge for Advanced)
    p.record_exercise_completion("ex-1", 40, &["grep".into()]);
    assert_eq!(
        p.command_mastery["grep"].skill_level(),
        SkillLevel::Intermediate
    );

    // Passing a realistic scenario with 0 hints unlocks no_hint_hero and promotes grep to Mastered
    let (_, ach1) = p.record_challenge_attempt(
        "ch-log-investigation",
        "Log Investigation",
        "Intermediate",
        45,
        0,
        160,
        &["grep".into()],
    );
    assert_eq!(
        p.command_mastery["grep"].skill_level(),
        SkillLevel::Mastered
    );
    assert!(ach1.iter().any(|a| a.id == "no_hint_hero"));

    // 2 more realistic challenges unlock incident_responder
    p.record_challenge_attempt(
        "ch-fix-script-perms",
        "Fix File Permissions",
        "Beginner",
        30,
        1,
        120,
        &["chmod".into()],
    );
    let (_, ach3) = p.record_challenge_attempt(
        "ch-disk-space",
        "Disk Space Investigation",
        "Beginner",
        60,
        2,
        140,
        &["du".into(), "find".into()],
    );
    assert!(ach3.iter().any(|a| a.id == "incident_responder"));

    // Hints telemetry + script achievement
    p.record_hint_used(&["chmod".into()]);
    assert_eq!(p.total_hints_used, 1);
    assert_eq!(p.command_mastery["chmod"].hints_used, 1);
    let ach_script = p.record_script_run();
    assert!(ach_script.iter().any(|a| a.id == "script_writer"));

    // Analytics metrics
    assert_eq!(p.avg_challenge_duration_secs(), Some(45));
    assert!(p.overall_proficiency_pct(30, 8) > 0);
    let recs = p.generate_recommendations(&tracks, &scenarios);
    assert!(!recs.is_empty());
}

#[test]
fn custom_challenge_validation_rules() {
    use nexshell_academy::{
        validate_custom_challenge, ChallengeScenario, CheckRule, VfsSetupAction,
    };

    let valid = ChallengeScenario {
        id: "custom-perm-lab".into(),
        number: 1,
        title: "Fix Script".into(),
        track_id: "custom".into(),
        difficulty: "Beginner".into(),
        estimated_min: 5,
        xp: 100,
        scenario: "Script cannot execute.".into(),
        prompt: "Make /tmp/run.sh executable.".into(),
        expected_output: "-rwxr-xr-x".into(),
        commands_covered: vec!["chmod".into()],
        hints: vec!["Use chmod 755".into()],
        solution_explanation: "Add execute bit.".into(),
        solution_commands: vec!["chmod 755 /tmp/run.sh".into()],
        setup_vfs: vec![VfsSetupAction::WriteFile {
            path: "/tmp/run.sh".into(),
            content: "echo hi\n".into(),
            mode: Some("644".into()),
            owner: None,
            group: None,
        }],
        checks: vec![CheckRule::FileExecutable {
            path: "/tmp/run.sh".into(),
        }],
    };
    assert!(validate_custom_challenge(&valid).is_ok());

    let mut bad_id = valid.clone();
    bad_id.id = "BAD ID/traversal".into();
    assert!(validate_custom_challenge(&bad_id).is_err());

    let mut empty_checks = valid.clone();
    empty_checks.checks.clear();
    assert!(validate_custom_challenge(&empty_checks).is_err());

    let mut bad_diff = valid.clone();
    bad_diff.difficulty = "Impossible".into();
    assert!(validate_custom_challenge(&bad_diff).is_err());

    let mut low_xp = valid.clone();
    low_xp.xp = 5;
    assert!(validate_custom_challenge(&low_xp).is_err());

    let mut high_xp = valid;
    high_xp.xp = 999;
    assert!(validate_custom_challenge(&high_xp).is_err());
}

#[test]
fn all_thirty_lessons_exercises_and_challenges_solve_end_to_end() {
    let mut catalog = LessonCatalog::new(None);
    let lessons = catalog.all_lessons().unwrap();
    assert_eq!(lessons.len(), 30);

    let mut failures = Vec::new();
    for lesson in &lessons {
        for ex in &lesson.exercises {
            if ex.solution_commands.is_empty() || ex.solution_explanation.trim().is_empty() {
                failures.push(format!("{} missing solution fields", ex.id));
                continue;
            }
            let mut session = ShellSession::new(DistroId::Ubuntu);
            apply_setup(&mut session, &ex.setup_vfs);
            let mut last = session.execute("true");
            for cmd in &ex.solution_commands {
                last = session.execute(cmd);
            }
            let rep = verify_checks(&session, &last, &ex.checks);
            if !rep.passed {
                failures.push(format!(
                    "EX {} cmds={:?} stdout={:?} stderr={:?} checks={:?}",
                    ex.id, ex.solution_commands, last.stdout, last.stderr, rep.checks
                ));
            }
        }

        let ch = &lesson.challenge;
        if ch.solution_commands.is_empty() || ch.solution_explanation.trim().is_empty() {
            failures.push(format!("{} missing solution fields", ch.id));
            continue;
        }
        let mut session = ShellSession::new(DistroId::Ubuntu);
        apply_setup(&mut session, &ch.setup_vfs);
        let mut last = session.execute("true");
        for cmd in &ch.solution_commands {
            last = session.execute(cmd);
        }
        let rep = verify_checks(&session, &last, &ch.checks);
        if !rep.passed {
            failures.push(format!(
                "CH {} cmds={:?} stdout={:?} stderr={:?} checks={:?}",
                ch.id, ch.solution_commands, last.stdout, last.stderr, rep.checks
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "Lesson solution failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}
