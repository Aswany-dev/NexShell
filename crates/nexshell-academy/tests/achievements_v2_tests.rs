use std::collections::HashSet;

use nexshell_academy::{achievement_catalog, find_daily_mission, UserProgress};

#[test]
fn catalog_preserves_all_21_legacy_ids_and_adds_7_v2_achievements() {
    let catalog = achievement_catalog();
    assert_eq!(catalog.len(), 28, "expected 21 legacy + 7 new achievements");

    let mut ids = HashSet::new();
    let valid_cats = ["terminal", "filesystem", "system", "academy", "mastery"];
    for def in catalog {
        assert!(ids.insert(def.id), "duplicate achievement id {}", def.id);
        assert!(
            valid_cats.contains(&def.category),
            "invalid category '{}' on {}",
            def.category,
            def.id
        );
        assert!(
            !def.condition.trim().is_empty(),
            "missing condition on {}",
            def.id
        );
    }

    let legacy_ids = [
        "first_cmd",
        "ten_cmds",
        "fifty_cmds",
        "hundred_cmds",
        "pipeline_builder",
        "first_sudo",
        "permission_pro",
        "archivist",
        "service_ops",
        "distro_hopper",
        "first_exercise",
        "first_lesson",
        "first_challenge",
        "five_lessons",
        "streak_3",
        "daily_goal",
        "script_writer",
        "incident_responder",
        "no_hint_hero",
        "first_dir",
        "terminal_master",
    ];
    for id in legacy_ids {
        assert!(ids.contains(id), "missing legacy achievement '{}'", id);
    }
}

#[test]
fn legacy_progress_json_deserializes_cleanly_without_losing_xp_or_achievements() {
    let legacy = serde_json::json!({
        "xp": 420,
        "total_commands": 12,
        "total_successes": 10,
        "achievements": [
            {
                "id": "first_cmd",
                "title": "First Prompt",
                "description": "Execute your first command.",
                "icon": "terminal",
                "unlocked_at": "2026-01-01T00:00:00Z"
            }
        ]
    });
    let progress: UserProgress = serde_json::from_value(legacy).unwrap();
    assert_eq!(progress.xp, 420);
    assert_eq!(progress.achievements.len(), 1);
    assert_eq!(progress.packages_managed, 0);
    assert!(progress.selected_title.is_none());
    assert_eq!(progress.daily_missions.total_completed, 0);
    assert_eq!(progress.active_title(), progress.level_title());
}

#[test]
fn daily_log_credits_achievement_bonus_xp_and_titles_enforce_unlock_rules() {
    let mut p = UserProgress::default();
    let unlocked = p.record_command("ls", &["ls".into()], 0);
    let first_cmd = unlocked
        .iter()
        .find(|a| a.id == "first_cmd")
        .expect("first_cmd must unlock");
    assert_eq!(first_cmd.id, "first_cmd");

    let first_bonus = achievement_catalog()
        .iter()
        .find(|a| a.id == "first_cmd")
        .unwrap()
        .xp_bonus;
    assert!(
        p.today_xp() >= first_bonus,
        "today_xp ({}) must include achievement bonus ({})",
        p.today_xp(),
        first_bonus
    );

    // Locked title must be rejected
    assert!(p.select_title(Some("System Administrator")).is_err());

    // Unlocked title can be equipped and reset back to rank title
    let active = p.select_title(Some("Shell Initiate")).unwrap();
    assert_eq!(active, "Shell Initiate");
    assert_eq!(p.summary().active_title, "Shell Initiate");

    let reset = p.select_title(None).unwrap();
    assert_eq!(reset, p.level_title());
}

#[test]
fn all_7_new_achievements_unlock_from_real_actions_without_duplicates() {
    let mut p = UserProgress::default();

    // fs_explorer: 4 distinct fs commands
    for cmd in ["ls", "cd", "find", "cp"] {
        p.record_command(cmd, &[cmd.into()], 0);
    }
    assert!(p.achievements.iter().any(|a| a.id == "fs_explorer"));

    // process_manager: 2 distinct proc commands
    p.record_command("ps aux", &["ps".into()], 0);
    p.record_command("top", &["top".into()], 0);
    assert!(p.achievements.iter().any(|a| a.id == "process_manager"));

    // network_investigator: 3 distinct net commands
    p.record_command("ping host", &["ping".into()], 0);
    p.record_command("dig host", &["dig".into()], 0);
    p.record_command("ss -tuln", &["ss".into()], 0);
    assert!(p
        .achievements
        .iter()
        .any(|a| a.id == "network_investigator"));

    // package_curator & sys_administrator
    p.record_command(
        "sudo systemctl status nginx",
        &["sudo".into(), "systemctl".into()],
        0,
    );
    p.record_command("chmod +x a.sh", &["chmod".into()], 0);
    p.record_package_operation();
    assert!(p.achievements.iter().any(|a| a.id == "sys_administrator"));
    p.record_package_operation();
    p.record_package_operation();
    assert!(p.achievements.iter().any(|a| a.id == "package_curator"));

    // linux_troubleshooter: 3 troubleshooting completions
    for id in ["ts-1", "ts-2", "ts-3"] {
        p.record_troubleshooting_complete(id, id, "Beginner", 30, 0, 100, &[]);
    }
    assert!(p
        .achievements
        .iter()
        .any(|a| a.id == "linux_troubleshooter"));

    // daily_mission_3: 3 daily mission completions
    for (date, mid) in [
        ("2026-12-01", "dm-01"),
        ("2026-12-02", "dm-02"),
        ("2026-12-03", "dm-03"),
    ] {
        let m = find_daily_mission(mid).unwrap();
        p.record_daily_mission_complete(date, m, 30);
    }
    assert!(p.achievements.iter().any(|a| a.id == "daily_mission_3"));

    // Re-running commands must never create duplicate achievements
    let count_before = p.achievements.len();
    p.record_command("ls", &["ls".into()], 0);
    p.record_package_operation();
    assert_eq!(p.achievements.len(), count_before);
}
