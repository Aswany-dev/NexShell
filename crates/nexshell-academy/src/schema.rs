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

/// Structured learning track grouping lessons and related realistic challenges.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningTrackIndex {
    pub id: String,
    pub order: u8,
    pub title: String,
    pub description: String,
    pub difficulty: String,
    pub lesson_summaries: Vec<LessonSummary>,
    pub challenge_ids: Vec<String>,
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
    #[serde(default)]
    pub solution_explanation: String,
    #[serde(default)]
    pub solution_commands: Vec<String>,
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
    #[serde(default)]
    pub solution_explanation: String,
    #[serde(default)]
    pub solution_commands: Vec<String>,
}

/// Standalone realistic Linux troubleshooting/administration challenge scenario.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChallengeScenario {
    pub id: String,
    pub number: u8,
    pub title: String,
    pub track_id: String,
    pub difficulty: String,
    pub estimated_min: u32,
    pub xp: u32,
    pub scenario: String,
    pub prompt: String,
    pub expected_output: String,
    pub commands_covered: Vec<String>,
    pub hints: Vec<String>,
    pub solution_explanation: String,
    pub solution_commands: Vec<String>,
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
    SpawnProcess {
        user: String,
        command: String,
    },
    AddJournalLog {
        unit: String,
        priority: String,
        message: String,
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
    FileContainsAny { path: String, values: Vec<String> },
    FileMode { path: String, value: String },
    FileModeOneOf { path: String, values: Vec<String> },
    FileExecutable { path: String },
    FileOwner { path: String, value: String },
    FileGroup { path: String, value: String },
    ServiceActive { value: String },
    ProcessAbsent { value: String },
    PackageInstalled { value: String },
}
