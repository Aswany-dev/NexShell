use std::collections::BTreeSet;

use chrono::{Duration, TimeZone, Utc};
use nexshell_academy::{
    apply_setup, concept_catalog, find_command_ref, find_question, question_bank, verify_checks,
    ConceptMastery, LessonCatalog, RetentionState, ReviewQuestionType, UserProgress,
    DEFAULT_SCHEDULE_DAYS,
};
use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;
use tempfile::tempdir;

#[test]
fn question_bank_integrity_commands_lessons_and_mini_tasks_pass_in_real_shell() {
    let mut catalog = LessonCatalog::new(None);
    let lessons = catalog.all_lessons().unwrap();
    let lesson_ids: BTreeSet<String> = lessons.iter().map(|l| l.id.clone()).collect();

    let concepts = concept_catalog();
    assert!(
        concepts.len() >= 35,
        "Expected broad concept coverage across Linux curriculum"
    );
    let mut concept_ids = BTreeSet::new();
    for c in concepts {
        assert!(
            concept_ids.insert(c.concept_id),
            "Duplicate concept_id: {}",
            c.concept_id
        );
        assert!(
            find_command_ref(c.command).is_some(),
            "Concept command '{}' must exist in NexShell command registry",
            c.command
        );
        assert!(
            lesson_ids.contains(c.introduced_in_lesson),
            "Concept '{}' references unknown lesson '{}'",
            c.concept_id,
            c.introduced_in_lesson
        );
    }

    let bank = question_bank();
    assert!(
        bank.len() >= 45,
        "Expected rich question bank, got {}",
        bank.len()
    );

    // Ensure all 5 question types are represented.
    let mut seen_types = BTreeSet::new();
    let mut qids = BTreeSet::new();
    for q in &bank {
        assert!(qids.insert(q.id.clone()), "Duplicate question id: {}", q.id);
        assert!(
            concept_ids.contains(q.concept_id.as_str()),
            "Question '{}' references unknown concept '{}'",
            q.id,
            q.concept_id
        );
        assert!(
            lesson_ids.contains(&q.introduced_in_lesson),
            "Question '{}' references unknown lesson '{}'",
            q.id,
            q.introduced_in_lesson
        );
        assert!(!q.prompt.trim().is_empty());
        assert!(!q.explanation.trim().is_empty());
        assert!(!q.reminder.trim().is_empty());
        assert!(!q.example_command.trim().is_empty());
        seen_types.insert(format!("{:?}", q.question_type));

        if q.question_type == ReviewQuestionType::PracticalMiniTask {
            let sol = q
                .solution_command
                .as_deref()
                .expect("Mini-task must include a verified solution_command");
            assert!(
                !q.checks.is_empty(),
                "Mini-task '{}' must define verification checks",
                q.id
            );
            let mut session = ShellSession::new(DistroId::Ubuntu);
            apply_setup(&mut session, &q.setup_vfs);
            let exec = session.execute(sol);
            let report = verify_checks(&session, &exec, &q.checks);
            assert!(
                report.passed,
                "Mini-task '{}' solution '{}' failed verification: {:?}",
                q.id, sol, report.checks
            );
        } else {
            assert!(
                q.options.len() >= 4,
                "Question '{}' should have 4 clear choices",
                q.id
            );
            let idx = q
                .correct_index
                .expect("Non-mini-task question must have correct_index");
            assert!(
                idx < q.options.len(),
                "Question '{}' correct_index {} out of bounds",
                q.id,
                idx
            );
        }
    }
    assert_eq!(
        seen_types.len(),
        5,
        "All 5 review question types must be present in question bank: {:?}",
        seen_types
    );
}

#[test]
fn never_asks_unlearned_or_current_lesson_concepts_and_triggers_in_next_lesson() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 1, 10, 0, 0).unwrap();
    let mut state = RetentionState::default();

    // No learned concepts -> no review prompt
    assert!(state
        .select_review(
            Some("l1-nav"),
            &["pwd".into(), "ls".into(), "cd".into()],
            t0,
            false
        )
        .is_none());

    // Complete l1-nav (pwd, ls, cd)
    let added =
        state.record_lesson_learned("l1-nav", &["pwd".into(), "ls".into(), "cd".into()], t0);
    assert_eq!(added.len(), 3);

    // Still inside l1-nav -> must NOT ask about l1-nav commands!
    assert!(state
        .select_review(
            Some("l1-nav"),
            &["pwd".into(), "ls".into(), "cd".into()],
            t0,
            false
        )
        .is_none());

    // Move to next lesson l1-files (mkdir, touch, echo) -> surprise review MUST trigger for pwd/ls/cd!
    let prompt = state
        .select_review(
            Some("l1-files"),
            &["mkdir".into(), "touch".into(), "echo".into()],
            t0,
            false,
        )
        .expect("Expected next-lesson surprise review for previously learned concepts");
    assert!(
        ["cmd:pwd", "cmd:ls", "cmd:cd"].contains(&prompt.question.concept_id.as_str()),
        "Expected concept from l1-nav, got {}",
        prompt.question.concept_id
    );
    assert!(prompt.is_surprise);
}

#[test]
fn spaced_repetition_intervals_adapt_for_confident_hesitant_and_incorrect_answers() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 1, 10, 0, 0).unwrap();
    let mut state = RetentionState::default();
    state.record_lesson_learned("l1-nav", &["pwd".into()], t0);

    let q_pwd = find_question("q-pwd-mc-1").unwrap();

    // 1st review: Confident correct -> schedule advances from step 0 (next lesson) to step 1 (1 day)
    let r1 = state.record_review(&q_pwd, true, false, t0);
    assert!(r1.correct);
    assert_eq!(r1.interval_days, DEFAULT_SCHEDULE_DAYS[1]); // 1 day
    assert_eq!(r1.new_mastery, ConceptMastery::Learning);
    assert_eq!(r1.xp_earned, 15);
    assert!(!state.concepts["cmd:pwd"].is_due(t0 + Duration::hours(12), Some("l1-files")));
    assert!(state.concepts["cmd:pwd"].is_due(t0 + Duration::days(1), Some("l1-files")));

    // 2nd review: Confident correct at day 1 -> advances to 3 days, Developing mastery
    let t1 = t0 + Duration::days(1);
    let r2 = state.record_review(&q_pwd, true, false, t1);
    assert_eq!(r2.interval_days, DEFAULT_SCHEDULE_DAYS[2]); // 3 days
    assert_eq!(r2.new_mastery, ConceptMastery::Developing);

    // 3rd review: Hesitant correct at day 4 -> grows more cautiously than confident jump (7d)
    let t2 = t1 + Duration::days(3);
    let r3 = state.record_review(&q_pwd, true, true, t2);
    assert!(r3.correct && r3.hesitant);
    assert!(
        r3.interval_days > 3 && r3.interval_days < DEFAULT_SCHEDULE_DAYS[3],
        "Hesitant review should grow more cautiously than 7d, got {}d",
        r3.interval_days
    );
    assert!(r3.xp_earned > 0 && r3.xp_earned < 15);

    // 4th review: Confident correct -> jumps to 7 days -> Proficient
    let t3 = t2 + Duration::days(r3.interval_days as i64);
    let r4 = state.record_review(&q_pwd, true, false, t3);
    assert_eq!(r4.interval_days, DEFAULT_SCHEDULE_DAYS[3]); // 7 days
    assert_eq!(r4.new_mastery, ConceptMastery::Proficient);

    // 5th & 6th reviews: Confident -> 14 days & 30 days -> Mastered
    let t4 = t3 + Duration::days(7);
    let r5 = state.record_review(&q_pwd, true, false, t4);
    assert_eq!(r5.interval_days, DEFAULT_SCHEDULE_DAYS[4]); // 14 days
    let t5 = t4 + Duration::days(14);
    let r6 = state.record_review(&q_pwd, true, false, t5);
    assert_eq!(r6.interval_days, DEFAULT_SCHEDULE_DAYS[5]); // 30 days
    assert_eq!(r6.new_mastery, ConceptMastery::Mastered);

    // Incorrect answer later -> shortens interval and flags needs_practice
    let t6 = t5 + Duration::days(30);
    let r_wrong = state.record_review(&q_pwd, false, false, t6);
    assert!(!r_wrong.correct);
    assert_eq!(r_wrong.xp_earned, 0);
    assert!(r_wrong.needs_practice);
    assert!(
        r_wrong.interval_days <= 1,
        "Incorrect review should shorten interval drastically, got {}d",
        r_wrong.interval_days
    );
    assert_eq!(state.review_streak, 0);

    // Repeated mistake -> immediately due on next lesson
    let r_wrong2 = state.record_review(&q_pwd, false, false, t6 + Duration::days(1));
    assert_eq!(r_wrong2.interval_days, 0);
    assert!(state.concepts["cmd:pwd"].due_on_next_lesson);
}

#[test]
fn repeated_mistakes_get_priority_and_duplicate_questions_are_avoided() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 1, 10, 0, 0).unwrap();
    let mut state = RetentionState::default();
    state.record_lesson_learned("l1-nav", &["pwd".into(), "ls".into(), "cd".into()], t0);

    // Fail `cmd:ls` twice -> needs_practice + high priority
    let q_ls_1 = find_question("q-ls-cmd-1").unwrap();
    state.record_review(&q_ls_1, false, false, t0);
    state.record_review(&q_ls_1, false, false, t0 + Duration::minutes(1));

    // Even after answering `q-ls-cmd-1`, the next review for `cmd:ls` should pick its *other* variant (`q-ls-mistake-1`)
    // instead of repeating `q-ls-cmd-1` consecutively!
    let next_for_ls = state
        .select_review(
            Some("l1-files"),
            &["mkdir".into(), "touch".into(), "echo".into()],
            t0 + Duration::minutes(5),
            false,
        )
        .unwrap();
    assert_eq!(next_for_ls.question.concept_id, "cmd:ls");
    assert_ne!(
        next_for_ls.question.id, q_ls_1.id,
        "Should avoid immediately repeating the same question variant"
    );

    // Postponing `cmd:ls` during `l1-files` skips it for `l1-files` while keeping it due for `l1-reading`
    assert!(state.postpone("cmd:ls", Some("l1-files")));
    let next_in_same_lesson = state
        .select_review(
            Some("l1-files"),
            &["mkdir".into(), "touch".into(), "echo".into()],
            t0 + Duration::minutes(6),
            false,
        )
        .unwrap();
    assert_ne!(next_in_same_lesson.question.concept_id, "cmd:ls");

    // In the next lesson (`l1-reading`), postponed `cmd:ls` is still due & prioritized!
    let next_in_later_lesson = state
        .select_review(
            Some("l1-reading"),
            &["cat".into(), "head".into(), "tail".into()],
            t0 + Duration::minutes(10),
            false,
        )
        .unwrap();
    assert_eq!(next_in_later_lesson.question.concept_id, "cmd:ls");
}

#[test]
fn legacy_and_corrupted_retention_progress_files_migrate_without_data_loss() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("progress.json");

    // 1. Legacy v1.0.0 progress.json with NO `retention` field
    let mut legacy = UserProgress {
        xp: 420,
        current_streak: 4,
        ..Default::default()
    };
    legacy.completed_lessons.insert("l1-nav".into());
    let mut val = serde_json::to_value(&legacy).unwrap();
    val.as_object_mut().unwrap().remove("retention");
    std::fs::write(&path, serde_json::to_vec_pretty(&val).unwrap()).unwrap();

    let mut loaded = UserProgress::load_from_file(&path).unwrap();
    assert_eq!(loaded.xp, 420);
    assert_eq!(loaded.current_streak, 4);
    assert!(loaded.completed_lessons.contains("l1-nav"));
    assert!(loaded.retention.concepts.is_empty());

    // Backfill completed lessons safely
    let mut catalog = LessonCatalog::new(None);
    let all_lessons = catalog.all_lessons().unwrap();
    let added = loaded.retention.sync_completed_lessons(
        &loaded.completed_lessons,
        &all_lessons,
        Utc::now(),
    );
    assert_eq!(added, 3);
    assert!(loaded.retention.concepts.contains_key("cmd:pwd"));

    // 2. Corrupted `retention` field must NOT break progress loading or erase XP/lessons
    let mut corrupted = serde_json::to_value(&loaded).unwrap();
    corrupted.as_object_mut().unwrap().insert(
        "retention".into(),
        serde_json::json!("not-an-object-corrupted"),
    );
    std::fs::write(&path, serde_json::to_vec_pretty(&corrupted).unwrap()).unwrap();

    let recovered = UserProgress::load_from_file(&path).unwrap();
    assert_eq!(recovered.xp, 420);
    assert_eq!(recovered.current_streak, 4);
    assert!(recovered.completed_lessons.contains("l1-nav"));
    assert_eq!(
        recovered.retention.schedule_days,
        DEFAULT_SCHEDULE_DAYS.to_vec()
    );
}
