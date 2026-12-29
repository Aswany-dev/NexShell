use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Deserializer, Serialize};

use crate::schema::{CheckRule, Lesson, VfsSetupAction};

/// Default spaced-repetition intervals in days.
/// `0` represents "next lesson" (due as soon as the learner moves to a later lesson).
pub const DEFAULT_SCHEDULE_DAYS: [u32; 6] = [0, 1, 3, 7, 14, 30];

const MAX_CONCEPT_HISTORY: usize = 20;
const MAX_GLOBAL_HISTORY: usize = 40;
const MAX_RECENT_QUESTIONS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewQuestionType {
    MultipleChoice,
    CommandIdentification,
    PredictOutput,
    FindMistake,
    PracticalMiniTask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConceptMastery {
    New,
    Learning,
    Developing,
    Proficient,
    Mastered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewConfidence {
    Confident,
    Hesitant,
    Incorrect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConceptDef {
    pub concept_id: &'static str,
    pub command: &'static str,
    pub title: &'static str,
    pub introduced_in_lesson: &'static str,
    pub level: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetentionQuestion {
    pub id: String,
    pub concept_id: String,
    pub command: String,
    pub introduced_in_lesson: String,
    pub question_type: ReviewQuestionType,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_snippet: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correct_index: Option<usize>,
    pub explanation: String,
    pub reminder: String,
    pub example_command: String,
    #[serde(default)]
    pub setup_vfs: Vec<VfsSetupAction>,
    #[serde(default)]
    pub checks: Vec<CheckRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solution_command: Option<String>,
    pub xp_reward: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConceptReviewEntry {
    pub timestamp: String,
    pub question_id: String,
    pub question_type: ReviewQuestionType,
    pub correct: bool,
    pub hesitant: bool,
    pub interval_after_days: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalReviewRecord {
    pub timestamp: String,
    pub concept_id: String,
    pub command: String,
    pub question_id: String,
    pub question_type: ReviewQuestionType,
    pub correct: bool,
    pub hesitant: bool,
    pub xp_earned: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConceptProgress {
    pub concept_id: String,
    pub command: String,
    pub introduced_in_lesson: String,
    pub first_learned_at: String,
    #[serde(default)]
    pub last_reviewed_at: Option<String>,
    #[serde(default)]
    pub correct_reviews: u32,
    #[serde(default)]
    pub incorrect_reviews: u32,
    #[serde(default)]
    pub hesitant_reviews: u32,
    #[serde(default)]
    pub consecutive_correct: u32,
    #[serde(default)]
    pub consecutive_incorrect: u32,
    #[serde(default)]
    pub schedule_step: usize,
    #[serde(default)]
    pub interval_days: u32,
    #[serde(default = "default_ease_factor")]
    pub ease_factor: f32,
    #[serde(default)]
    pub due_on_next_lesson: bool,
    #[serde(default)]
    pub next_review_at: Option<String>,
    #[serde(default)]
    pub postponed_for_lesson: Option<String>,
    #[serde(default)]
    pub needs_practice: bool,
    #[serde(default)]
    pub history: Vec<ConceptReviewEntry>,
}

fn default_ease_factor() -> f32 {
    2.1
}

fn default_schedule_days() -> Vec<u32> {
    DEFAULT_SCHEDULE_DAYS.to_vec()
}

impl ConceptProgress {
    pub fn mastery(&self) -> ConceptMastery {
        if self.correct_reviews == 0 && self.incorrect_reviews == 0 {
            ConceptMastery::New
        } else if self.needs_practice || self.correct_reviews < 2 {
            ConceptMastery::Learning
        } else if self.correct_reviews >= 6
            && self.consecutive_correct >= 3
            && self.interval_days >= 14
        {
            ConceptMastery::Mastered
        } else if self.correct_reviews >= 4
            && self.consecutive_correct >= 2
            && self.interval_days >= 7
        {
            ConceptMastery::Proficient
        } else {
            ConceptMastery::Developing
        }
    }

    pub fn is_due(&self, now: DateTime<Utc>, current_lesson_id: Option<&str>) -> bool {
        if self.due_on_next_lesson {
            // Due when entering any lesson other than the one where it was introduced,
            // or in standalone review mode (`current_lesson_id == None`).
            return match current_lesson_id {
                Some(lid) => lid != self.introduced_in_lesson,
                None => true,
            };
        }
        if let Some(next_str) = &self.next_review_at {
            if let Ok(next_dt) = DateTime::parse_from_rfc3339(next_str) {
                return next_dt.with_timezone(&Utc) <= now;
            }
        }
        false
    }

    pub fn next_review_label(&self, now: DateTime<Utc>) -> String {
        if self.due_on_next_lesson {
            return "Next lesson".into();
        }
        if let Some(next_str) = &self.next_review_at {
            if let Ok(next_dt) = DateTime::parse_from_rfc3339(next_str) {
                let delta = next_dt.with_timezone(&Utc) - now;
                if delta <= Duration::zero() {
                    return "Due now".into();
                }
                let hours = delta.num_hours();
                if hours < 24 {
                    return "Today".into();
                }
                let days = (hours + 12) / 24;
                if days <= 1 {
                    return "Tomorrow".into();
                }
                return format!("In {} days", days);
            }
        }
        "Scheduled".into()
    }

    /// Computes a deterministic 0.0–1.0 forgetting-curve urgency score for adaptive scheduling.
    pub fn forgetting_urgency(&self, now: DateTime<Utc>) -> f32 {
        let anchor_str = self
            .last_reviewed_at
            .as_deref()
            .unwrap_or(&self.first_learned_at);
        let elapsed_days = DateTime::parse_from_rfc3339(anchor_str)
            .map(|dt| ((now - dt.with_timezone(&Utc)).num_seconds().max(0) as f32) / 86_400.0)
            .unwrap_or(0.0);
        let stability = ((self.interval_days.max(1) as f32) * (self.ease_factor / 2.1)).max(0.5);
        let mut urgency = 1.0 - (-elapsed_days / stability).exp();
        if self.needs_practice {
            urgency += 0.35;
        }
        if self.due_on_next_lesson {
            urgency += 0.15;
        }
        urgency += 0.1 * (self.consecutive_incorrect.min(3) as f32);
        urgency.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetentionState {
    #[serde(default = "default_schedule_days")]
    pub schedule_days: Vec<u32>,
    #[serde(default)]
    pub concepts: BTreeMap<String, ConceptProgress>,
    #[serde(default)]
    pub review_streak: u32,
    #[serde(default)]
    pub best_review_streak: u32,
    #[serde(default)]
    pub total_reviews: u32,
    #[serde(default)]
    pub total_correct: u32,
    #[serde(default)]
    pub recent_question_ids: Vec<String>,
    #[serde(default)]
    pub last_concept_id: Option<String>,
    #[serde(default)]
    pub history: Vec<GlobalReviewRecord>,
}

impl Default for RetentionState {
    fn default() -> Self {
        Self {
            schedule_days: default_schedule_days(),
            concepts: BTreeMap::new(),
            review_streak: 0,
            best_review_streak: 0,
            total_reviews: 0,
            total_correct: 0,
            recent_question_ids: Vec::new(),
            last_concept_id: None,
            history: Vec::new(),
        }
    }
}

/// Gracefully deserializes `RetentionState` from `progress.json` so missing,
/// legacy, or malformed retention blocks never break user progress loading.
pub fn deserialize_retention_graceful<'de, D>(deserializer: D) -> Result<RetentionState, D::Error>
where
    D: Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer).unwrap_or(serde_json::Value::Null);
    if val.is_null() {
        return Ok(RetentionState::default());
    }
    match serde_json::from_value::<RetentionState>(val) {
        Ok(mut state) => {
            if state.schedule_days.is_empty() {
                state.schedule_days = default_schedule_days();
            }
            Ok(state)
        }
        Err(_) => Ok(RetentionState::default()),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveReviewPrompt {
    pub question: RetentionQuestion,
    pub concept_title: String,
    pub mastery: ConceptMastery,
    pub correct_reviews: u32,
    pub incorrect_reviews: u32,
    pub needs_practice: bool,
    pub introduced_in_lesson: String,
    pub is_surprise: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewOutcome {
    pub question_id: String,
    pub concept_id: String,
    pub command: String,
    pub correct: bool,
    pub hesitant: bool,
    pub explanation: String,
    pub reminder: String,
    pub example_command: String,
    pub xp_earned: u32,
    pub new_mastery: ConceptMastery,
    pub next_review_label: String,
    pub interval_days: u32,
    pub review_streak: u32,
    pub needs_practice: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConceptDashboardRow {
    pub concept_id: String,
    pub command: String,
    pub title: String,
    pub introduced_in_lesson: String,
    pub mastery: ConceptMastery,
    pub correct_reviews: u32,
    pub incorrect_reviews: u32,
    pub due_now: bool,
    pub needs_practice: bool,
    pub next_review_label: String,
    pub last_reviewed_at: Option<String>,
    #[serde(default)]
    pub urgency_score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetentionDashboard {
    pub concepts_learned: usize,
    pub total_concepts: usize,
    pub due_count: usize,
    pub needs_practice_count: usize,
    pub mastered_count: usize,
    pub total_reviews: u32,
    pub accuracy_pct: u32,
    pub review_streak: u32,
    pub best_review_streak: u32,
    pub schedule_days: Vec<u32>,
    pub concepts: Vec<ConceptDashboardRow>,
    pub recent_history: Vec<GlobalReviewRecord>,
}

/// Canonical registry of trackable Linux concepts mapped to the lesson where each is first introduced.
pub fn concept_catalog() -> &'static [ConceptDef] {
    &[
        ConceptDef {
            concept_id: "cmd:whoami",
            command: "whoami",
            title: "Current User Identity",
            introduced_in_lesson: "l1-intro",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:hostname",
            command: "hostname",
            title: "System Hostname",
            introduced_in_lesson: "l1-intro",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:pwd",
            command: "pwd",
            title: "Print Working Directory",
            introduced_in_lesson: "l1-nav",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:ls",
            command: "ls",
            title: "List Directory Contents",
            introduced_in_lesson: "l1-nav",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:cd",
            command: "cd",
            title: "Change Directory",
            introduced_in_lesson: "l1-nav",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:mkdir",
            command: "mkdir",
            title: "Create Directories",
            introduced_in_lesson: "l1-files",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:touch",
            command: "touch",
            title: "Create Empty Files",
            introduced_in_lesson: "l1-files",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:echo",
            command: "echo",
            title: "Print Text & Variables",
            introduced_in_lesson: "l1-files",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:cat",
            command: "cat",
            title: "Read & Concatenate Files",
            introduced_in_lesson: "l1-reading",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:head",
            command: "head",
            title: "Preview Top of File",
            introduced_in_lesson: "l1-reading",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:tail",
            command: "tail",
            title: "Inspect End of File",
            introduced_in_lesson: "l1-reading",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:wc",
            command: "wc",
            title: "Count Lines, Words & Bytes",
            introduced_in_lesson: "l1-reading",
            level: 1,
        },
        ConceptDef {
            concept_id: "cmd:cp",
            command: "cp",
            title: "Copy Files & Directories",
            introduced_in_lesson: "l2-manip",
            level: 2,
        },
        ConceptDef {
            concept_id: "cmd:mv",
            command: "mv",
            title: "Move or Rename Files",
            introduced_in_lesson: "l2-manip",
            level: 2,
        },
        ConceptDef {
            concept_id: "cmd:rm",
            command: "rm",
            title: "Remove Files & Trees",
            introduced_in_lesson: "l2-manip",
            level: 2,
        },
        ConceptDef {
            concept_id: "cmd:ln",
            command: "ln",
            title: "Create Symbolic Links",
            introduced_in_lesson: "l2-links",
            level: 2,
        },
        ConceptDef {
            concept_id: "cmd:chmod",
            command: "chmod",
            title: "File Permissions (chmod)",
            introduced_in_lesson: "l2-perms",
            level: 2,
        },
        ConceptDef {
            concept_id: "cmd:chown",
            command: "chown",
            title: "Change File Ownership",
            introduced_in_lesson: "l2-find-own",
            level: 2,
        },
        ConceptDef {
            concept_id: "cmd:find",
            command: "find",
            title: "Search Files Recursively",
            introduced_in_lesson: "l2-find-own",
            level: 2,
        },
        ConceptDef {
            concept_id: "cmd:ps",
            command: "ps",
            title: "Inspect Running Processes",
            introduced_in_lesson: "l3-proc",
            level: 3,
        },
        ConceptDef {
            concept_id: "cmd:kill",
            command: "kill",
            title: "Send Signals to Processes",
            introduced_in_lesson: "l3-proc",
            level: 3,
        },
        ConceptDef {
            concept_id: "cmd:sudo",
            command: "sudo",
            title: "Run Privileged Commands",
            introduced_in_lesson: "l3-users",
            level: 3,
        },
        ConceptDef {
            concept_id: "cmd:systemctl",
            command: "systemctl",
            title: "Manage System Services",
            introduced_in_lesson: "l3-services",
            level: 3,
        },
        ConceptDef {
            concept_id: "cmd:journalctl",
            command: "journalctl",
            title: "Read Service Logs",
            introduced_in_lesson: "l3-services",
            level: 3,
        },
        ConceptDef {
            concept_id: "cmd:df",
            command: "df",
            title: "Disk Space Overview",
            introduced_in_lesson: "l3-storage",
            level: 3,
        },
        ConceptDef {
            concept_id: "cmd:du",
            command: "du",
            title: "Directory Disk Usage",
            introduced_in_lesson: "l3-storage",
            level: 3,
        },
        ConceptDef {
            concept_id: "cmd:tar",
            command: "tar",
            title: "Create & Extract Archives",
            introduced_in_lesson: "l3-storage",
            level: 3,
        },
        ConceptDef {
            concept_id: "cmd:grep",
            command: "grep",
            title: "Search Text Patterns",
            introduced_in_lesson: "l4-pipes",
            level: 4,
        },
        ConceptDef {
            concept_id: "cmd:sort",
            command: "sort",
            title: "Sort Text Lines",
            introduced_in_lesson: "l4-pipes",
            level: 4,
        },
        ConceptDef {
            concept_id: "cmd:uniq",
            command: "uniq",
            title: "Deduplicate Adjacent Lines",
            introduced_in_lesson: "l4-pipes",
            level: 4,
        },
        ConceptDef {
            concept_id: "cmd:env",
            command: "env",
            title: "Inspect Environment Variables",
            introduced_in_lesson: "l4-env",
            level: 4,
        },
        ConceptDef {
            concept_id: "cmd:export",
            command: "export",
            title: "Export Shell Variables",
            introduced_in_lesson: "l4-env",
            level: 4,
        },
        ConceptDef {
            concept_id: "cmd:cut",
            command: "cut",
            title: "Extract Columns from Text",
            introduced_in_lesson: "l4-text",
            level: 4,
        },
        ConceptDef {
            concept_id: "cmd:sed",
            command: "sed",
            title: "Stream Text Substitution",
            introduced_in_lesson: "l5-streams",
            level: 5,
        },
        ConceptDef {
            concept_id: "cmd:awk",
            command: "awk",
            title: "Field-Based Text Processing",
            introduced_in_lesson: "l5-streams",
            level: 5,
        },
        ConceptDef {
            concept_id: "cmd:xargs",
            command: "xargs",
            title: "Build Arguments from Stdin",
            introduced_in_lesson: "l5-streams",
            level: 5,
        },
        ConceptDef {
            concept_id: "cmd:bash",
            command: "bash",
            title: "Run Shell Scripts",
            introduced_in_lesson: "l5-scripting",
            level: 5,
        },
        ConceptDef {
            concept_id: "cmd:ip",
            command: "ip",
            title: "Inspect Network Interfaces",
            introduced_in_lesson: "l5-network",
            level: 5,
        },
        ConceptDef {
            concept_id: "cmd:ss",
            command: "ss",
            title: "Inspect Listening Sockets",
            introduced_in_lesson: "l5-network",
            level: 5,
        },
        ConceptDef {
            concept_id: "cmd:curl",
            command: "curl",
            title: "HTTP Requests from CLI",
            introduced_in_lesson: "l5-network",
            level: 5,
        },
        ConceptDef {
            concept_id: "cmd:apt",
            command: "apt",
            title: "Debian/Ubuntu Packages",
            introduced_in_lesson: "l5-packages",
            level: 5,
        },
    ]
}

pub fn find_concept(concept_id: &str) -> Option<&'static ConceptDef> {
    concept_catalog()
        .iter()
        .find(|c| c.concept_id == concept_id)
}

pub fn find_concept_by_command(cmd: &str) -> Option<&'static ConceptDef> {
    concept_catalog().iter().find(|c| c.command == cmd)
}

#[allow(clippy::too_many_arguments)]
fn mc(
    id: &str,
    concept_id: &str,
    command: &str,
    lesson: &str,
    qtype: ReviewQuestionType,
    prompt: &str,
    code_snippet: Option<&str>,
    options: &[&str],
    correct_index: usize,
    explanation: &str,
    reminder: &str,
    example_command: &str,
) -> RetentionQuestion {
    RetentionQuestion {
        id: id.into(),
        concept_id: concept_id.into(),
        command: command.into(),
        introduced_in_lesson: lesson.into(),
        question_type: qtype,
        prompt: prompt.into(),
        code_snippet: code_snippet.map(String::from),
        options: options.iter().map(|s| (*s).to_string()).collect(),
        correct_index: Some(correct_index),
        explanation: explanation.into(),
        reminder: reminder.into(),
        example_command: example_command.into(),
        setup_vfs: Vec::new(),
        checks: Vec::new(),
        solution_command: None,
        xp_reward: 15,
    }
}

#[allow(clippy::too_many_arguments)]
fn mini_task(
    id: &str,
    concept_id: &str,
    command: &str,
    lesson: &str,
    prompt: &str,
    setup_vfs: Vec<VfsSetupAction>,
    checks: Vec<CheckRule>,
    solution_command: &str,
    explanation: &str,
    reminder: &str,
) -> RetentionQuestion {
    RetentionQuestion {
        id: id.into(),
        concept_id: concept_id.into(),
        command: command.into(),
        introduced_in_lesson: lesson.into(),
        question_type: ReviewQuestionType::PracticalMiniTask,
        prompt: prompt.into(),
        code_snippet: None,
        options: Vec::new(),
        correct_index: None,
        explanation: explanation.into(),
        reminder: reminder.into(),
        example_command: solution_command.into(),
        setup_vfs,
        checks,
        solution_command: Some(solution_command.into()),
        xp_reward: 20,
    }
}

/// Curated, verified retention question bank spanning all 5 question types.
pub fn question_bank() -> Vec<RetentionQuestion> {
    vec![
        // --- l1-intro: whoami, hostname ---
        mc(
            "q-whoami-mc-1",
            "cmd:whoami",
            "whoami",
            "l1-intro",
            ReviewQuestionType::MultipleChoice,
            "What does the `whoami` command display?",
            None,
            &[
                "The effective username of your current shell session.",
                "The network hostname of the Linux machine.",
                "A list of every user account in /etc/passwd.",
                "The path to your current working directory.",
            ],
            0,
            "`whoami` prints the active username (such as `learner` or `root`) so you always know which privileges you hold.",
            "Run `whoami` whenever you switch accounts or before running privileged commands.",
            "whoami",
        ),
        mc(
            "q-hostname-cmd-1",
            "cmd:hostname",
            "hostname",
            "l1-intro",
            ReviewQuestionType::CommandIdentification,
            "Which command prints the name of the current Linux host machine?",
            None,
            &["hostname", "whoami", "pwd", "uname -r"],
            0,
            "`hostname` prints the machine's configured host identifier (for example `ubuntu-sim`).",
            "`whoami` shows the user; `hostname` shows the machine name.",
            "hostname",
        ),
        // --- l1-nav: pwd, ls, cd ---
        mc(
            "q-pwd-mc-1",
            "cmd:pwd",
            "pwd",
            "l1-nav",
            ReviewQuestionType::MultipleChoice,
            "What does the `pwd` command display?",
            None,
            &[
                "The absolute path of your current working directory.",
                "All files and folders inside the current directory.",
                "The contents of a password file.",
                "Only the parent directory above your current location.",
            ],
            0,
            "`pwd` stands for 'print working directory' and outputs your exact absolute path from `/`.",
            "Use `pwd` to confirm where you are before creating, moving, or deleting files.",
            "pwd",
        ),
        mini_task(
            "q-pwd-task-1",
            "cmd:pwd",
            "pwd",
            "l1-nav",
            "Quick task: print your current working directory path.",
            vec![],
            vec![
                CheckRule::ExitCode { value: "0".into() },
                CheckRule::CommandUsed { value: "pwd".into() },
                CheckRule::StdoutContains { value: "/".into() },
            ],
            "pwd",
            "`pwd` prints the full path from the virtual root `/`.",
            "Type `pwd` with no arguments to see your active folder.",
        ),
        mc(
            "q-ls-cmd-1",
            "cmd:ls",
            "ls",
            "l1-nav",
            ReviewQuestionType::CommandIdentification,
            "Which command lists both hidden dotfiles and detailed permissions/sizes in the current directory?",
            None,
            &["ls -la", "ls -d", "cat -a", "pwd -l"],
            0,
            "Combining `-l` (long listing format) and `-a` (all files, including dotfiles starting with `.`) shows full metadata for every entry.",
            "`-a` reveals hidden dotfiles like `.bashrc`, while `-l` displays permissions, owner, and size.",
            "ls -la",
        ),
        mc(
            "q-ls-mistake-1",
            "cmd:ls",
            "ls",
            "l1-nav",
            ReviewQuestionType::FindMistake,
            "A student ran `ls` in their home directory and expected to see `.bashrc`, but it was missing. What went wrong?",
            Some("ls ~"),
            &[
                "Plain `ls` hides dotfiles; add `-a` (`ls -a ~`) to include hidden files.",
                "`ls` cannot inspect the home directory `~`.",
                "`.bashrc` can only be viewed with `pwd`.",
                "`ls` requires `sudo` to show files inside `~`.",
            ],
            0,
            "In Linux, filenames starting with `.` are hidden by default. Passing `-a` tells `ls` to include them.",
            "Remember `-a` for 'all' whenever you are looking for config dotfiles.",
            "ls -la ~",
        ),
        mc(
            "q-cd-mc-1",
            "cmd:cd",
            "cd",
            "l1-nav",
            ReviewQuestionType::MultipleChoice,
            "What does running `cd ..` do?",
            None,
            &[
                "Moves up one level to the parent directory.",
                "Jumps directly to the root directory `/`.",
                "Returns to the previous directory you visited.",
                "Refreshes the current directory without moving.",
            ],
            0,
            "`..` always refers to the parent directory, so `cd ..` moves one level upward in the filesystem tree.",
            "`cd ..` goes up one folder, `cd ~` goes home, and `cd -` toggles back to your previous directory.",
            "cd ..",
        ),
        mc(
            "q-cd-predict-1",
            "cmd:cd",
            "cd",
            "l1-nav",
            ReviewQuestionType::PredictOutput,
            "If you start in `/home/learner/projects` and run the commands below, what will `pwd` print?",
            Some("cd ..\npwd"),
            &[
                "/home/learner",
                "/home/learner/projects",
                "/home",
                "/",
            ],
            0,
            "Moving up one level from `/home/learner/projects` places you in `/home/learner`.",
            "Each `..` segment climbs one directory level closer to `/`.",
            "cd .. && pwd",
        ),
        // --- l1-files: mkdir, touch, echo ---
        mc(
            "q-mkdir-mistake-1",
            "cmd:mkdir",
            "mkdir",
            "l1-files",
            ReviewQuestionType::FindMistake,
            "Why does `mkdir /tmp/app/logs/2026` fail when `/tmp/app` does not exist yet?",
            Some("mkdir /tmp/app/logs/2026"),
            &[
                "It is missing `-p` to create missing parent directories automatically.",
                "`mkdir` can only create directories inside `/home`.",
                "Directory names cannot contain numbers.",
                "`mkdir` requires a trailing `/` at the end of the path.",
            ],
            0,
            "`mkdir -p` creates any missing parent directories along the path without failing if they already exist.",
            "Use `mkdir -p a/b/c` whenever creating nested folder structures.",
            "mkdir -p /tmp/app/logs/2026",
        ),
        mini_task(
            "q-mkdir-task-1",
            "cmd:mkdir",
            "mkdir",
            "l1-files",
            "Quick task: create the nested directory `/tmp/review/web/logs` in a single command.",
            vec![],
            vec![
                CheckRule::ExitCode { value: "0".into() },
                CheckRule::CommandUsed { value: "mkdir".into() },
                CheckRule::DirExists { value: "/tmp/review/web/logs".into() },
            ],
            "mkdir -p /tmp/review/web/logs",
            "`mkdir -p` creates `/tmp/review`, `/tmp/review/web`, and `/tmp/review/web/logs` cleanly in one step.",
            "Remember `-p` ('parents') for nested directories.",
        ),
        mc(
            "q-touch-cmd-1",
            "cmd:touch",
            "touch",
            "l1-files",
            ReviewQuestionType::CommandIdentification,
            "Which command quickly creates an empty file named `notes.txt` if it does not exist?",
            None,
            &["touch notes.txt", "mkdir notes.txt", "cat notes.txt", "ls notes.txt"],
            0,
            "`touch` creates a new empty file when the path does not exist, or updates its modification timestamp if it already exists.",
            "Use `touch` for empty files and `mkdir` for directories.",
            "touch notes.txt",
        ),
        mini_task(
            "q-touch-task-1",
            "cmd:touch",
            "touch",
            "l1-files",
            "Quick task: create an empty file at `/tmp/review/ready.txt`.",
            vec![VfsSetupAction::Mkdir { path: "/tmp/review".into(), mode: None, owner: None, group: None }],
            vec![
                CheckRule::ExitCode { value: "0".into() },
                CheckRule::FileExists { value: "/tmp/review/ready.txt".into() },
            ],
            "touch /tmp/review/ready.txt",
            "`touch /tmp/review/ready.txt` creates an empty file without needing an editor.",
            "Run `touch <path>` to create an empty file.",
        ),
        mc(
            "q-echo-predict-1",
            "cmd:echo",
            "echo",
            "l1-files",
            ReviewQuestionType::PredictOutput,
            "What is stored inside `/tmp/msg.txt` after running these two commands?",
            Some("echo first > /tmp/msg.txt\necho second >> /tmp/msg.txt"),
            &[
                "Two lines: `first` followed by `second`.",
                "Only `second` because `>>` overwrites the file.",
                "Only `first` because `>>` is ignored when a file exists.",
                "Nothing — `echo` only prints to the screen.",
            ],
            0,
            "`>` creates or overwrites the file with `first`, and `>>` appends `second` on a new line.",
            "Single `>` overwrites; double `>>` appends.",
            "echo \"hello\" >> /tmp/msg.txt",
        ),
        mini_task(
            "q-echo-task-1",
            "cmd:echo",
            "echo",
            "l1-files",
            "Quick task: write the word `online` into `/tmp/review/status.txt` using `echo` and redirection.",
            vec![VfsSetupAction::Mkdir { path: "/tmp/review".into(), mode: None, owner: None, group: None }],
            vec![
                CheckRule::ExitCode { value: "0".into() },
                CheckRule::FileContains {
                    path: "/tmp/review/status.txt".into(),
                    value: "online".into(),
                },
            ],
            "echo online > /tmp/review/status.txt",
            "Combining `echo` with `>` writes text directly into a file.",
            "Use `echo TEXT > FILE` to write a quick line into a file.",
        ),
        // --- l1-reading: cat, head, tail, wc ---
        mc(
            "q-cat-mc-1",
            "cmd:cat",
            "cat",
            "l1-reading",
            ReviewQuestionType::MultipleChoice,
            "When is `cat` most useful compared to `head` or `tail`?",
            None,
            &[
                "Displaying the entire contents of short files or concatenating multiple files.",
                "Showing only the last 10 lines of a growing log file.",
                "Counting how many words are inside a directory.",
                "Renaming a file in place.",
            ],
            0,
            "`cat` outputs complete file contents sequentially—ideal for short configs or joining files together.",
            "Use `cat` for short files, and `head`/`tail` when you only want the start or end of large logs.",
            "cat /etc/os-release",
        ),
        mc(
            "q-head-cmd-1",
            "cmd:head",
            "head",
            "l1-reading",
            ReviewQuestionType::CommandIdentification,
            "Which command prints only the first 5 lines of `/var/log/syslog`?",
            None,
            &[
                "head -n 5 /var/log/syslog",
                "tail -n 5 /var/log/syslog",
                "wc -l 5 /var/log/syslog",
                "cat -5 /var/log/syslog",
            ],
            0,
            "`head -n 5` displays the top 5 lines of a file (by default `head` prints 10 lines).",
            "`head -n N` = top N lines; `tail -n N` = bottom N lines.",
            "head -n 5 /var/log/syslog",
        ),
        mc(
            "q-tail-cmd-1",
            "cmd:tail",
            "tail",
            "l1-reading",
            ReviewQuestionType::CommandIdentification,
            "You want to see the most recent 20 log entries at the bottom of `/var/log/syslog`. Which command should you run?",
            None,
            &[
                "tail -n 20 /var/log/syslog",
                "head -n 20 /var/log/syslog",
                "wc -n 20 /var/log/syslog",
                "ls -n 20 /var/log/syslog",
            ],
            0,
            "Log files append new events at the bottom, so `tail -n 20` shows the 20 newest lines.",
            "Reach for `tail -n N` whenever inspecting recent log entries.",
            "tail -n 20 /var/log/syslog",
        ),
        mc(
            "q-wc-predict-1",
            "cmd:wc",
            "wc",
            "l1-reading",
            ReviewQuestionType::PredictOutput,
            "What does `wc -l` count when given a text file?",
            Some("wc -l /etc/passwd"),
            &[
                "The number of lines in the file.",
                "The number of characters in the longest line.",
                "The file size in kilobytes.",
                "The number of empty directories.",
            ],
            0,
            "The `-l` flag restricts `wc` (word count) to counting newline-terminated lines.",
            "`wc -l` counts lines, `-w` counts words, and `-c` counts bytes.",
            "wc -l /etc/passwd",
        ),
        mini_task(
            "q-wc-task-1",
            "cmd:wc",
            "wc",
            "l1-reading",
            "Quick task: count the number of lines in `/tmp/review/items.txt` using `wc -l`.",
            vec![
                VfsSetupAction::Mkdir { path: "/tmp/review".into(), mode: None, owner: None, group: None },
                VfsSetupAction::WriteFile {
                    path: "/tmp/review/items.txt".into(),
                    content: "alpha\nbeta\ngamma\n".into(),
                    mode: None,
                    owner: None,
                    group: None,
                },
            ],
            vec![
                CheckRule::ExitCode { value: "0".into() },
                CheckRule::CommandUsed { value: "wc".into() },
                CheckRule::StdoutContains { value: "3".into() },
            ],
            "wc -l /tmp/review/items.txt",
            "`wc -l` counts the 3 lines (`alpha`, `beta`, `gamma`) in the file.",
            "Pass `-l` to `wc` to count lines.",
        ),
        // --- l2-manip: cp, mv, rm ---
        mc(
            "q-cp-mistake-1",
            "cmd:cp",
            "cp",
            "l2-manip",
            ReviewQuestionType::FindMistake,
            "Why does `cp /tmp/project /tmp/project-backup` fail when `/tmp/project` is a directory?",
            Some("cp /tmp/project /tmp/project-backup"),
            &[
                "Copying a directory requires the recursive flag `-r` (`cp -r`).",
                "`cp` can never copy directories; only `mv` can.",
                "The destination folder must be created with `touch` first.",
                "Source and destination paths must be reversed.",
            ],
            0,
            "By default `cp` copies individual files. Add `-r` (recursive) to copy directories and their contents.",
            "Always add `-r` when copying a folder with `cp`.",
            "cp -r /tmp/project /tmp/project-backup",
        ),
        mc(
            "q-mv-mc-1",
            "cmd:mv",
            "mv",
            "l2-manip",
            ReviewQuestionType::MultipleChoice,
            "What happens when you run `mv draft.txt report.txt` in the same directory?",
            None,
            &[
                "It renames `draft.txt` to `report.txt`.",
                "It keeps `draft.txt` and creates a duplicate called `report.txt`.",
                "It appends `draft.txt` onto the end of `report.txt`.",
                "It creates a symbolic link named `report.txt`.",
            ],
            0,
            "In Linux, renaming a file is simply moving it to a new name in the same directory with `mv`.",
            "`cp` duplicates; `mv` moves or renames.",
            "mv draft.txt report.txt",
        ),
        mini_task(
            "q-mv-task-1",
            "cmd:mv",
            "mv",
            "l2-manip",
            "Quick task: rename `/tmp/review/old.txt` to `/tmp/review/new.txt`.",
            vec![
                VfsSetupAction::Mkdir { path: "/tmp/review".into(), mode: None, owner: None, group: None },
                VfsSetupAction::WriteFile {
                    path: "/tmp/review/old.txt".into(),
                    content: "hello\n".into(),
                    mode: None,
                    owner: None,
                    group: None,
                },
            ],
            vec![
                CheckRule::ExitCode { value: "0".into() },
                CheckRule::FileExists { value: "/tmp/review/new.txt".into() },
                CheckRule::FileNotExists { value: "/tmp/review/old.txt".into() },
            ],
            "mv /tmp/review/old.txt /tmp/review/new.txt",
            "`mv` renames the file in place without leaving the old name behind.",
            "Syntax: `mv SOURCE DESTINATION`.",
        ),
        mc(
            "q-rm-mistake-1",
            "cmd:rm",
            "rm",
            "l2-manip",
            ReviewQuestionType::FindMistake,
            "Why does `rm /tmp/old_logs` print an error saying it is a directory?",
            Some("rm /tmp/old_logs"),
            &[
                "`rm` refuses to delete directories unless you pass `-r` (recursive).",
                "Files inside `/tmp` cannot be deleted.",
                "`rm` only removes hidden dotfiles.",
                "You must run `cat` on a directory before removing it.",
            ],
            0,
            "As a safeguard, `rm` only removes regular files unless `-r` is specified to remove a directory tree.",
            "Double-check the path before running `rm -r`—there is no Trash bin in a Linux shell.",
            "rm -r /tmp/old_logs",
        ),
        // --- l2-links: ln ---
        mc(
            "q-ln-cmd-1",
            "cmd:ln",
            "ln",
            "l2-links",
            ReviewQuestionType::CommandIdentification,
            "Which command creates a symbolic link named `current` pointing to `/opt/releases/v2`?",
            None,
            &[
                "ln -s /opt/releases/v2 current",
                "ln -s current /opt/releases/v2",
                "cp -s /opt/releases/v2 current",
                "mv -l /opt/releases/v2 current",
            ],
            0,
            "`ln -s TARGET LINK_NAME` puts the existing target first and the new symlink name second.",
            "Remember the order: `ln -s <target> <link_name>` (just like `cp <src> <dst>`).",
            "ln -s /opt/releases/v2 current",
        ),
        // --- l2-perms: chmod ---
        mc(
            "q-chmod-predict-1",
            "cmd:chmod",
            "chmod",
            "l2-perms",
            ReviewQuestionType::PredictOutput,
            "After running `chmod 755 deploy.sh`, what permission string will `ls -l deploy.sh` show?",
            Some("chmod 755 deploy.sh"),
            &[
                "-rwxr-xr-x",
                "-rw-r--r--",
                "-rwx------",
                "-r-xr-xr-x",
            ],
            0,
            "Octal `7` = `rwx` (4+2+1) for owner, and `5` = `r-x` (4+1) for group and others.",
            "Read=4, Write=2, Execute=1. Add them per digit: Owner · Group · Others.",
            "chmod 755 deploy.sh",
        ),
        mc(
            "q-chmod-cmd-1",
            "cmd:chmod",
            "chmod",
            "l2-perms",
            ReviewQuestionType::CommandIdentification,
            "Which permission mode restricts an SSH private key `id_ed25519` so ONLY the owner can read and write it?",
            None,
            &[
                "chmod 600 id_ed25519",
                "chmod 777 id_ed25519",
                "chmod 644 id_ed25519",
                "chmod 755 id_ed25519",
            ],
            0,
            "`600` grants `rw-` (4+2) to the owner and `---` (0) to group and everyone else—standard for private keys.",
            "Use `600` for secrets/private keys and `755` for shared executable scripts.",
            "chmod 600 ~/.ssh/id_ed25519",
        ),
        mini_task(
            "q-chmod-task-1",
            "cmd:chmod",
            "chmod",
            "l2-perms",
            "Quick task: make `/tmp/review/run.sh` executable with permissions `755`.",
            vec![
                VfsSetupAction::Mkdir { path: "/tmp/review".into(), mode: None, owner: None, group: None },
                VfsSetupAction::WriteFile {
                    path: "/tmp/review/run.sh".into(),
                    content: "#!/bin/bash\necho ok\n".into(),
                    mode: Some("644".into()),
                    owner: None,
                    group: None,
                },
            ],
            vec![
                CheckRule::ExitCode { value: "0".into() },
                CheckRule::CommandUsed { value: "chmod".into() },
                CheckRule::FileMode {
                    path: "/tmp/review/run.sh".into(),
                    value: "755".into(),
                },
            ],
            "chmod 755 /tmp/review/run.sh",
            "`chmod 755` sets `rwxr-xr-x` so the script can be executed directly.",
            "7 = rwx, 5 = r-x. Run `chmod 755 <file>`.",
        ),
        // --- l2-find-own: chown, find ---
        mc(
            "q-chown-mc-1",
            "cmd:chown",
            "chown",
            "l2-find-own",
            ReviewQuestionType::MultipleChoice,
            "What does `sudo chown www-data:www-data /var/www/html` change?",
            None,
            &[
                "Both the owner user and the owning group of `/var/www/html` to `www-data`.",
                "The read/write/execute permission bits to 755.",
                "The hostname of the web server.",
                "Only the filename of `/var/www/html`.",
            ],
            0,
            "`chown USER:GROUP PATH` updates the file's user and group ownership; changing ownership to another user requires `sudo`.",
            "`chmod` changes permissions (rwx); `chown` changes who owns the file.",
            "sudo chown www-data:www-data /var/www/html",
        ),
        mc(
            "q-find-cmd-1",
            "cmd:find",
            "find",
            "l2-find-own",
            ReviewQuestionType::CommandIdentification,
            "Which command searches recursively under `/var/log` for files ending in `.log`?",
            None,
            &[
                "find /var/log -type f -name '*.log'",
                "grep -r '*.log' /var/log",
                "ls -f /var/log/*.log",
                "which /var/log *.log",
            ],
            0,
            "`find` traverses directories recursively and filters by type (`-type f` for files) and filename pattern (`-name '*.log'`).",
            "`find` locates files by name/type/size; `grep` searches text inside files.",
            "find /var/log -type f -name '*.log'",
        ),
        // --- l3-proc: ps, kill ---
        mc(
            "q-ps-mc-1",
            "cmd:ps",
            "ps",
            "l3-proc",
            ReviewQuestionType::MultipleChoice,
            "Why do Linux administrators commonly run `ps aux`?",
            None,
            &[
                "To view a snapshot of all running processes across all users, including PIDs and commands.",
                "To permanently stop background daemons.",
                "To display disk partition sizes.",
                "To edit system configuration files.",
            ],
            0,
            "`ps aux` lists every process on the system along with its user, PID, CPU/memory metrics, and command line.",
            "Use `ps aux | grep nginx` to quickly locate a specific process ID (PID).",
            "ps aux",
        ),
        mc(
            "q-kill-mc-1",
            "cmd:kill",
            "kill",
            "l3-proc",
            ReviewQuestionType::MultipleChoice,
            "What is the difference between `kill <PID>` (SIGTERM) and `kill -9 <PID>` (SIGKILL)?",
            None,
            &[
                "`SIGTERM` asks the process to shut down gracefully; `SIGKILL` (`-9`) terminates it immediately without cleanup.",
                "`kill -9` restarts the process instead of stopping it.",
                "`SIGTERM` deletes the binary file on disk.",
                "There is no difference; both send the same signal.",
            ],
            0,
            "Always try plain `kill <PID>` (`SIGTERM`, 15) first so the program can flush buffers and exit cleanly; reserve `-9` for frozen processes.",
            "Graceful first (`kill PID`), forceful last (`kill -9 PID`).",
            "kill 1420",
        ),
        // --- l3-users: sudo ---
        mc(
            "q-sudo-mc-1",
            "cmd:sudo",
            "sudo",
            "l3-users",
            ReviewQuestionType::MultipleChoice,
            "Why is using `sudo` for single administrative commands preferred over staying logged in as `root`?",
            None,
            &[
                "It limits elevated privileges to one command at a time, reducing accidental system damage.",
                "`root` cannot run commands in `/etc`.",
                "`sudo` makes every command run 10x faster.",
                "`sudo` disables file permissions permanently.",
            ],
            0,
            "Following least privilege with `sudo` keeps everyday commands safely unprivileged while granting admin access only when needed.",
            "Prefix admin commands like package installs or `chown` with `sudo`.",
            "sudo apt update",
        ),
        // --- l3-services: systemctl, journalctl ---
        mc(
            "q-systemctl-cmd-1",
            "cmd:systemctl",
            "systemctl",
            "l3-services",
            ReviewQuestionType::CommandIdentification,
            "Which command checks whether the `nginx` service is currently active and running?",
            None,
            &[
                "systemctl status nginx",
                "journalctl start nginx",
                "ps status nginx",
                "chmod status nginx",
            ],
            0,
            "`systemctl status <service>` reports the unit state (`active`/`inactive`), PID, and summary details.",
            "Use `systemctl status`, `start`, `stop`, and `restart` to manage services.",
            "systemctl status nginx",
        ),
        mc(
            "q-journalctl-cmd-1",
            "cmd:journalctl",
            "journalctl",
            "l3-services",
            ReviewQuestionType::CommandIdentification,
            "How do you inspect systemd log messages specifically for the `nginx` unit?",
            None,
            &[
                "journalctl -u nginx",
                "systemctl -u nginx",
                "cat -u nginx",
                "find -u nginx",
            ],
            0,
            "`journalctl -u <unit>` filters the system journal to entries emitted by that specific service.",
            "Think `-u` for 'unit' when filtering logs with `journalctl`.",
            "journalctl -u nginx -n 20",
        ),
        // --- l3-storage: df, du, tar ---
        mc(
            "q-df-mc-1",
            "cmd:df",
            "df",
            "l3-storage",
            ReviewQuestionType::MultipleChoice,
            "How do `df -h` and `du -sh <dir>` differ?",
            None,
            &[
                "`df -h` shows free/used space across mounted filesystems; `du -sh` measures the size of a specific folder.",
                "`df` deletes files while `du` duplicates them.",
                "`du` shows RAM usage while `df` shows CPU load.",
                "They produce identical output.",
            ],
            0,
            "Use `df -h` ('disk free', human-readable) to check overall partition capacity, then `du -sh` ('disk usage') to pinpoint large folders.",
            "`df` = Disk Free (filesystems); `du` = Disk Usage (folders/files).",
            "df -h",
        ),
        mc(
            "q-du-cmd-1",
            "cmd:du",
            "du",
            "l3-storage",
            ReviewQuestionType::CommandIdentification,
            "Which command displays a single human-readable total size summary for `/var/log`?",
            None,
            &[
                "du -sh /var/log",
                "df -sh /var/log",
                "ls -sh /var/log",
                "wc -sh /var/log",
            ],
            0,
            "`-s` summarizes into a single total for the directory, and `-h` prints human-readable units (K/M/G).",
            "Remember `du -sh <path>` for a quick folder size summary.",
            "du -sh /var/log",
        ),
        mc(
            "q-tar-cmd-1",
            "cmd:tar",
            "tar",
            "l3-storage",
            ReviewQuestionType::CommandIdentification,
            "Which `tar` command creates a gzip-compressed archive `backup.tar.gz` from `/tmp/data`?",
            None,
            &[
                "tar -czf backup.tar.gz /tmp/data",
                "tar -xzf backup.tar.gz /tmp/data",
                "tar -tzf backup.tar.gz /tmp/data",
                "gzip -r backup.tar.gz /tmp/data",
            ],
            0,
            "`-c` creates an archive, `-z` applies gzip compression, and `-f` names the output archive file. (`-x` extracts and `-t` lists.)",
            "Create = `-czf`, Extract = `-xzf`, List = `-tzf`.",
            "tar -czf backup.tar.gz /tmp/data",
        ),
        // --- l4-pipes: grep, sort, uniq ---
        mc(
            "q-grep-cmd-1",
            "cmd:grep",
            "grep",
            "l4-pipes",
            ReviewQuestionType::CommandIdentification,
            "Which command finds all lines containing `error` (ignoring upper/lowercase) inside `/var/log/syslog`?",
            None,
            &[
                "grep -i error /var/log/syslog",
                "find -i error /var/log/syslog",
                "cat -i error /var/log/syslog",
                "sort -i error /var/log/syslog",
            ],
            0,
            "`grep -i` performs a case-insensitive search, matching `error`, `Error`, and `ERROR`.",
            "`-i` = ignore case, `-n` = show line numbers, `-v` = invert match.",
            "grep -i error /var/log/syslog",
        ),
        mini_task(
            "q-grep-task-1",
            "cmd:grep",
            "grep",
            "l4-pipes",
            "Quick task: print only lines containing `ERROR` from `/tmp/review/app.log` using `grep`.",
            vec![
                VfsSetupAction::Mkdir { path: "/tmp/review".into(), mode: None, owner: None, group: None },
                VfsSetupAction::WriteFile {
                    path: "/tmp/review/app.log".into(),
                    content: "INFO startup ok\nERROR disk full\nINFO health check\n".into(),
                    mode: None,
                    owner: None,
                    group: None,
                },
            ],
            vec![
                CheckRule::ExitCode { value: "0".into() },
                CheckRule::CommandUsed { value: "grep".into() },
                CheckRule::StdoutContains {
                    value: "ERROR disk full".into(),
                },
                CheckRule::StdoutRegex {
                    value: "^ERROR disk full\\s*$".into(),
                },
            ],
            "grep ERROR /tmp/review/app.log",
            "`grep ERROR /tmp/review/app.log` filters stdout down to the matching error line.",
            "Syntax: `grep PATTERN FILE`.",
        ),
        mc(
            "q-sort-mc-1",
            "cmd:sort",
            "sort",
            "l4-pipes",
            ReviewQuestionType::MultipleChoice,
            "Why do you usually pipe output into `sort` right before running `uniq`?",
            None,
            &[
                "`uniq` only removes consecutive duplicate lines, so sorting groups identical lines together first.",
                "`uniq` cannot read from standard input unless `sort` runs first.",
                "`sort` deletes blank lines that would crash `uniq`.",
                "`sort` converts text to lowercase automatically.",
            ],
            0,
            "`uniq` compares each line only with the one immediately before it, so `sort | uniq` is the standard idiom for full deduplication.",
            "Remember the classic pipeline pair: `sort | uniq -c`.",
            "sort names.txt | uniq -c",
        ),
        mc(
            "q-uniq-predict-1",
            "cmd:uniq",
            "uniq",
            "l4-pipes",
            ReviewQuestionType::PredictOutput,
            "What does adding `-c` to `uniq` (`sort log.txt | uniq -c`) include in the output?",
            Some("sort log.txt | uniq -c"),
            &[
                "A prefix count showing how many times each unique line appeared.",
                "Only lines that contain numbers.",
                "The byte size of each line.",
                "Line numbers from the original file.",
            ],
            0,
            "`uniq -c` counts consecutive occurrences—ideal for tallying top IPs or frequent error messages in logs.",
            "`sort | uniq -c | sort -nr` ranks the most common entries at the top.",
            "sort log.txt | uniq -c",
        ),
        // --- l4-env: env, export ---
        mc(
            "q-env-cmd-1",
            "cmd:env",
            "env",
            "l4-env",
            ReviewQuestionType::CommandIdentification,
            "Which command lists the current exported environment variables in your shell session?",
            None,
            &["env", "ls -e", "cat $PATH", "pwd -e"],
            0,
            "`env` prints all exported environment variables such as `HOME`, `USER`, and `PATH`.",
            "Run `env | grep PATH` to quickly inspect a specific variable.",
            "env",
        ),
        mc(
            "q-export-mc-1",
            "cmd:export",
            "export",
            "l4-env",
            ReviewQuestionType::MultipleChoice,
            "What is the difference between `APP_ENV=prod` and `export APP_ENV=prod`?",
            None,
            &[
                "`export` makes the variable available to child processes and scripts launched from the shell.",
                "`export` saves the variable permanently to `/etc/passwd`.",
                "Without `export`, variables cannot be echoed in the same shell.",
                "`export` encrypts the variable value.",
            ],
            0,
            "Plain shell variables live only inside the current shell; `export` passes them into the environment of child commands and scripts.",
            "Use `export KEY=value` when scripts or tools need to read your configuration variable.",
            "export APP_ENV=prod",
        ),
        // --- l4-text: cut ---
        mc(
            "q-cut-predict-1",
            "cmd:cut",
            "cut",
            "l4-text",
            ReviewQuestionType::PredictOutput,
            "What does `echo \"alice:admin:1001\" | cut -d: -f1` output?",
            Some("echo \"alice:admin:1001\" | cut -d: -f1"),
            &["alice", "admin", "1001", "alice:admin"],
            0,
            "`-d:` sets the field delimiter to `:` and `-f1` extracts the first field (`alice`).",
            "Use `-d` for delimiter and `-f` for field number when parsing colon- or comma-separated files.",
            "cut -d: -f1 /etc/passwd",
        ),
        // --- l5-streams: sed, awk, xargs ---
        mc(
            "q-sed-predict-1",
            "cmd:sed",
            "sed",
            "l5-streams",
            ReviewQuestionType::PredictOutput,
            "What does `echo \"foo bar foo\" | sed 's/foo/baz/g'` output?",
            Some("echo \"foo bar foo\" | sed 's/foo/baz/g'"),
            &[
                "baz bar baz",
                "baz bar foo",
                "foo bar baz",
                "foo bar foo",
            ],
            0,
            "The trailing `g` (global) flag replaces every match on the line rather than only the first occurrence.",
            "Without `g`, `sed 's/old/new/'` only replaces the first match per line.",
            "sed 's/foo/baz/g' file.txt",
        ),
        mc(
            "q-awk-predict-1",
            "cmd:awk",
            "awk",
            "l5-streams",
            ReviewQuestionType::PredictOutput,
            "What does `echo \"nginx 404 /missing\" | awk '{print $2}'` output?",
            Some("echo \"nginx 404 /missing\" | awk '{print $2}'"),
            &["404", "nginx", "/missing", "nginx 404 /missing"],
            0,
            "`awk` splits each input line by whitespace into fields `$1`, `$2`, `$3`, ... (`$0` is the whole line).",
            "Reach for `awk '{print $N}'` when extracting whitespace-delimited columns from command output.",
            "awk '{print $1, $2}' access.log",
        ),
        mc(
            "q-xargs-mc-1",
            "cmd:xargs",
            "xargs",
            "l5-streams",
            ReviewQuestionType::MultipleChoice,
            "What role does `xargs` play in a pipeline like `find /tmp -name '*.log' | xargs wc -l`?",
            None,
            &[
                "It converts lines from standard input into command-line arguments for `wc -l`.",
                "It sorts filenames alphabetically.",
                "It compresses each file with gzip.",
                "It runs the command only if the previous command failed.",
            ],
            0,
            "Many tools expect filenames as arguments rather than on stdin; `xargs` bridges stdout lines into arguments cleanly.",
            "Use `xargs` when chaining `find` into commands that take filename arguments.",
            "find /tmp -name '*.log' | xargs wc -l",
        ),
        // --- l5-scripting: bash ---
        mc(
            "q-bash-mc-1",
            "cmd:bash",
            "bash",
            "l5-scripting",
            ReviewQuestionType::MultipleChoice,
            "Inside a Bash script, what does `$1` represent?",
            None,
            &[
                "The first command-line argument passed to the script.",
                "The exit status of the previous command.",
                "The total number of arguments passed.",
                "The script's own filename.",
            ],
            0,
            "Positional parameters `$1`, `$2`, ... hold arguments passed to a script (`$0` is the script name, `$#` is the count, and `$?` is the last exit code).",
            "Remember: `$1` = first argument, `$#` = argument count, `$?` = last exit code.",
            "bash deploy.sh production",
        ),
        // --- l5-network: ip, ss, curl ---
        mc(
            "q-ip-cmd-1",
            "cmd:ip",
            "ip",
            "l5-network",
            ReviewQuestionType::CommandIdentification,
            "Which modern Linux command displays network interfaces and assigned IP addresses?",
            None,
            &["ip addr", "ss -i", "curl -a", "ping -i"],
            0,
            "`ip addr` (short for `ip address show`) is the modern replacement for `ifconfig`.",
            "Use `ip addr` for IP addresses and `ip route` for routing tables.",
            "ip addr",
        ),
        mc(
            "q-ss-cmd-1",
            "cmd:ss",
            "ss",
            "l5-network",
            ReviewQuestionType::CommandIdentification,
            "Which command shows listening TCP/UDP sockets and port numbers?",
            None,
            &["ss -tuln", "ip -tuln", "curl -tuln", "ps -tuln"],
            0,
            "`ss -tuln` lists TCP (`-t`), UDP (`-u`), listening (`-l`) sockets with numeric ports (`-n`).",
            "Think `ss` = 'socket statistics' to verify which service is listening on a port.",
            "ss -tuln",
        ),
        mc(
            "q-curl-cmd-1",
            "cmd:curl",
            "curl",
            "l5-network",
            ReviewQuestionType::CommandIdentification,
            "Which flag tells `curl` to fetch only the HTTP response headers (such as status `200 OK`)?",
            None,
            &[
                "curl -I http://localhost",
                "curl -r http://localhost",
                "curl -l http://localhost",
                "curl -p http://localhost",
            ],
            0,
            "`curl -I` sends a HEAD request and prints only the HTTP response headers, making health checks fast and clean.",
            "Use `curl -I URL` for quick HTTP status header checks.",
            "curl -I http://localhost",
        ),
        // --- l5-packages: apt ---
        mc(
            "q-apt-mistake-1",
            "cmd:apt",
            "apt",
            "l5-packages",
            ReviewQuestionType::FindMistake,
            "On Ubuntu/Debian, why should you run `sudo apt update` before installing packages with `sudo apt install`?",
            Some("sudo apt update && sudo apt install htop"),
            &[
                "`apt update` refreshes the local package index so `apt install` knows about current package versions.",
                "`apt update` automatically uninstalls unused packages.",
                "`apt install` will delete `/etc/apt` without it.",
                "`apt update` switches the distro from Ubuntu to Arch.",
            ],
            0,
            "`apt update` downloads fresh package metadata from configured repositories without upgrading installed packages yet.",
            "Always refresh metadata first: `sudo apt update`, then `sudo apt install <pkg>`.",
            "sudo apt update && sudo apt install htop",
        ),
    ]
}

pub fn find_question(question_id: &str) -> Option<RetentionQuestion> {
    question_bank().into_iter().find(|q| q.id == question_id)
}

impl RetentionState {
    /// Marks all trackable concepts introduced in or covered by a completed lesson as learned.
    /// Returns newly added concept IDs.
    pub fn record_lesson_learned(
        &mut self,
        lesson_id: &str,
        commands_covered: &[String],
        now: DateTime<Utc>,
    ) -> Vec<String> {
        let now_str = now.to_rfc3339();
        let mut added = Vec::new();
        for def in concept_catalog() {
            let matches_lesson = def.introduced_in_lesson == lesson_id
                || commands_covered.iter().any(|c| c == def.command);
            if !matches_lesson {
                continue;
            }
            if self.concepts.contains_key(def.concept_id) {
                continue;
            }
            self.concepts.insert(
                def.concept_id.to_string(),
                ConceptProgress {
                    concept_id: def.concept_id.to_string(),
                    command: def.command.to_string(),
                    introduced_in_lesson: lesson_id.to_string(),
                    first_learned_at: now_str.clone(),
                    last_reviewed_at: None,
                    correct_reviews: 0,
                    incorrect_reviews: 0,
                    hesitant_reviews: 0,
                    consecutive_correct: 0,
                    consecutive_incorrect: 0,
                    schedule_step: 0,
                    interval_days: 0,
                    ease_factor: default_ease_factor(),
                    due_on_next_lesson: true,
                    next_review_at: None,
                    postponed_for_lesson: None,
                    needs_practice: false,
                    history: Vec::new(),
                },
            );
            added.push(def.concept_id.to_string());
        }
        added
    }

    /// Backfills concepts from already-completed lessons (safe migration for existing users).
    pub fn sync_completed_lessons(
        &mut self,
        completed_lessons: &BTreeSet<String>,
        all_lessons: &[Lesson],
        now: DateTime<Utc>,
    ) -> usize {
        let mut added_count = 0usize;
        for lesson in all_lessons {
            if completed_lessons.contains(&lesson.id) {
                added_count += self
                    .record_lesson_learned(&lesson.id, &lesson.commands_covered, now)
                    .len();
            }
        }
        added_count
    }

    /// Selects the highest-priority review question for the current context.
    ///
    /// - Never returns questions for unlearned concepts.
    /// - When `current_lesson_id` is `Some`, excludes concepts introduced in that lesson
    ///   and commands in `current_lesson_commands`, and respects per-lesson postponements.
    /// - Prioritizes struggling (`needs_practice`) and overdue/due concepts while mixing
    ///   older & newer items and avoiding recent duplicate questions.
    pub fn select_review(
        &self,
        current_lesson_id: Option<&str>,
        current_lesson_commands: &[String],
        now: DateTime<Utc>,
        force_practice: bool,
    ) -> Option<ActiveReviewPrompt> {
        if self.concepts.is_empty() {
            return None;
        }
        let bank = question_bank();

        let mut eligible: Vec<(&ConceptProgress, i64)> = Vec::new();
        for cp in self.concepts.values() {
            if let Some(lid) = current_lesson_id {
                if cp.introduced_in_lesson == lid {
                    continue;
                }
                if cp.postponed_for_lesson.as_deref() == Some(lid) {
                    continue;
                }
                if current_lesson_commands.iter().any(|c| c == &cp.command) {
                    continue;
                }
            }

            let has_questions = bank.iter().any(|q| q.concept_id == cp.concept_id);
            if !has_questions {
                continue;
            }

            let is_due = cp.is_due(now, current_lesson_id);
            if !is_due && !force_practice {
                continue;
            }

            // Compute priority score (higher = chosen sooner)
            let mut score: i64 = 0;
            if is_due {
                score += 1000;
            }
            if cp.needs_practice {
                score += 500 + (cp.consecutive_incorrect as i64 * 150);
            }
            if cp.due_on_next_lesson {
                score += 220;
            }
            if let Some(next_str) = &cp.next_review_at {
                if let Ok(next_dt) = DateTime::parse_from_rfc3339(next_str) {
                    let overdue_hours = (now - next_dt.with_timezone(&Utc)).num_hours();
                    if overdue_hours > 0 {
                        score += overdue_hours.min(240) * 2;
                    }
                }
            }
            // Gently boost concepts not reviewed recently so older & newer concepts mix naturally
            if let Some(last_str) = &cp.last_reviewed_at {
                if let Ok(last_dt) = DateTime::parse_from_rfc3339(last_str) {
                    let age_hours = (now - last_dt.with_timezone(&Utc)).num_hours().max(0);
                    score += age_hours.min(168);
                }
            } else {
                score += 120;
            }
            // Penalize repeating the exact same concept back-to-back if other concepts exist
            if self.last_concept_id.as_deref() == Some(cp.concept_id.as_str()) {
                score -= 400;
            }
            // Prefer lower-mastery items when practicing on demand
            match cp.mastery() {
                ConceptMastery::New => score += 80,
                ConceptMastery::Learning => score += 110,
                ConceptMastery::Developing => score += 50,
                ConceptMastery::Proficient => score += 20,
                ConceptMastery::Mastered => score += 0,
            }

            eligible.push((cp, score));
        }

        if eligible.is_empty() {
            return None;
        }
        eligible.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.0.concept_id.cmp(&b.0.concept_id))
        });

        let chosen_cp = eligible[0].0;
        let candidates: Vec<RetentionQuestion> = bank
            .into_iter()
            .filter(|q| q.concept_id == chosen_cp.concept_id)
            .collect();

        // Pick a question not in recent_question_ids first; otherwise pick the oldest-used one.
        let question = candidates
            .iter()
            .find(|q| !self.recent_question_ids.contains(&q.id))
            .or_else(|| {
                candidates.iter().min_by_key(|q| {
                    self.recent_question_ids
                        .iter()
                        .position(|id| id == &q.id)
                        .unwrap_or(0)
                })
            })
            .cloned()?;

        let title = find_concept(&chosen_cp.concept_id)
            .map(|c| c.title.to_string())
            .unwrap_or_else(|| chosen_cp.command.clone());

        Some(ActiveReviewPrompt {
            question,
            concept_title: title,
            mastery: chosen_cp.mastery(),
            correct_reviews: chosen_cp.correct_reviews,
            incorrect_reviews: chosen_cp.incorrect_reviews,
            needs_practice: chosen_cp.needs_practice,
            introduced_in_lesson: chosen_cp.introduced_in_lesson.clone(),
            is_surprise: current_lesson_id.is_some(),
        })
    }

    /// Defers a review for the active lesson while keeping it due for future lessons / manual review.
    pub fn postpone(&mut self, concept_id: &str, current_lesson_id: Option<&str>) -> bool {
        if let Some(cp) = self.concepts.get_mut(concept_id) {
            if let Some(lid) = current_lesson_id {
                cp.postponed_for_lesson = Some(lid.to_string());
            }
            return true;
        }
        false
    }

    /// Records the outcome of a review question and updates adaptive spaced-repetition scheduling.
    pub fn record_review(
        &mut self,
        question: &RetentionQuestion,
        correct: bool,
        hesitant: bool,
        now: DateTime<Utc>,
    ) -> ReviewOutcome {
        let now_str = now.to_rfc3339();
        let schedule = if self.schedule_days.is_empty() {
            DEFAULT_SCHEDULE_DAYS.to_vec()
        } else {
            self.schedule_days.clone()
        };

        let cp = self
            .concepts
            .entry(question.concept_id.clone())
            .or_insert_with(|| ConceptProgress {
                concept_id: question.concept_id.clone(),
                command: question.command.clone(),
                introduced_in_lesson: question.introduced_in_lesson.clone(),
                first_learned_at: now_str.clone(),
                last_reviewed_at: None,
                correct_reviews: 0,
                incorrect_reviews: 0,
                hesitant_reviews: 0,
                consecutive_correct: 0,
                consecutive_incorrect: 0,
                schedule_step: 0,
                interval_days: 0,
                ease_factor: default_ease_factor(),
                due_on_next_lesson: true,
                next_review_at: None,
                postponed_for_lesson: None,
                needs_practice: false,
                history: Vec::new(),
            });

        cp.last_reviewed_at = Some(now_str.clone());
        cp.postponed_for_lesson = None;

        let confidence = if !correct {
            ReviewConfidence::Incorrect
        } else if hesitant {
            ReviewConfidence::Hesitant
        } else {
            ReviewConfidence::Confident
        };

        let xp_earned = match confidence {
            ReviewConfidence::Confident => question.xp_reward,
            ReviewConfidence::Hesitant => (question.xp_reward * 2 / 3).max(5),
            ReviewConfidence::Incorrect => 0,
        };

        match confidence {
            ReviewConfidence::Confident => {
                cp.correct_reviews += 1;
                cp.consecutive_correct += 1;
                cp.consecutive_incorrect = 0;
                cp.needs_practice = false;
                cp.due_on_next_lesson = false;
                cp.ease_factor = (cp.ease_factor + 0.12).min(2.8);

                let next_step = (cp.schedule_step + 1).min(schedule.len().saturating_sub(1));
                let next_days = if cp.schedule_step + 1 < schedule.len() {
                    schedule[next_step].max(1)
                } else {
                    ((cp.interval_days.max(30) as f32) * cp.ease_factor)
                        .round()
                        .min(180.0) as u32
                };
                cp.schedule_step = next_step;
                cp.interval_days = next_days;
                cp.next_review_at = Some((now + Duration::days(next_days as i64)).to_rfc3339());
            }
            ReviewConfidence::Hesitant => {
                cp.correct_reviews += 1;
                cp.hesitant_reviews += 1;
                cp.consecutive_correct += 1;
                cp.consecutive_incorrect = 0;
                cp.due_on_next_lesson = false;
                cp.ease_factor = (cp.ease_factor - 0.08).max(1.4);

                // Grow interval more cautiously than a confident recall.
                let next_days = if cp.interval_days == 0 {
                    schedule.get(1).copied().unwrap_or(1).max(1)
                } else {
                    let cautious = ((cp.interval_days as f32) * 1.35).ceil() as u32;
                    cautious.max(cp.interval_days + 1).min(45)
                };
                if cp.schedule_step == 0 && schedule.len() > 1 {
                    cp.schedule_step = 1;
                }
                cp.interval_days = next_days;
                cp.next_review_at = Some((now + Duration::days(next_days as i64)).to_rfc3339());
            }
            ReviewConfidence::Incorrect => {
                cp.incorrect_reviews += 1;
                cp.consecutive_incorrect += 1;
                cp.consecutive_correct = 0;
                cp.needs_practice = true;
                cp.ease_factor = (cp.ease_factor - 0.25).max(1.3);

                // Shorten interval aggressively; repeated mistakes come back on the very next lesson.
                if cp.consecutive_incorrect >= 2 || cp.schedule_step <= 1 {
                    cp.schedule_step = 0;
                    cp.interval_days = 0;
                    cp.due_on_next_lesson = true;
                    cp.next_review_at = None;
                } else {
                    cp.schedule_step = cp.schedule_step.saturating_sub(2).max(1);
                    let shortened = 1u32;
                    cp.interval_days = shortened;
                    cp.due_on_next_lesson = false;
                    cp.next_review_at = Some((now + Duration::days(shortened as i64)).to_rfc3339());
                }
            }
        }

        cp.history.push(ConceptReviewEntry {
            timestamp: now_str.clone(),
            question_id: question.id.clone(),
            question_type: question.question_type,
            correct,
            hesitant,
            interval_after_days: cp.interval_days,
        });
        if cp.history.len() > MAX_CONCEPT_HISTORY {
            let drain = cp.history.len() - MAX_CONCEPT_HISTORY;
            cp.history.drain(0..drain);
        }

        let new_mastery = cp.mastery();
        let next_review_label = cp.next_review_label(now);
        let interval_days = cp.interval_days;
        let needs_practice = cp.needs_practice;

        // Global metrics & deduplication history
        self.total_reviews += 1;
        if correct {
            self.total_correct += 1;
            self.review_streak += 1;
            if self.review_streak > self.best_review_streak {
                self.best_review_streak = self.review_streak;
            }
        } else {
            self.review_streak = 0;
        }

        self.recent_question_ids.retain(|id| id != &question.id);
        self.recent_question_ids.push(question.id.clone());
        if self.recent_question_ids.len() > MAX_RECENT_QUESTIONS {
            let drain = self.recent_question_ids.len() - MAX_RECENT_QUESTIONS;
            self.recent_question_ids.drain(0..drain);
        }
        self.last_concept_id = Some(question.concept_id.clone());

        self.history.insert(
            0,
            GlobalReviewRecord {
                timestamp: now_str,
                concept_id: question.concept_id.clone(),
                command: question.command.clone(),
                question_id: question.id.clone(),
                question_type: question.question_type,
                correct,
                hesitant,
                xp_earned,
            },
        );
        if self.history.len() > MAX_GLOBAL_HISTORY {
            self.history.truncate(MAX_GLOBAL_HISTORY);
        }

        ReviewOutcome {
            question_id: question.id.clone(),
            concept_id: question.concept_id.clone(),
            command: question.command.clone(),
            correct,
            hesitant,
            explanation: question.explanation.clone(),
            reminder: question.reminder.clone(),
            example_command: question.example_command.clone(),
            xp_earned,
            new_mastery,
            next_review_label,
            interval_days,
            review_streak: self.review_streak,
            needs_practice,
        }
    }

    pub fn due_count(&self, now: DateTime<Utc>, current_lesson_id: Option<&str>) -> usize {
        self.concepts
            .values()
            .filter(|cp| cp.is_due(now, current_lesson_id))
            .count()
    }

    pub fn dashboard(&self, now: DateTime<Utc>) -> RetentionDashboard {
        let mut rows: Vec<ConceptDashboardRow> = self
            .concepts
            .values()
            .map(|cp| {
                let title = find_concept(&cp.concept_id)
                    .map(|c| c.title.to_string())
                    .unwrap_or_else(|| cp.command.clone());
                ConceptDashboardRow {
                    concept_id: cp.concept_id.clone(),
                    command: cp.command.clone(),
                    title,
                    introduced_in_lesson: cp.introduced_in_lesson.clone(),
                    mastery: cp.mastery(),
                    correct_reviews: cp.correct_reviews,
                    incorrect_reviews: cp.incorrect_reviews,
                    due_now: cp.is_due(now, None),
                    needs_practice: cp.needs_practice,
                    next_review_label: cp.next_review_label(now),
                    last_reviewed_at: cp.last_reviewed_at.clone(),
                    urgency_score: cp.forgetting_urgency(now),
                }
            })
            .collect();

        // Sort: needs_practice first, then due_now, then highest forgetting urgency, then command name
        rows.sort_by(|a, b| {
            b.needs_practice
                .cmp(&a.needs_practice)
                .then_with(|| b.due_now.cmp(&a.due_now))
                .then_with(|| {
                    b.urgency_score
                        .partial_cmp(&a.urgency_score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.command.cmp(&b.command))
        });

        let due_count = rows.iter().filter(|r| r.due_now).count();
        let needs_practice_count = rows.iter().filter(|r| r.needs_practice).count();
        let mastered_count = rows
            .iter()
            .filter(|r| r.mastery == ConceptMastery::Mastered)
            .count();
        let accuracy_pct = if self.total_reviews == 0 {
            0
        } else {
            ((self.total_correct as u64 * 100) / self.total_reviews as u64) as u32
        };

        RetentionDashboard {
            concepts_learned: rows.len(),
            total_concepts: concept_catalog().len(),
            due_count,
            needs_practice_count,
            mastered_count,
            total_reviews: self.total_reviews,
            accuracy_pct,
            review_streak: self.review_streak,
            best_review_streak: self.best_review_streak,
            schedule_days: self.schedule_days.clone(),
            concepts: rows,
            recent_history: self.history.iter().take(12).cloned().collect(),
        }
    }
}
