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

/// Standalone interactive "Fix This System" troubleshooting laboratory scenario.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TroubleshootingScenario {
    pub id: String,
    pub number: u8,
    pub title: String,
    pub category: String,
    pub difficulty: String,
    pub estimated_min: u32,
    pub xp: u32,
    pub symptoms: String,
    pub prompt: String,
    pub expected_output: String,
    pub commands_covered: Vec<String>,
    pub hints: Vec<String>,
    pub root_cause: String,
    pub why_solution_works: String,
    #[serde(default)]
    pub prevention_tip: String,
    pub solution_commands: Vec<String>,
    #[serde(default)]
    pub setup_vfs: Vec<VfsSetupAction>,
    pub checks: Vec<CheckRule>,
}

/// Public card DTO returned to the UI without revealing solutions or root-cause explanations pre-solve.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TroubleshootingScenarioCard {
    pub id: String,
    pub number: u8,
    pub title: String,
    pub category: String,
    pub difficulty: String,
    pub estimated_min: u32,
    pub xp: u32,
    pub symptoms: String,
    pub commands_covered: Vec<String>,
    pub hint_count: usize,
    pub solved: bool,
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
        #[serde(default)]
        owner: Option<String>,
        #[serde(default)]
        group: Option<String>,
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
    CreateSymlink {
        target: String,
        link_path: String,
    },
    RemovePath {
        path: String,
    },
    SetEnv {
        key: String,
        value: String,
    },
    UnsetEnv {
        key: String,
    },
    RemovePackage {
        package: String,
    },
    InstallPackage {
        package: String,
    },
    SetDiskCapacity {
        #[serde(default)]
        max_bytes: Option<u64>,
        #[serde(default)]
        extra_headroom_bytes: Option<u64>,
    },
    SetServiceFailed {
        service: String,
        reason: String,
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
    ClearDnsServers,
}

/// Declarative verification check evaluated against live VFS state and execution output.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CheckRule {
    AnyOf {
        #[serde(default)]
        label: Option<String>,
        rules: Vec<CheckRule>,
    },
    AllOf {
        #[serde(default)]
        label: Option<String>,
        rules: Vec<CheckRule>,
    },
    Not {
        #[serde(default)]
        label: Option<String>,
        rule: Box<CheckRule>,
    },
    CommandUsed {
        value: String,
    },
    CommandEverUsed {
        value: String,
    },
    ExitCode {
        value: String,
    },
    StdoutContains {
        value: String,
    },
    StdoutRegex {
        value: String,
    },
    CwdEquals {
        value: String,
    },
    FileExists {
        value: String,
    },
    FileNotExists {
        value: String,
    },
    DirExists {
        value: String,
    },
    FileContains {
        path: String,
        value: String,
    },
    FileContainsAny {
        path: String,
        values: Vec<String>,
    },
    FileNotContains {
        path: String,
        value: String,
    },
    FileRegex {
        path: String,
        value: String,
    },
    FileMode {
        path: String,
        value: String,
    },
    FileModeOneOf {
        path: String,
        values: Vec<String>,
    },
    FileExecutable {
        path: String,
    },
    FileOwner {
        path: String,
        value: String,
    },
    FileGroup {
        path: String,
        value: String,
    },
    SymlinkTarget {
        path: String,
        value: String,
    },
    SymlinkValid {
        path: String,
    },
    EnvEquals {
        key: String,
        value: String,
    },
    EnvContains {
        key: String,
        value: String,
    },
    PathContains {
        value: String,
    },
    ServiceActive {
        value: String,
    },
    ServiceInactive {
        value: String,
    },
    ProcessAbsent {
        value: String,
    },
    ProcessRunning {
        value: String,
    },
    PackageInstalled {
        value: String,
    },
    PackageNotInstalled {
        value: String,
    },
    DiskUsageBelow {
        max_bytes: u64,
    },
    DiskFreeAbove {
        min_bytes: u64,
    },
}

pub const CUSTOM_CHALLENGE_FORMAT_VERSION: &str = "1.0";

/// Versioned export/import wrapper for user-authored custom challenges.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomChallengeExport {
    pub format_version: String,
    pub challenge: ChallengeScenario,
}

fn validate_check_rule_paths(rule: &CheckRule) -> Result<(), String> {
    match rule {
        CheckRule::AnyOf { rules, .. } | CheckRule::AllOf { rules, .. } => {
            if rules.is_empty() {
                return Err("Composite check rule must contain at least one sub-rule.".into());
            }
            for sub in rules {
                validate_check_rule_paths(sub)?;
            }
            return Ok(());
        }
        CheckRule::Not { rule, .. } => return validate_check_rule_paths(rule),
        _ => {}
    }
    let path_opt = match rule {
        CheckRule::FileExists { value }
        | CheckRule::FileNotExists { value }
        | CheckRule::DirExists { value }
        | CheckRule::CwdEquals { value } => Some(value.as_str()),
        CheckRule::FileContains { path, .. }
        | CheckRule::FileContainsAny { path, .. }
        | CheckRule::FileNotContains { path, .. }
        | CheckRule::FileRegex { path, .. }
        | CheckRule::FileMode { path, .. }
        | CheckRule::FileModeOneOf { path, .. }
        | CheckRule::FileExecutable { path }
        | CheckRule::FileOwner { path, .. }
        | CheckRule::FileGroup { path, .. }
        | CheckRule::SymlinkTarget { path, .. }
        | CheckRule::SymlinkValid { path } => Some(path.as_str()),
        _ => None,
    };
    if let Some(p) = path_opt {
        if p.contains('\0') || p.trim().is_empty() {
            return Err("Check rule path must be non-empty and contain no null bytes.".into());
        }
    }
    Ok(())
}

/// Validates a custom challenge definition before persisting or importing.
pub fn validate_custom_challenge(sc: &ChallengeScenario) -> Result<(), String> {
    if sc.id.is_empty()
        || sc.id.len() > 64
        || !sc
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(
            "Challenge id must contain only lowercase ASCII letters, digits, '-' or '_' (max 64 chars)."
                .into(),
        );
    }
    if sc.title.trim().is_empty() {
        return Err("Challenge title must not be empty.".into());
    }
    if sc.scenario.trim().is_empty() {
        return Err("Challenge scenario description must not be empty.".into());
    }
    if sc.prompt.trim().is_empty() {
        return Err("Challenge task prompt must not be empty.".into());
    }
    if !matches!(
        sc.difficulty.as_str(),
        "Beginner" | "Intermediate" | "Advanced" | "Professional"
    ) {
        return Err(format!(
            "Invalid difficulty '{}' (expected Beginner, Intermediate, Advanced, or Professional).",
            sc.difficulty
        ));
    }
    if !(10..=500).contains(&sc.xp) {
        return Err("Challenge XP reward must be between 10 and 500.".into());
    }
    if sc.checks.is_empty() {
        return Err("Challenge must define at least one validation check rule.".into());
    }
    for action in &sc.setup_vfs {
        let paths: Vec<&str> = match action {
            VfsSetupAction::Mkdir { path, .. }
            | VfsSetupAction::WriteFile { path, .. }
            | VfsSetupAction::RemovePath { path } => vec![path.as_str()],
            VfsSetupAction::CreateSymlink { target, link_path } => {
                vec![target.as_str(), link_path.as_str()]
            }
            _ => Vec::new(),
        };
        for p in paths {
            if p.contains('\0') || p.trim().is_empty() {
                return Err(
                    "Setup action path must be non-empty and contain no null bytes.".into(),
                );
            }
        }
    }
    for rule in &sc.checks {
        validate_check_rule_paths(rule)?;
    }
    Ok(())
}
