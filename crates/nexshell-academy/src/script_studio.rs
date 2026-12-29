use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::progress::UserProgress;
use crate::schema::{CheckRule, VfsSetupAction};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptStudioExerciseDef {
    pub id: String,
    pub title: String,
    pub mode: String,
    pub difficulty: String,
    pub prompt: String,
    pub hint: String,
    #[serde(default)]
    pub sample_args: Vec<String>,
    pub starter_code: String,
    pub solution_code: String,
    #[serde(default)]
    pub setup_vfs: Vec<VfsSetupAction>,
    pub checks: Vec<CheckRule>,
    pub xp: u32,
}

/// Public card sent to the UI (excludes `solution_code`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptStudioExerciseCard {
    pub id: String,
    pub title: String,
    pub mode: String,
    pub difficulty: String,
    pub prompt: String,
    pub hint: String,
    pub sample_args: Vec<String>,
    pub starter_code: String,
    pub xp: u32,
    pub completed: bool,
}

static STUDIO_CACHE: OnceLock<Vec<ScriptStudioExerciseDef>> = OnceLock::new();

pub fn script_studio_catalog() -> &'static [ScriptStudioExerciseDef] {
    STUDIO_CACHE
        .get_or_init(|| {
            serde_json::from_str(include_str!(
                "../../../content/scripts/studio_exercises.json"
            ))
            .expect("embedded content/scripts/studio_exercises.json must be valid JSON")
        })
        .as_slice()
}

pub fn find_script_studio_exercise(id: &str) -> Option<&'static ScriptStudioExerciseDef> {
    script_studio_catalog().iter().find(|e| e.id == id)
}

pub fn script_studio_cards(progress: &UserProgress) -> Vec<ScriptStudioExerciseCard> {
    script_studio_catalog()
        .iter()
        .map(|e| ScriptStudioExerciseCard {
            id: e.id.clone(),
            title: e.title.clone(),
            mode: e.mode.clone(),
            difficulty: e.difficulty.clone(),
            prompt: e.prompt.clone(),
            hint: e.hint.clone(),
            sample_args: e.sample_args.clone(),
            starter_code: e.starter_code.clone(),
            xp: e.xp,
            completed: progress.completed_script_exercises.contains(&e.id),
        })
        .collect()
}
