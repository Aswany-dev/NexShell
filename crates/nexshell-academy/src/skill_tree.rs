use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::loader::LessonCatalog;
use crate::progress::UserProgress;

const SKILL_TREE_JSON: &str = include_str!("../../../content/skills/skill_tree.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillTier {
    Foundations,
    Intermediate,
    Advanced,
    Professional,
}

impl SkillTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            SkillTier::Foundations => "foundations",
            SkillTier::Intermediate => "intermediate",
            SkillTier::Advanced => "advanced",
            SkillTier::Professional => "professional",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            SkillTier::Foundations => "Foundations",
            SkillTier::Intermediate => "Intermediate",
            SkillTier::Advanced => "Advanced",
            SkillTier::Professional => "Professional",
        }
    }

    pub fn all() -> [SkillTier; 4] {
        [
            SkillTier::Foundations,
            SkillTier::Intermediate,
            SkillTier::Advanced,
            SkillTier::Professional,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillNodeDef {
    pub id: String,
    pub title: String,
    pub tier: SkillTier,
    pub summary: String,
    #[serde(default)]
    pub prerequisites: Vec<String>,
    #[serde(default)]
    pub lesson_ids: Vec<String>,
    #[serde(default)]
    pub scenario_ids: Vec<String>,
    #[serde(default)]
    pub troubleshooting_ids: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillStatus {
    Locked,
    Available,
    InProgress,
    Mastered,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillActionItem {
    /// "lesson" | "challenge" | "troubleshoot"
    pub kind: String,
    pub id: String,
    pub title: String,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillCommandEvidence {
    pub command: String,
    pub practiced: bool,
    pub executions: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillNodeView {
    pub id: String,
    pub title: String,
    pub tier: SkillTier,
    pub summary: String,
    pub status: SkillStatus,
    pub progress_pct: u32,
    pub mastered_items: usize,
    pub total_items: usize,
    pub prerequisites: Vec<String>,
    pub unmet_prerequisites: Vec<String>,
    pub dependents: Vec<String>,
    pub actions: Vec<SkillActionItem>,
    pub command_evidence: Vec<SkillCommandEvidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillEdge {
    pub from: String,
    pub to: String,
    pub satisfied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillTierSummary {
    pub tier: SkillTier,
    pub label: String,
    pub total: usize,
    pub mastered: usize,
    pub available: usize,
    pub in_progress: usize,
    pub locked: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillTreeSnapshot {
    pub total_skills: usize,
    pub mastered_skills: usize,
    pub available_skills: usize,
    pub in_progress_skills: usize,
    pub locked_skills: usize,
    pub overall_pct: u32,
    pub tiers: Vec<SkillTierSummary>,
    pub nodes: Vec<SkillNodeView>,
    pub edges: Vec<SkillEdge>,
}

pub fn skill_tree_catalog() -> &'static [SkillNodeDef] {
    static CATALOG: OnceLock<Vec<SkillNodeDef>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str::<Vec<SkillNodeDef>>(SKILL_TREE_JSON)
            .expect("embedded skill_tree.json must be valid JSON")
    })
}

/// Evaluates the embedded skill tree DAG against live `UserProgress` and `LessonCatalog`.
/// Preserves existing mastery: nodes with >=80% progress or all lessons+labs done stay `Mastered`
/// even if earlier prerequisites were skipped.
pub fn evaluate_skill_tree(
    progress: &UserProgress,
    catalog: &mut LessonCatalog,
) -> SkillTreeSnapshot {
    let defs = skill_tree_catalog();

    let lesson_titles: BTreeMap<String, String> = catalog
        .all_lessons()
        .unwrap_or_default()
        .into_iter()
        .map(|l| (l.id, l.title))
        .collect();
    let scenario_titles: BTreeMap<String, String> = catalog
        .scenarios()
        .unwrap_or_default()
        .into_iter()
        .map(|s| (s.id, s.title))
        .collect();
    let ts_titles: BTreeMap<String, String> = catalog
        .troubleshooting_scenarios()
        .unwrap_or_default()
        .into_iter()
        .map(|t| (t.id, t.title))
        .collect();

    // Reverse dependency map (prereq -> dependents)
    let mut dependents_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for d in defs {
        for p in &d.prerequisites {
            dependents_map
                .entry(p.clone())
                .or_default()
                .push(d.id.clone());
        }
    }

    // First pass: calculate raw progress & mastered set (preserving already-mastered nodes)
    struct RawEval {
        progress_pct: u32,
        mastered_items: usize,
        total_items: usize,
        actions: Vec<SkillActionItem>,
        command_evidence: Vec<SkillCommandEvidence>,
        is_mastered: bool,
    }

    let mut raw_by_id: BTreeMap<String, RawEval> = BTreeMap::new();
    let mut mastered_ids: BTreeSet<String> = BTreeSet::new();

    for d in defs {
        let mut actions = Vec::new();
        let mut completed_labs_or_lessons = 0usize;
        let mut total_labs_or_lessons = 0usize;

        for lid in &d.lesson_ids {
            let done = progress.completed_lessons.contains(lid);
            if done {
                completed_labs_or_lessons += 1;
            }
            total_labs_or_lessons += 1;
            actions.push(SkillActionItem {
                kind: "lesson".into(),
                id: lid.clone(),
                title: lesson_titles
                    .get(lid)
                    .cloned()
                    .unwrap_or_else(|| lid.clone()),
                completed: done,
            });
        }
        for sid in &d.scenario_ids {
            let done = progress.completed_challenges.contains(sid);
            if done {
                completed_labs_or_lessons += 1;
            }
            total_labs_or_lessons += 1;
            actions.push(SkillActionItem {
                kind: "challenge".into(),
                id: sid.clone(),
                title: scenario_titles
                    .get(sid)
                    .cloned()
                    .unwrap_or_else(|| sid.clone()),
                completed: done,
            });
        }
        for tid in &d.troubleshooting_ids {
            let done = progress.completed_troubleshooting.contains(tid);
            if done {
                completed_labs_or_lessons += 1;
            }
            total_labs_or_lessons += 1;
            actions.push(SkillActionItem {
                kind: "troubleshoot".into(),
                id: tid.clone(),
                title: ts_titles.get(tid).cloned().unwrap_or_else(|| tid.clone()),
                completed: done,
            });
        }

        let mut command_evidence = Vec::with_capacity(d.commands.len());
        let mut practiced_cmds = 0usize;
        for cmd in &d.commands {
            let stats = progress.command_mastery.get(cmd);
            let executions = stats.map(|s| s.executions).unwrap_or(0);
            let practiced = stats.is_some_and(|s| s.successes >= 1 || s.exercises_passed >= 1);
            if practiced {
                practiced_cmds += 1;
            }
            command_evidence.push(SkillCommandEvidence {
                command: cmd.clone(),
                practiced,
                executions,
            });
        }

        let total_items = total_labs_or_lessons + d.commands.len();
        let mastered_items = completed_labs_or_lessons + practiced_cmds;
        let progress_pct = if total_items == 0 {
            0
        } else {
            (((mastered_items as f32) / (total_items as f32)) * 100.0).round() as u32
        };

        let all_lessons_and_labs_done =
            total_labs_or_lessons > 0 && completed_labs_or_lessons == total_labs_or_lessons;
        let is_mastered = progress_pct >= 80 || all_lessons_and_labs_done;
        if is_mastered {
            mastered_ids.insert(d.id.clone());
        }

        raw_by_id.insert(
            d.id.clone(),
            RawEval {
                progress_pct,
                mastered_items,
                total_items,
                actions,
                command_evidence,
                is_mastered,
            },
        );
    }

    // Second pass: resolve statuses, edges, and summary counters
    let mut nodes = Vec::with_capacity(defs.len());
    let mut edges = Vec::new();
    let mut tier_counts: BTreeMap<SkillTier, (usize, usize, usize, usize, usize)> = BTreeMap::new();
    for tier in SkillTier::all() {
        tier_counts.insert(tier, (0, 0, 0, 0, 0));
    }

    let mut mastered_skills = 0usize;
    let mut available_skills = 0usize;
    let mut in_progress_skills = 0usize;
    let mut locked_skills = 0usize;

    for d in defs {
        let raw = raw_by_id.remove(&d.id).expect("raw eval present");
        let unmet_prerequisites: Vec<String> = d
            .prerequisites
            .iter()
            .filter(|pid| !mastered_ids.contains(*pid))
            .cloned()
            .collect();

        for p in &d.prerequisites {
            edges.push(SkillEdge {
                from: p.clone(),
                to: d.id.clone(),
                satisfied: mastered_ids.contains(p),
            });
        }

        let status = if raw.is_mastered {
            SkillStatus::Mastered
        } else if unmet_prerequisites.is_empty() {
            if raw.progress_pct > 0 {
                SkillStatus::InProgress
            } else {
                SkillStatus::Available
            }
        } else {
            SkillStatus::Locked
        };

        let tc = tier_counts.entry(d.tier).or_insert((0, 0, 0, 0, 0));
        tc.0 += 1;
        match status {
            SkillStatus::Mastered => {
                mastered_skills += 1;
                tc.1 += 1;
            }
            SkillStatus::Available => {
                available_skills += 1;
                tc.2 += 1;
            }
            SkillStatus::InProgress => {
                in_progress_skills += 1;
                tc.3 += 1;
            }
            SkillStatus::Locked => {
                locked_skills += 1;
                tc.4 += 1;
            }
        }

        nodes.push(SkillNodeView {
            id: d.id.clone(),
            title: d.title.clone(),
            tier: d.tier,
            summary: d.summary.clone(),
            status,
            progress_pct: raw.progress_pct,
            mastered_items: raw.mastered_items,
            total_items: raw.total_items,
            prerequisites: d.prerequisites.clone(),
            unmet_prerequisites,
            dependents: dependents_map.remove(&d.id).unwrap_or_default(),
            actions: raw.actions,
            command_evidence: raw.command_evidence,
        });
    }

    let total_skills = nodes.len();
    let overall_pct = if total_skills == 0 {
        0
    } else {
        let sum_pct: u32 = nodes.iter().map(|n| n.progress_pct).sum();
        sum_pct / total_skills as u32
    };

    let tiers = SkillTier::all()
        .into_iter()
        .map(|tier| {
            let (total, mastered, available, in_progress, locked) =
                tier_counts.get(&tier).copied().unwrap_or((0, 0, 0, 0, 0));
            SkillTierSummary {
                tier,
                label: tier.label().to_string(),
                total,
                mastered,
                available,
                in_progress,
                locked,
            }
        })
        .collect();

    SkillTreeSnapshot {
        total_skills,
        mastered_skills,
        available_skills,
        in_progress_skills,
        locked_skills,
        overall_pct,
        tiers,
        nodes,
        edges,
    }
}
