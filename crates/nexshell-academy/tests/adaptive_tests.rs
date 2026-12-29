use chrono::{Duration, Utc};
use nexshell_academy::{
    build_adaptive_profile, classify_mistake, AdaptiveTier, LessonCatalog, UserProgress,
};

#[test]
fn classify_mistake_covers_all_eight_categories() {
    assert_eq!(
        classify_mistake("chmod: file: Permission denied", None),
        "permission_denied"
    );
    assert_eq!(
        classify_mistake("chown: Operation not permitted", None),
        "permission_denied"
    );
    assert_eq!(
        classify_mistake("cat: missing.txt: No such file or directory", None),
        "path_not_found"
    );
    assert_eq!(
        classify_mistake("ls: invalid option -- 'Z'", None),
        "invalid_flag"
    );
    assert_eq!(
        classify_mistake("lss: command not found", None),
        "typo_or_unknown"
    );
    assert_eq!(
        classify_mistake("bash: syntax error: unexpected token", None),
        "syntax_or_quoting"
    );
    assert_eq!(
        classify_mistake("cat: /etc: Is a directory", None),
        "directory_mismatch"
    );
    assert_eq!(
        classify_mistake("Failed to start nginx.service: Unit not found", None),
        "service_or_process"
    );
    assert_eq!(
        classify_mistake("Unit foo.service could not be found.", None),
        "service_or_process"
    );
    assert_eq!(classify_mistake("something unexpected", None), "other");
}

#[test]
fn repeat_mistakes_soften_tier_without_removing_xp_and_close_retention_loop() {
    let mut catalog = LessonCatalog::new(None);
    let tracks = catalog.tracks().expect("tracks");
    let scenarios = catalog.scenarios().expect("scenarios");
    let troubleshooting = catalog
        .troubleshooting_scenarios()
        .expect("troubleshooting");

    let mut progress = UserProgress {
        xp: 250,
        ..Default::default()
    };
    progress.record_lesson_concepts("l2-perms", &["chmod".to_string()]);
    assert!(progress.retention.concepts.contains_key("cmd:chmod"));
    assert!(!progress.retention.concepts["cmd:chmod"].needs_practice);

    // Simulate repeated failed chmod commands
    for _ in 0..5 {
        progress.record_command("chmod 777 /root/x", &["chmod".into()], 1);
        progress.record_terminal_mistake(
            "chmod",
            "permission_denied",
            "Permission boundary hit",
            Some("l2-perms"),
        );
    }

    assert!(
        progress.xp >= 250,
        "mistakes must never punish or remove XP (got {})",
        progress.xp
    );
    assert_eq!(
        progress.mistake_counts.get("permission_denied").copied(),
        Some(5)
    );
    assert_eq!(progress.recent_mistakes.len(), 5);
    assert!(
        progress.adaptive_difficulty_score < 0.38,
        "score should soften below 0.38, got {}",
        progress.adaptive_difficulty_score
    );
    assert!(
        progress.retention.concepts["cmd:chmod"].needs_practice,
        "repeat mistakes should flag learned retention concept for practice"
    );
    assert!(progress.retention.concepts["cmd:chmod"].due_on_next_lesson);

    let profile =
        build_adaptive_profile(&progress, &tracks, &scenarios, &troubleshooting, Utc::now());
    assert_eq!(profile.tier, AdaptiveTier::Supportive);
    assert_eq!(
        profile.top_mistake_category.as_deref(),
        Some("permission_denied")
    );
    assert!(!profile.struggle_spots.is_empty());
    assert!(!profile.recommendations.is_empty());
}

#[test]
fn strong_performance_and_zero_hint_solves_reach_stretch_tier() {
    let mut catalog = LessonCatalog::new(None);
    let tracks = catalog.tracks().expect("tracks");
    let scenarios = catalog.scenarios().expect("scenarios");
    let troubleshooting = catalog
        .troubleshooting_scenarios()
        .expect("troubleshooting");

    let mut progress = UserProgress::default();
    for lid in ["l1-intro", "l1-nav", "l1-files", "l1-reading"] {
        progress.completed_lessons.insert(lid.to_string());
    }
    for i in 0..12 {
        progress.record_command(&format!("ls -la /tmp/{}", i), &["ls".into()], 0);
    }
    for i in 0..5 {
        progress.record_exercise_completion(&format!("ex-{}", i), 20, &["ls".into()]);
    }
    progress.record_troubleshooting_complete(
        "ts-locked-deploy-script",
        "Locked deploy script",
        "Beginner",
        45,
        0,
        100,
        &["chmod".into()],
    );
    progress.record_learning_time(300);

    let profile =
        build_adaptive_profile(&progress, &tracks, &scenarios, &troubleshooting, Utc::now());
    assert_eq!(profile.tier, AdaptiveTier::Stretch);
    assert_eq!(profile.recommended_difficulty, "Advanced");
    assert_eq!(profile.learning_minutes, 5);
    assert!(
        profile
            .recommendations
            .iter()
            .any(|r| r.kind == "troubleshoot"),
        "stretch learners should receive unguided troubleshooting recommendation"
    );
}

#[test]
fn forgetting_urgency_increases_over_time_and_with_needs_practice() {
    let now = Utc::now();
    let mut progress = UserProgress::default();
    progress.record_lesson_concepts("l1-files", &["cp".to_string()]);
    let cp = progress.retention.concepts.get_mut("cmd:cp").unwrap();
    cp.due_on_next_lesson = false;
    cp.interval_days = 7;
    cp.last_reviewed_at = Some((now - Duration::hours(6)).to_rfc3339());
    let u_fresh = cp.forgetting_urgency(now);

    cp.needs_practice = true;
    let u_flagged = cp.forgetting_urgency(now);
    assert!(
        u_flagged > u_fresh,
        "needs_practice should boost urgency ({u_flagged} vs {u_fresh})"
    );

    cp.needs_practice = false;
    cp.last_reviewed_at = Some((now - Duration::days(10)).to_rfc3339());
    let u_old = cp.forgetting_urgency(now);
    assert!(
        u_old > u_fresh,
        "older review should have higher urgency ({u_old} vs {u_fresh})"
    );
}

#[test]
fn legacy_progress_json_deserializes_with_adaptive_defaults() {
    let legacy = r#"{
        "version": 1,
        "xp": 120,
        "current_streak": 2,
        "longest_streak": 4,
        "completed_lessons": ["l1-intro"],
        "completed_exercises": [],
        "completed_challenges": [],
        "passed_assessments": []
    }"#;
    let progress: UserProgress = serde_json::from_str(legacy).expect("legacy progress should load");
    assert_eq!(progress.xp, 120);
    assert!(progress.mistake_counts.is_empty());
    assert!(progress.recent_mistakes.is_empty());
    assert_eq!(progress.learning_seconds, 0);
    assert!((progress.adaptive_difficulty_score - 0.5).abs() < 0.01);
}
