use std::collections::HashSet;

use nexshell_academy::{
    apply_setup, daily_mission_catalog, daily_missions_for_date, find_daily_mission,
    verify_checks_with_history, UserProgress,
};
use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;

#[test]
fn all_18_daily_missions_parse_and_are_live_solvable() {
    let catalog = daily_mission_catalog();
    assert_eq!(catalog.len(), 18, "expected 18 daily missions");

    let mut ids = HashSet::new();
    let mut beginner = 0;
    let mut intermediate = 0;
    let mut advanced = 0;

    for m in catalog {
        assert!(ids.insert(m.id.as_str()), "duplicate mission id {}", m.id);
        assert!(
            !m.concept_brief.trim().is_empty(),
            "{} missing concept_brief",
            m.id
        );
        assert!(!m.hints.is_empty(), "{} missing hints", m.id);
        assert!(
            !m.solution_commands.is_empty(),
            "{} missing solutions",
            m.id
        );
        match m.difficulty.as_str() {
            "beginner" => beginner += 1,
            "intermediate" => intermediate += 1,
            "advanced" => advanced += 1,
            other => panic!("unexpected difficulty '{}' on {}", other, m.id),
        }

        // Fresh simulated Ubuntu environment per mission
        let mut session = ShellSession::new(DistroId::Ubuntu);
        apply_setup(&mut session, &m.setup_vfs);

        let initial_exec = session.execute("true");
        let before = verify_checks_with_history(&session, &initial_exec, &[], &m.checks);
        assert!(
            !before.passed,
            "mission {} ({}) already passed before executing solution!",
            m.id, m.title
        );

        let mut cmds_run = Vec::new();
        let mut last_exec = initial_exec;
        for cmd in &m.solution_commands {
            let res = session.execute(cmd);
            for c in &res.parsed_commands {
                if !cmds_run.contains(c) {
                    cmds_run.push(c.clone());
                }
            }
            last_exec = res;
        }
        let after = verify_checks_with_history(&session, &last_exec, &cmds_run, &m.checks);
        assert!(
            after.passed,
            "mission {} ({}) failed verification after solution_commands {:?}: {:?}",
            m.id, m.title, m.solution_commands, after.checks
        );
    }

    assert_eq!(beginner, 6);
    assert_eq!(intermediate, 6);
    assert_eq!(advanced, 6);
}

#[test]
fn daily_rotation_varies_without_consecutive_repeats() {
    let progress = UserProgress::default();
    let dates = [
        "2026-12-01",
        "2026-12-02",
        "2026-12-03",
        "2026-12-04",
        "2026-12-05",
        "2026-12-06",
    ];
    let mut prev_ids: Option<Vec<String>> = None;
    let mut seen_beginner = HashSet::new();

    for d in dates {
        let snap = daily_missions_for_date(d, &progress);
        assert_eq!(snap.missions.len(), 3);
        let ids: Vec<String> = snap.missions.iter().map(|m| m.id.clone()).collect();
        seen_beginner.insert(ids[0].clone());
        if let Some(prev) = prev_ids {
            for i in 0..3 {
                assert_ne!(
                    prev[i], ids[i],
                    "tier {} repeated on consecutive day {}",
                    i, d
                );
            }
        }
        prev_ids = Some(ids);
    }
    assert_eq!(seen_beginner.len(), 6);
}

#[test]
fn mission_brief_speed_bonus_dedup_and_streak_tracking() {
    let mut progress = UserProgress::default();
    let m1 = find_daily_mission("dm-01").unwrap();
    let snap_before = daily_missions_for_date("2025-01-01", &progress);
    let card = snap_before
        .missions
        .iter()
        .find(|c| c.id == "dm-01")
        .unwrap();
    assert!(card.needs_intro_brief);

    // Running covered commands clears needs_intro_brief
    progress.record_command("find ~", &["find".into()], 0);
    progress.record_command("cp a b", &["cp".into()], 0);
    let snap_after_cmds = daily_missions_for_date("2025-01-01", &progress);
    assert!(
        !snap_after_cmds
            .missions
            .iter()
            .find(|c| c.id == "dm-01")
            .unwrap()
            .needs_intro_brief
    );

    // Completing within target_secs earns base + bonus XP
    let (first_ok, earned, beat_speed, _) =
        progress.record_daily_mission_complete("2025-01-01", m1, m1.target_secs - 5);
    assert!(first_ok);
    assert!(beat_speed);
    assert_eq!(earned, m1.xp + m1.bonus_xp);
    assert_eq!(progress.daily_missions.mission_streak, 1);
    assert_eq!(progress.daily_missions.total_completed, 1);

    // Repeating same mission on same date grants no duplicate credit
    let (dup_ok, dup_earned, _, _) = progress.record_daily_mission_complete("2025-01-01", m1, 10);
    assert!(!dup_ok);
    assert_eq!(dup_earned, 0);
    assert_eq!(progress.daily_missions.total_completed, 1);

    // Completing a mission on the next consecutive day increments streak to 2
    let m2 = find_daily_mission("dm-02").unwrap();
    let (day2_ok, day2_earned, day2_speed, _) =
        progress.record_daily_mission_complete("2025-01-02", m2, m2.target_secs + 30);
    assert!(day2_ok);
    assert!(!day2_speed);
    assert_eq!(day2_earned, m2.xp);
    assert_eq!(progress.daily_missions.mission_streak, 2);
    assert_eq!(progress.daily_missions.longest_mission_streak, 2);
    assert_eq!(progress.daily_missions.total_completed, 2);
}
