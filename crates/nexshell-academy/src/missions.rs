use std::collections::BTreeMap;
use std::sync::OnceLock;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::progress::UserProgress;
use crate::schema::{CheckRule, VfsSetupAction};

/// Embedded definition of a validated Daily Linux Mission.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyMissionDef {
    pub id: String,
    pub title: String,
    pub difficulty: String,
    pub category: String,
    pub scenario_context: String,
    pub prompt: String,
    pub concept_brief: String,
    pub hints: Vec<String>,
    pub commands_covered: Vec<String>,
    pub target_secs: u64,
    pub xp: u32,
    pub bonus_xp: u32,
    #[serde(default)]
    pub setup_vfs: Vec<VfsSetupAction>,
    pub checks: Vec<CheckRule>,
    pub solution_commands: Vec<String>,
}

/// Persistent completion entry for a daily mission on a specific YYYY-MM-DD date.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyMissionCompletion {
    pub mission_id: String,
    pub date: String,
    pub duration_secs: u64,
    pub beat_speed_target: bool,
    pub xp_earned: u32,
}

/// Persistent user state for daily missions and mission streak tracking.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DailyMissionState {
    #[serde(default)]
    pub completions_by_date: BTreeMap<String, Vec<DailyMissionCompletion>>,
    #[serde(default)]
    pub mission_streak: u32,
    #[serde(default)]
    pub longest_mission_streak: u32,
    #[serde(default)]
    pub last_completed_date: Option<String>,
    #[serde(default)]
    pub total_completed: u32,
}

/// Public card DTO sent to the UI (excludes solution commands).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyMissionCard {
    pub id: String,
    pub title: String,
    pub difficulty: String,
    pub category: String,
    pub scenario_context: String,
    pub prompt: String,
    pub concept_brief: String,
    pub commands_covered: Vec<String>,
    pub hint_count: usize,
    pub target_secs: u64,
    pub xp: u32,
    pub bonus_xp: u32,
    pub completed_today: bool,
    pub beat_speed_target: bool,
    pub needs_intro_brief: bool,
}

/// Snapshot of the user's daily mission rotation and streak state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyMissionsSnapshot {
    pub date: String,
    pub missions: Vec<DailyMissionCard>,
    pub completed_today_count: usize,
    pub mission_streak: u32,
    pub longest_mission_streak: u32,
    pub total_completed: u32,
}

static MISSIONS_CACHE: OnceLock<Vec<DailyMissionDef>> = OnceLock::new();

pub fn daily_mission_catalog() -> &'static [DailyMissionDef] {
    MISSIONS_CACHE
        .get_or_init(|| {
            serde_json::from_str(include_str!(
                "../../../content/missions/daily_missions.json"
            ))
            .expect("embedded content/missions/daily_missions.json must be valid JSON")
        })
        .as_slice()
}

pub fn find_daily_mission(id: &str) -> Option<&'static DailyMissionDef> {
    daily_mission_catalog().iter().find(|m| m.id == id)
}

fn day_index(date_str: &str) -> usize {
    let epoch = NaiveDate::from_ymd_opt(2025, 1, 1).expect("valid epoch");
    let parsed = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").unwrap_or(epoch);
    let diff = parsed.signed_duration_since(epoch).num_days();
    diff.rem_euclid(365_000) as usize
}

/// Deterministically selects one beginner, one intermediate, and one advanced mission for `date_str`.
pub fn daily_missions_for_date(date_str: &str, progress: &UserProgress) -> DailyMissionsSnapshot {
    let catalog = daily_mission_catalog();
    let beginner: Vec<&DailyMissionDef> = catalog
        .iter()
        .filter(|m| m.difficulty.eq_ignore_ascii_case("beginner"))
        .collect();
    let intermediate: Vec<&DailyMissionDef> = catalog
        .iter()
        .filter(|m| m.difficulty.eq_ignore_ascii_case("intermediate"))
        .collect();
    let advanced: Vec<&DailyMissionDef> = catalog
        .iter()
        .filter(|m| m.difficulty.eq_ignore_ascii_case("advanced"))
        .collect();

    let day = day_index(date_str);
    let today_done = progress
        .daily_missions
        .completions_by_date
        .get(date_str)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    let mut chosen = Vec::with_capacity(3);
    if !beginner.is_empty() {
        chosen.push(beginner[day % beginner.len()]);
    }
    if !intermediate.is_empty() {
        chosen.push(intermediate[(day + 2) % intermediate.len()]);
    }
    if !advanced.is_empty() {
        chosen.push(advanced[(day + 4) % advanced.len()]);
    }

    let missions: Vec<DailyMissionCard> = chosen
        .into_iter()
        .map(|m| {
            let rec = today_done.iter().find(|c| c.mission_id == m.id);
            let needs_intro_brief = m.commands_covered.iter().any(|cmd| {
                !progress
                    .command_mastery
                    .get(cmd)
                    .is_some_and(|s| s.executions > 0)
            });
            DailyMissionCard {
                id: m.id.clone(),
                title: m.title.clone(),
                difficulty: m.difficulty.clone(),
                category: m.category.clone(),
                scenario_context: m.scenario_context.clone(),
                prompt: m.prompt.clone(),
                concept_brief: m.concept_brief.clone(),
                commands_covered: m.commands_covered.clone(),
                hint_count: m.hints.len(),
                target_secs: m.target_secs,
                xp: m.xp,
                bonus_xp: m.bonus_xp,
                completed_today: rec.is_some(),
                beat_speed_target: rec.is_some_and(|r| r.beat_speed_target),
                needs_intro_brief,
            }
        })
        .collect();

    let completed_today_count = missions.iter().filter(|m| m.completed_today).count();

    DailyMissionsSnapshot {
        date: date_str.to_string(),
        missions,
        completed_today_count,
        mission_streak: progress.daily_missions.mission_streak,
        longest_mission_streak: progress.daily_missions.longest_mission_streak,
        total_completed: progress.daily_missions.total_completed,
    }
}
