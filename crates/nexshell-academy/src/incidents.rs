use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::progress::UserProgress;
use crate::schema::{CheckRule, VfsSetupAction};

/// Full definition of a multi-stage production Linux incident scenario.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncidentScenarioDef {
    pub id: String,
    pub code: String,
    pub title: String,
    pub severity: String,
    pub category: String,
    pub difficulty: String,
    pub estimated_min: u32,
    pub xp: u32,
    pub alert_summary: String,
    pub symptoms: String,
    pub prompt: String,
    pub expected_output: String,
    pub commands_covered: Vec<String>,
    pub hints: Vec<String>,
    #[serde(default)]
    pub setup_vfs: Vec<VfsSetupAction>,
    pub checks: Vec<CheckRule>,
    pub solution_commands: Vec<String>,
    pub what_went_wrong: String,
    pub how_diagnosed: String,
    pub what_fixed_it: String,
    pub how_to_prevent: String,
}

/// Public incident card returned to the UI without leaking postmortem or solution steps pre-solve.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncidentScenarioCard {
    pub id: String,
    pub code: String,
    pub title: String,
    pub severity: String,
    pub category: String,
    pub difficulty: String,
    pub estimated_min: u32,
    pub xp: u32,
    pub alert_summary: String,
    pub symptoms: String,
    pub commands_covered: Vec<String>,
    pub hint_count: usize,
    pub solved: bool,
}

static INCIDENT_CACHE: OnceLock<Vec<IncidentScenarioDef>> = OnceLock::new();

pub fn incident_catalog() -> &'static [IncidentScenarioDef] {
    INCIDENT_CACHE
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../../content/incidents/incidents.json"))
                .expect("embedded content/incidents/incidents.json must be valid JSON")
        })
        .as_slice()
}

pub fn find_incident(id: &str) -> Option<&'static IncidentScenarioDef> {
    incident_catalog().iter().find(|i| i.id == id)
}

pub fn incident_cards(progress: &UserProgress) -> Vec<IncidentScenarioCard> {
    incident_catalog()
        .iter()
        .map(|i| IncidentScenarioCard {
            id: i.id.clone(),
            code: i.code.clone(),
            title: i.title.clone(),
            severity: i.severity.clone(),
            category: i.category.clone(),
            difficulty: i.difficulty.clone(),
            estimated_min: i.estimated_min,
            xp: i.xp,
            alert_summary: i.alert_summary.clone(),
            symptoms: i.symptoms.clone(),
            commands_covered: i.commands_covered.clone(),
            hint_count: i.hints.len(),
            solved: progress.completed_incidents.contains(&i.id),
        })
        .collect()
}
