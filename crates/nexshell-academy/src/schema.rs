use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelPack {
    pub level: u8,
    pub title: String,
    pub description: String,
    pub lessons: Vec<Lesson>,
}

/// Lightweight index metadata loaded eagerly at startup for minimal RAM usage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelIndex {
    pub level: u8,
    pub title: String,
    pub description: String,
    pub lesson_count: usize,
    pub lesson_summaries: Vec<LessonSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LessonSummary {
    pub id: String,
    pub level: u8,
    pub order: u8,
    pub title: String,
    pub summary: String,
    pub duration_min: u32,
    pub xp_reward: u32,
    pub commands_covered: Vec<String>,
    pub exercise_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lesson {
    pub id: String,
    pub level: u8,
    pub order: u8,
    pub title: String,
    pub summary: String,
    pub duration_min: u32,
    pub xp_reward: u32,
    pub commands_covered: Vec<String>,
    pub explanation: String,
    pub why_it_exists: String,
    pub syntax: Vec<String>,
    pub examples: Vec<LessonExample>,
    pub hints: Vec<String>,
    pub expected_output: String,
    pub common_mistakes: Vec<CommonMistake>,
    pub exercises: Vec<Exercise>,
    pub challenge: Challenge,
    pub assessment: Vec<AssessmentQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LessonExample {
    pub command: String,
    pub output: String,
    pub annotation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommonMistake {
    pub mistake: String,
    pub why: String,
    pub fix: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Exercise {
    pub id: String,
    pub title: String,
    pub prompt: String,
    pub expected_output: String,
    pub hints: Vec<String>,
    pub xp: u32,
    #[serde(default)]
    pub setup_vfs: Vec<VfsSetupAction>,
    pub checks: Vec<CheckRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Challenge {
    pub id: String,
    pub title: String,
    pub prompt: String,
    pub expected_output: String,
    pub hints: Vec<String>,
    pub xp: u32,
    #[serde(default)]
    pub setup_vfs: Vec<VfsSetupAction>,
    pub checks: Vec<CheckRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssessmentQuestion {
    pub id: String,
    pub question: String,
    pub options: Vec<String>,
    pub correct_index: usize,
    pub explanation: String,
}

/// Declarative setup action applied to the isolated VFS before starting a lab task.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VfsSetupAction {
    Mkdir {
        path: String,
        #[serde(default)]
        mode: Option<String>,
    },
    WriteFile {
        path: String,
        content: String,
        #[serde(default)]
        mode: Option<String>,
        #[serde(default)]
        owner: Option<String>,
        #[serde(default)]
        group: Option<String>,
    },
    StopService {
        service: String,
    },
    StartService {
        service: String,
    },
}

/// Declarative verification check evaluated against live VFS state and execution output.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CheckRule {
    CommandUsed { value: String },
    ExitCode { value: String },
    StdoutContains { value: String },
    StdoutRegex { value: String },
    CwdEquals { value: String },
    FileExists { value: String },
    FileNotExists { value: String },
    DirExists { value: String },
    FileContains { path: String, value: String },
    FileMode { path: String, value: String },
    FileOwner { path: String, value: String },
    ServiceActive { value: String },
    ProcessAbsent { value: String },
    PackageInstalled { value: String },
}
