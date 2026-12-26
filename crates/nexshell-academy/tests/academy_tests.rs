use chrono::NaiveDate;
use nexshell_academy::{
    all_commands_ref, analyze_input, apply_setup, diagnose_error, find_command_ref, verify_checks,
    AssistantMode, LessonCatalog, MasteryTier, UserProgress,
};
use nexshell_distro::DistroId;
use nexshell_shell::registry::command_counts;
use nexshell_shell::ShellSession;
use tempfile::tempdir;

#[test]
fn all_six_levels_and_24_lessons_have_all_ten_required_fields() {
    let mut catalog = LessonCatalog::new(None);
    let idx = catalog.index().unwrap();
    assert_eq!(idx.len(), 6, "Expected 6 curriculum levels");

    let lessons = catalog.all_lessons().unwrap();
    assert_eq!(lessons.len(), 24, "Expected 24 total lessons (4 per level)");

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
