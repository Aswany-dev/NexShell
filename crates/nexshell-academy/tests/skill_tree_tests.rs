use std::collections::{BTreeMap, BTreeSet, VecDeque};

use nexshell_academy::{
    evaluate_skill_tree, skill_tree_catalog, LessonCatalog, SkillStatus, SkillTier, UserProgress,
};

#[test]
fn skill_tree_has_23_nodes_across_four_tiers_and_is_acyclic_dag() {
    let nodes = skill_tree_catalog();
    assert_eq!(nodes.len(), 23, "expected 23 skill tree nodes");

    let mut ids = BTreeSet::new();
    let mut tier_counts: BTreeMap<SkillTier, usize> = BTreeMap::new();
    for n in nodes {
        assert!(ids.insert(n.id.as_str()), "duplicate skill id {}", n.id);
        *tier_counts.entry(n.tier).or_insert(0) += 1;
    }

    assert_eq!(tier_counts.get(&SkillTier::Foundations), Some(&4));
    assert_eq!(tier_counts.get(&SkillTier::Intermediate), Some(&6));
    assert_eq!(tier_counts.get(&SkillTier::Advanced), Some(&7));
    assert_eq!(tier_counts.get(&SkillTier::Professional), Some(&6));

    // Kahn's topological sort verifying acyclic DAG and valid prereq IDs
    let mut in_deg: BTreeMap<&str, usize> = BTreeMap::new();
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for n in nodes {
        in_deg.entry(n.id.as_str()).or_insert(0);
        for p in &n.prerequisites {
            assert!(
                ids.contains(p.as_str()),
                "node {} references unknown prerequisite {}",
                n.id,
                p
            );
            *in_deg.entry(n.id.as_str()).or_insert(0) += 1;
            adj.entry(p.as_str()).or_default().push(n.id.as_str());
        }
    }

    let mut q: VecDeque<&str> = in_deg
        .iter()
        .filter(|(_, &d)| d == 0)
        .map(|(&id, _)| id)
        .collect();
    let mut visited = 0usize;
    while let Some(u) = q.pop_front() {
        visited += 1;
        if let Some(nbrs) = adj.get(u) {
            for &v in nbrs {
                let entry = in_deg.get_mut(v).unwrap();
                *entry -= 1;
                if *entry == 0 {
                    q.push_back(v);
                }
            }
        }
    }
    assert_eq!(visited, nodes.len(), "skill tree must be an acyclic DAG");
}

#[test]
fn skill_tree_references_only_existing_lessons_scenarios_and_troubleshooting_ids() {
    let mut catalog = LessonCatalog::new(None);
    let lesson_ids: BTreeSet<String> = catalog
        .all_lessons()
        .expect("lessons")
        .into_iter()
        .map(|l| l.id)
        .collect();
    let scenario_ids: BTreeSet<String> = catalog
        .scenarios()
        .expect("scenarios")
        .into_iter()
        .map(|s| s.id)
        .collect();
    let ts_ids: BTreeSet<String> = catalog
        .troubleshooting_scenarios()
        .expect("troubleshooting")
        .into_iter()
        .map(|t| t.id)
        .collect();

    for n in skill_tree_catalog() {
        for lid in &n.lesson_ids {
            assert!(
                lesson_ids.contains(lid),
                "node {} references unknown lesson {}",
                n.id,
                lid
            );
        }
        for sid in &n.scenario_ids {
            assert!(
                scenario_ids.contains(sid),
                "node {} references unknown scenario {}",
                n.id,
                sid
            );
        }
        for tid in &n.troubleshooting_ids {
            assert!(
                ts_ids.contains(tid),
                "node {} references unknown troubleshooting scenario {}",
                n.id,
                tid
            );
        }
    }
}

#[test]
fn fresh_user_locks_higher_tiers_and_mastery_unlocks_dependents_while_preserving_progress() {
    let mut catalog = LessonCatalog::new(None);
    let mut progress = UserProgress::default();

    let initial = evaluate_skill_tree(&progress, &mut catalog);
    let by_id = |snap: &nexshell_academy::SkillTreeSnapshot, id: &str| {
        snap.nodes.iter().find(|n| n.id == id).unwrap().clone()
    };

    assert_eq!(
        by_id(&initial, "sk-term-basics").status,
        SkillStatus::Available
    );
    assert_eq!(by_id(&initial, "sk-fs-nav").status, SkillStatus::Locked);
    assert_eq!(
        by_id(&initial, "sk-permissions").status,
        SkillStatus::Locked
    );
    assert_eq!(
        by_id(&initial, "sk-server-admin").status,
        SkillStatus::Locked
    );

    // Master Foundations (l1-intro, l1-nav, t4-paths-globs, l1-files, l2-manip, l2-links, ts-*)
    for lid in [
        "l1-intro",
        "l1-nav",
        "t4-paths-globs",
        "l1-files",
        "l2-manip",
        "l2-links",
    ] {
        progress.completed_lessons.insert(lid.to_string());
    }
    progress
        .completed_troubleshooting
        .insert("ts-broken-config-symlink".to_string());
    progress
        .completed_troubleshooting
        .insert("ts-missing-app-config".to_string());
    // Also complete a later skill directly to ensure existing progress is preserved
    progress.completed_lessons.insert("l3-users".to_string());
    progress
        .completed_challenges
        .insert("ch-user-permissions".to_string());
    progress
        .completed_troubleshooting
        .insert("ts-ownership-lockout".to_string());

    let updated = evaluate_skill_tree(&progress, &mut catalog);
    assert_eq!(
        by_id(&updated, "sk-term-basics").status,
        SkillStatus::Mastered
    );
    assert_eq!(by_id(&updated, "sk-fs-nav").status, SkillStatus::Mastered);
    assert_eq!(by_id(&updated, "sk-file-ops").status, SkillStatus::Mastered);
    // Intermediate dependents unlock!
    assert_eq!(
        by_id(&updated, "sk-permissions").status,
        SkillStatus::Available
    );
    assert_eq!(
        by_id(&updated, "sk-basic-cmds").status,
        SkillStatus::Available
    );
    // Preserved mastery even though prereq sk-permissions is not yet mastered!
    assert_eq!(
        by_id(&updated, "sk-users-groups").status,
        SkillStatus::Mastered
    );
}
