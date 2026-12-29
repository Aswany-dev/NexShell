use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::schema::{ChallengeScenario, LearningTrackIndex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MasteryTier {
    Novice,
    Practicing,
    Proficient,
    Mastered,
}

/// Practical-exercise-driven skill level for individual commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillLevel {
    Beginner,
    Intermediate,
    Advanced,
    Mastered,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CommandStats {
    #[serde(default)]
    pub executions: u32,
    #[serde(default)]
    pub successes: u32,
    #[serde(default)]
    pub errors: u32,
    #[serde(default)]
    pub flags_used: BTreeSet<String>,
    #[serde(default)]
    pub last_used: Option<String>,
    #[serde(default)]
    pub hints_used: u32,
    #[serde(default)]
    pub exercises_passed: u32,
    #[serde(default)]
    pub challenges_passed: u32,
}

impl CommandStats {
    pub fn tier(&self) -> MasteryTier {
        if self.successes >= 15 && self.flags_used.len() >= 2 {
            MasteryTier::Mastered
        } else if self.successes >= 6 {
            MasteryTier::Proficient
        } else if self.executions >= 2 {
            MasteryTier::Practicing
        } else {
            MasteryTier::Novice
        }
    }

    pub fn accuracy_pct(&self) -> u32 {
        if self.executions == 0 {
            0
        } else {
            ((self.successes as u64 * 100) / self.executions as u64) as u32
        }
    }

    /// Evaluates practical skill mastery: repeating a command alone never reaches Advanced or Mastered.
    pub fn skill_level(&self) -> SkillLevel {
        let acc = self.accuracy_pct();
        if self.challenges_passed >= 1
            && self.exercises_passed >= 1
            && self.successes >= 5
            && acc >= 75
            && self.hints_used <= self.exercises_passed + self.challenges_passed
        {
            SkillLevel::Mastered
        } else if (self.challenges_passed >= 1 || self.exercises_passed >= 2)
            && self.successes >= 3
            && acc >= 65
        {
            SkillLevel::Advanced
        } else if (self.exercises_passed >= 1
            || (self.successes >= 3 && !self.flags_used.is_empty()))
            && acc >= 50
        {
            SkillLevel::Intermediate
        } else {
            SkillLevel::Beginner
        }
    }

    pub fn needs_practice(&self) -> bool {
        (self.executions >= 2 && self.errors * 2 >= self.executions)
            || (self.hints_used >= 3 && self.challenges_passed == 0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChallengeAttempt {
    pub id: String,
    pub title: String,
    pub difficulty: String,
    pub completed_at: String,
    pub duration_secs: u64,
    pub hints_used: u32,
    pub xp_earned: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningRecommendation {
    /// "command" | "lesson" | "challenge" | "playground"
    pub kind: String,
    pub title: String,
    pub reason: String,
    pub action_label: String,
    pub target_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementDef {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub xp_bonus: u32,
    pub icon: &'static str,
    pub category: &'static str,
    pub condition: &'static str,
    pub unlocks_title: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserTitleInfo {
    pub title: String,
    pub source_achievement_id: String,
    pub source_achievement_title: String,
    pub condition: String,
    pub unlocked: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockedAchievement {
    pub id: String,
    pub title: String,
    pub description: String,
    pub icon: String,
    pub unlocked_at: String,
}

pub fn achievement_catalog() -> &'static [AchievementDef] {
    &[
        AchievementDef {
            id: "first_cmd",
            title: "First Prompt",
            description: "Execute your very first simulated Linux command.",
            xp_bonus: 25,
            icon: "terminal",
            category: "terminal",
            condition: "Run 1 command in the terminal",
            unlocks_title: Some("Shell Initiate"),
        },
        AchievementDef {
            id: "ten_cmds",
            title: "Warming Up",
            description: "Run 10 successful commands.",
            xp_bonus: 40,
            icon: "zap",
            category: "terminal",
            condition: "Succeed at 10 commands",
            unlocks_title: None,
        },
        AchievementDef {
            id: "fifty_cmds",
            title: "Shell Regular",
            description: "Run 50 successful commands.",
            xp_bonus: 80,
            icon: "flame",
            category: "terminal",
            condition: "Succeed at 50 commands",
            unlocks_title: None,
        },
        AchievementDef {
            id: "hundred_cmds",
            title: "Keyboard Warrior",
            description: "Run 100 successful commands.",
            xp_bonus: 150,
            icon: "award",
            category: "terminal",
            condition: "Succeed at 100 commands",
            unlocks_title: None,
        },
        AchievementDef {
            id: "pipeline_builder",
            title: "Pipe Dream",
            description: "Chain commands with a pipe `|`.",
            xp_bonus: 50,
            icon: "git-merge",
            category: "terminal",
            condition: "Execute a command containing a pipe (`|`)",
            unlocks_title: None,
        },
        AchievementDef {
            id: "first_sudo",
            title: "With Great Power",
            description: "Execute an administrative command with `sudo`.",
            xp_bonus: 40,
            icon: "shield",
            category: "system",
            condition: "Run 1 command with `sudo`",
            unlocks_title: None,
        },
        AchievementDef {
            id: "permission_pro",
            title: "Mode Master",
            description: "Use `chmod` successfully 3 times.",
            xp_bonus: 60,
            icon: "lock",
            category: "filesystem",
            condition: "Succeed with `chmod` 3 times",
            unlocks_title: Some("Permission Expert"),
        },
        AchievementDef {
            id: "archivist",
            title: "Backup Engineer",
            description: "Create or extract a real `.tar.gz` archive with `tar`.",
            xp_bonus: 60,
            icon: "archive",
            category: "filesystem",
            condition: "Succeed with `tar` once",
            unlocks_title: Some("Backup Engineer"),
        },
        AchievementDef {
            id: "service_ops",
            title: "Daemon Tamer",
            description: "Manage a simulated service with `systemctl`.",
            xp_bonus: 50,
            icon: "server",
            category: "system",
            condition: "Run `systemctl` once",
            unlocks_title: Some("Daemon Tamer"),
        },
        AchievementDef {
            id: "distro_hopper",
            title: "Distro Hopper",
            description: "Explore at least 3 different Linux distribution profiles.",
            xp_bonus: 80,
            icon: "layers",
            category: "system",
            condition: "Visit 3 distro profiles",
            unlocks_title: Some("Distro Hopper"),
        },
        AchievementDef {
            id: "first_exercise",
            title: "Hands On",
            description: "Complete your first interactive Academy exercise.",
            xp_bonus: 50,
            icon: "check-circle",
            category: "academy",
            condition: "Pass 1 Academy exercise",
            unlocks_title: None,
        },
        AchievementDef {
            id: "first_lesson",
            title: "Scholar",
            description: "Complete all requirements for your first full lesson.",
            xp_bonus: 100,
            icon: "book-open",
            category: "academy",
            condition: "Complete 1 Academy lesson",
            unlocks_title: None,
        },
        AchievementDef {
            id: "first_challenge",
            title: "Lab Breaker",
            description: "Solve an unguided practical challenge.",
            xp_bonus: 120,
            icon: "trophy",
            category: "academy",
            condition: "Complete 1 challenge or scenario",
            unlocks_title: None,
        },
        AchievementDef {
            id: "five_lessons",
            title: "Rising Sysadmin",
            description: "Complete 5 Academy lessons.",
            xp_bonus: 180,
            icon: "compass",
            category: "academy",
            condition: "Complete 5 Academy lessons",
            unlocks_title: None,
        },
        AchievementDef {
            id: "streak_3",
            title: "Consistent",
            description: "Maintain a 3-day learning streak.",
            xp_bonus: 100,
            icon: "calendar",
            category: "academy",
            condition: "Reach a 3-day learning streak",
            unlocks_title: None,
        },
        AchievementDef {
            id: "daily_goal",
            title: "Goal Crusher",
            description: "Hit your daily XP learning goal.",
            xp_bonus: 60,
            icon: "target",
            category: "academy",
            condition: "Reach daily XP goal once",
            unlocks_title: None,
        },
        AchievementDef {
            id: "script_writer",
            title: "Script Author",
            description: "Execute a Bash script in the Bash Scripting Playground.",
            xp_bonus: 60,
            icon: "file-code",
            category: "terminal",
            condition: "Run 1 script in the Bash Playground",
            unlocks_title: Some("Shell Scripter"),
        },
        AchievementDef {
            id: "incident_responder",
            title: "Incident Responder",
            description: "Complete 3 realistic Linux challenge scenarios.",
            xp_bonus: 150,
            icon: "shield-check",
            category: "mastery",
            condition: "Complete 3 realistic `ch-*` scenarios",
            unlocks_title: Some("Incident Responder"),
        },
        AchievementDef {
            id: "no_hint_hero",
            title: "No Hints Needed",
            description: "Solve a realistic challenge scenario without revealing any hints.",
            xp_bonus: 100,
            icon: "sparkles",
            category: "mastery",
            condition: "Solve a `ch-*` scenario with 0 hints",
            unlocks_title: None,
        },
        AchievementDef {
            id: "first_dir",
            title: "First Directory",
            description: "Create your first directory using `mkdir`.",
            xp_bonus: 30,
            icon: "folder-plus",
            category: "filesystem",
            condition: "Succeed with `mkdir` once",
            unlocks_title: None,
        },
        AchievementDef {
            id: "terminal_master",
            title: "Terminal Master",
            description: "Complete 15 Academy lessons or reach Level 10.",
            xp_bonus: 250,
            icon: "crown",
            category: "mastery",
            condition: "Complete 15 lessons or reach Level 10",
            unlocks_title: Some("Terminal Master"),
        },
        // --- Phase 11 Achievements v2 ---
        AchievementDef {
            id: "fs_explorer",
            title: "Filesystem Explorer",
            description: "Navigate and manipulate the virtual filesystem using 4 distinct file commands.",
            xp_bonus: 60,
            icon: "folder-tree",
            category: "filesystem",
            condition: "Succeed with 4 distinct file tools (`ls`, `cd`, `find`, `cp`, `mv`, `mkdir`, `rm`, `ln`, `stat`, `tree`)",
            unlocks_title: Some("Filesystem Explorer"),
        },
        AchievementDef {
            id: "process_manager",
            title: "Process Manager",
            description: "Inspect and control simulated processes with at least 2 distinct process tools.",
            xp_bonus: 70,
            icon: "cpu",
            category: "system",
            condition: "Succeed with 2 distinct process tools (`ps`, `top`, `kill`, `pkill`, `nice`, `renice`, `jobs`, `bg`, `fg`)",
            unlocks_title: Some("Process Manager"),
        },
        AchievementDef {
            id: "network_investigator",
            title: "Network Investigator",
            description: "Diagnose connectivity and services using 3 distinct networking commands.",
            xp_bonus: 80,
            icon: "network",
            category: "system",
            condition: "Succeed with 3 distinct network tools (`ping`, `dig`, `nslookup`, `ip`, `ss`, `netstat`, `curl`, `wget`, `nmap`, `ssh`, `ifconfig`)",
            unlocks_title: Some("Network Investigator"),
        },
        AchievementDef {
            id: "linux_troubleshooter",
            title: "Linux Troubleshooter",
            description: "Diagnose and repair 3 broken simulated systems in Fix This System.",
            xp_bonus: 150,
            icon: "wrench",
            category: "mastery",
            condition: "Solve 3 Fix This System scenarios",
            unlocks_title: Some("Linux Troubleshooter"),
        },
        AchievementDef {
            id: "sys_administrator",
            title: "System Administrator",
            description: "Combine privileges, services, permissions, and package management on your workstation.",
            xp_bonus: 200,
            icon: "shield-alert",
            category: "mastery",
            condition: "Use `sudo`, `systemctl`, `chmod`, and manage at least 1 package",
            unlocks_title: Some("System Administrator"),
        },
        AchievementDef {
            id: "daily_mission_3",
            title: "Daily Operator",
            description: "Complete 3 Daily Linux Missions.",
            xp_bonus: 120,
            icon: "calendar-check",
            category: "academy",
            condition: "Complete 3 Daily Linux Missions",
            unlocks_title: Some("Daily Operator"),
        },
        AchievementDef {
            id: "package_curator",
            title: "Package Curator",
            description: "Install or upgrade 3 packages using the Software Center or terminal package manager.",
            xp_bonus: 60,
            icon: "package",
            category: "system",
            condition: "Complete 3 package install/upgrade actions",
            unlocks_title: Some("Package Curator"),
        },
    ]
}

fn default_schema_version() -> u32 {
    2
}

fn default_daily_xp_goal() -> u32 {
    150
}

fn default_distros_visited() -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    s.insert("ubuntu".into());
    s
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProgress {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub xp: u32,
    #[serde(default = "default_daily_xp_goal")]
    pub daily_xp_goal: u32,
    #[serde(default)]
    pub daily_log: BTreeMap<String, u32>,
    #[serde(default)]
    pub current_streak: u32,
    #[serde(default)]
    pub longest_streak: u32,
    #[serde(default)]
    pub last_active_date: Option<String>,
    #[serde(default)]
    pub total_commands: u32,
    #[serde(default)]
    pub total_successes: u32,
    #[serde(default = "default_distros_visited")]
    pub distros_visited: BTreeSet<String>,
    #[serde(default)]
    pub completed_exercises: BTreeSet<String>,
    #[serde(default)]
    pub completed_challenges: BTreeSet<String>,
    #[serde(default)]
    pub completed_troubleshooting: BTreeSet<String>,
    #[serde(default)]
    pub passed_assessments: BTreeSet<String>,
    #[serde(default)]
    pub completed_lessons: BTreeSet<String>,
    #[serde(default)]
    pub command_mastery: BTreeMap<String, CommandStats>,
    #[serde(default)]
    pub achievements: Vec<UnlockedAchievement>,
    #[serde(default)]
    pub challenge_history: Vec<ChallengeAttempt>,
    #[serde(default)]
    pub total_hints_used: u32,
    #[serde(default)]
    pub scripts_executed: u32,
    #[serde(
        default,
        deserialize_with = "crate::retention::deserialize_retention_graceful"
    )]
    pub retention: crate::retention::RetentionState,
    #[serde(default)]
    pub mistake_counts: BTreeMap<String, u32>,
    #[serde(default)]
    pub recent_mistakes: Vec<crate::adaptive::MistakeRecord>,
    #[serde(default)]
    pub learning_seconds: u64,
    #[serde(default = "default_adaptive_score")]
    pub adaptive_difficulty_score: f32,
    #[serde(default)]
    pub daily_missions: crate::missions::DailyMissionState,
    #[serde(default)]
    pub selected_title: Option<String>,
    #[serde(default)]
    pub packages_managed: u32,
    #[serde(default)]
    pub completed_script_exercises: BTreeSet<String>,
    #[serde(default)]
    pub completed_incidents: BTreeSet<String>,
}

fn default_adaptive_score() -> f32 {
    0.5
}

impl Default for UserProgress {
    fn default() -> Self {
        Self {
            schema_version: default_schema_version(),
            xp: 0,
            daily_xp_goal: default_daily_xp_goal(),
            daily_log: BTreeMap::new(),
            current_streak: 0,
            longest_streak: 0,
            last_active_date: None,
            total_commands: 0,
            total_successes: 0,
            distros_visited: default_distros_visited(),
            completed_exercises: BTreeSet::new(),
            completed_challenges: BTreeSet::new(),
            completed_troubleshooting: BTreeSet::new(),
            passed_assessments: BTreeSet::new(),
            completed_lessons: BTreeSet::new(),
            command_mastery: BTreeMap::new(),
            achievements: Vec::new(),
            challenge_history: Vec::new(),
            total_hints_used: 0,
            scripts_executed: 0,
            retention: crate::retention::RetentionState::default(),
            mistake_counts: BTreeMap::new(),
            recent_mistakes: Vec::new(),
            learning_seconds: 0,
            adaptive_difficulty_score: default_adaptive_score(),
            daily_missions: crate::missions::DailyMissionState::default(),
            selected_title: None,
            packages_managed: 0,
            completed_script_exercises: BTreeSet::new(),
            completed_incidents: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressSummary {
    pub xp: u32,
    pub level: u32,
    pub level_title: String,
    #[serde(default)]
    pub active_title: String,
    pub xp_in_level: u32,
    pub xp_for_next_level: u32,
    pub today_xp: u32,
    pub daily_xp_goal: u32,
    pub current_streak: u32,
    pub longest_streak: u32,
    pub completed_lessons_count: usize,
    pub completed_exercises_count: usize,
    pub completed_challenges_count: usize,
    #[serde(default)]
    pub troubleshooting_completed: usize,
    pub achievements_count: usize,
    pub total_achievements: usize,
    #[serde(default)]
    pub retention_due_count: usize,
}

impl UserProgress {
    pub fn level(&self) -> u32 {
        (self.xp / 250) + 1
    }

    pub fn level_title(&self) -> &'static str {
        match self.level() {
            1..=2 => "Terminal Novice",
            3..=4 => "Shell Apprentice",
            5..=6 => "Filesystem Explorer",
            7..=9 => "System Operator",
            10..=14 => "Linux Power User",
            _ => "Principal Sysadmin",
        }
    }

    pub fn today_xp(&self) -> u32 {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        self.daily_log.get(&today).copied().unwrap_or(0)
    }

    pub fn avg_challenge_duration_secs(&self) -> Option<u64> {
        if self.challenge_history.is_empty() {
            return None;
        }
        let total: u64 = self.challenge_history.iter().map(|c| c.duration_secs).sum();
        Some(total / self.challenge_history.len() as u64)
    }

    pub fn overall_proficiency_pct(&self, total_lessons: usize, total_challenges: usize) -> u32 {
        let lesson_ratio = if total_lessons == 0 {
            0.0
        } else {
            (self.completed_lessons.len() as f64 / total_lessons as f64).min(1.0)
        };
        let chal_ratio = if total_challenges == 0 {
            0.0
        } else {
            (self.completed_challenges.len() as f64 / total_challenges as f64).min(1.0)
        };
        let practical_cmds = self
            .command_mastery
            .values()
            .filter(|s| {
                matches!(
                    s.skill_level(),
                    SkillLevel::Intermediate | SkillLevel::Advanced | SkillLevel::Mastered
                )
            })
            .count();
        let mastery_ratio = (practical_cmds as f64 / 20.0).min(1.0);
        let accuracy_ratio = if self.total_commands == 0 {
            0.0
        } else {
            (self.total_successes as f64 / self.total_commands as f64).min(1.0)
        };
        let weighted =
            lesson_ratio * 40.0 + chal_ratio * 30.0 + mastery_ratio * 20.0 + accuracy_ratio * 10.0;
        weighted.round().clamp(0.0, 100.0) as u32
    }

    pub fn generate_recommendations(
        &self,
        tracks: &[LearningTrackIndex],
        scenarios: &[ChallengeScenario],
    ) -> Vec<LearningRecommendation> {
        let mut recs = Vec::new();

        // 1. Weak command practice
        if let Some((cmd, stats)) = self
            .command_mastery
            .iter()
            .filter(|(_, s)| s.needs_practice())
            .max_by_key(|(_, s)| s.errors + s.hints_used)
        {
            recs.push(LearningRecommendation {
                kind: "command".into(),
                title: format!("Practice `{}`", cmd),
                reason: format!(
                    "{} error(s) across {} run(s) ({}% accuracy). Review syntax and try a guided hint.",
                    stats.errors,
                    stats.executions,
                    stats.accuracy_pct()
                ),
                action_label: format!("Try `{}`", cmd),
                target_id: format!("{} ", cmd),
            });
        }

        // 2. Next uncompleted lesson in earliest unfinished track
        for track in tracks {
            if let Some(next_lesson) = track
                .lesson_summaries
                .iter()
                .find(|l| !self.completed_lessons.contains(&l.id))
            {
                recs.push(LearningRecommendation {
                    kind: "lesson".into(),
                    title: format!("Continue: {}", next_lesson.title),
                    reason: format!("Next step in Track {} ({}).", track.order, track.title),
                    action_label: "Open Lesson".into(),
                    target_id: next_lesson.id.clone(),
                });
                break;
            }
        }

        // 3. Unsolved realistic challenge
        if let Some(sc) = scenarios
            .iter()
            .find(|s| !self.completed_challenges.contains(&s.id))
        {
            recs.push(LearningRecommendation {
                kind: "challenge".into(),
                title: format!("Challenge #{}: {}", sc.number, sc.title),
                reason: format!(
                    "{} real-world lab (~{}m · +{} XP) covering {}.",
                    sc.difficulty,
                    sc.estimated_min,
                    sc.xp,
                    sc.commands_covered.join(", ")
                ),
                action_label: "Launch Challenge".into(),
                target_id: sc.id.clone(),
            });
        }

        // 4. Bash Playground nudge if unused
        if self.scripts_executed == 0 {
            recs.push(LearningRecommendation {
                kind: "playground".into(),
                title: "Try the Bash Scripting Playground".into(),
                reason: "Write, run, and step-debug scripts with variables, loops, functions, and live variable inspection.".into(),
                action_label: "Open Scripts".into(),
                target_id: "playground".into(),
            });
        }

        recs
    }

    pub fn all_titles(&self) -> Vec<UserTitleInfo> {
        let active = self.active_title();
        achievement_catalog()
            .iter()
            .filter_map(|def| {
                let title = def.unlocks_title?;
                let unlocked = self.achievements.iter().any(|a| a.id == def.id);
                let selected =
                    unlocked && self.selected_title.as_deref() == Some(title) && active == title;
                Some(UserTitleInfo {
                    title: title.to_string(),
                    source_achievement_id: def.id.to_string(),
                    source_achievement_title: def.title.to_string(),
                    condition: def.condition.to_string(),
                    unlocked,
                    selected,
                })
            })
            .collect()
    }

    pub fn active_title(&self) -> String {
        if let Some(sel) = &self.selected_title {
            let valid = achievement_catalog().iter().any(|def| {
                def.unlocks_title == Some(sel.as_str())
                    && self.achievements.iter().any(|a| a.id == def.id)
            });
            if valid {
                return sel.clone();
            }
        }
        self.level_title().into()
    }

    pub fn select_title(&mut self, title: Option<&str>) -> Result<String, String> {
        match title.map(str::trim).filter(|s| !s.is_empty()) {
            None => {
                self.selected_title = None;
                Ok(self.active_title())
            }
            Some(requested) => {
                let def = achievement_catalog()
                    .iter()
                    .find(|d| d.unlocks_title == Some(requested))
                    .ok_or_else(|| format!("Unknown title '{}'", requested))?;
                let unlocked = self.achievements.iter().any(|a| a.id == def.id);
                if !unlocked {
                    return Err(format!(
                        "Title '{}' is locked. Unlock achievement '{}' first.",
                        requested, def.title
                    ));
                }
                self.selected_title = Some(requested.to_string());
                Ok(requested.to_string())
            }
        }
    }

    pub fn record_package_operation(&mut self) -> Vec<UnlockedAchievement> {
        self.packages_managed = self.packages_managed.saturating_add(1);
        self.evaluate_achievements(false)
    }

    pub fn summary(&self) -> ProgressSummary {
        let lvl = self.level();
        ProgressSummary {
            xp: self.xp,
            level: lvl,
            level_title: self.level_title().into(),
            active_title: self.active_title(),
            xp_in_level: self.xp % 250,
            xp_for_next_level: 250,
            today_xp: self.today_xp(),
            daily_xp_goal: self.daily_xp_goal,
            current_streak: self.current_streak,
            longest_streak: self.longest_streak,
            completed_lessons_count: self.completed_lessons.len(),
            completed_exercises_count: self.completed_exercises.len(),
            completed_challenges_count: self.completed_challenges.len(),
            troubleshooting_completed: self.completed_troubleshooting.len(),
            achievements_count: self.achievements.len(),
            total_achievements: achievement_catalog().len(),
            retention_due_count: self.retention.due_count(Utc::now(), None),
        }
    }

    pub fn award_xp(
        &mut self,
        amount: u32,
        date_override: Option<NaiveDate>,
    ) -> Vec<UnlockedAchievement> {
        let today = date_override.unwrap_or_else(|| Utc::now().date_naive());
        let date_key = today.format("%Y-%m-%d").to_string();
        self.xp += amount;
        *self.daily_log.entry(date_key.clone()).or_insert(0) += amount;

        if let Some(prev_str) = &self.last_active_date {
            if let Ok(prev) = NaiveDate::parse_from_str(prev_str, "%Y-%m-%d") {
                let diff = (today - prev).num_days();
                if diff == 1 {
                    self.current_streak += 1;
                } else if diff > 1 {
                    self.current_streak = 1;
                }
            }
        } else {
            self.current_streak = 1;
        }
        if self.current_streak > self.longest_streak {
            self.longest_streak = self.current_streak;
        }
        self.last_active_date = Some(date_key);

        self.evaluate_achievements(false)
    }

    pub fn record_command(
        &mut self,
        raw_input: &str,
        parsed_cmds: &[String],
        exit_code: i32,
    ) -> Vec<UnlockedAchievement> {
        self.total_commands += 1;
        if exit_code == 0 {
            self.total_successes += 1;
        }
        let now_str = Utc::now().to_rfc3339();
        let flags: Vec<String> = raw_input
            .split_whitespace()
            .filter(|t| t.starts_with('-') && t.len() > 1)
            .map(String::from)
            .collect();

        for cmd in parsed_cmds {
            let entry = self.command_mastery.entry(cmd.clone()).or_default();
            entry.executions += 1;
            if exit_code == 0 {
                entry.successes += 1;
            } else {
                entry.errors += 1;
            }
            for f in &flags {
                entry.flags_used.insert(f.clone());
            }
            entry.last_used = Some(now_str.clone());
        }

        let used_pipe = raw_input.contains('|');
        let mut unlocked = if exit_code == 0 {
            self.award_xp(5, None)
        } else {
            Vec::new()
        };
        unlocked.extend(self.evaluate_achievements(used_pipe));
        unlocked
    }

    fn nudge_adaptive_score(&mut self, delta: f32) {
        self.adaptive_difficulty_score = (self.adaptive_difficulty_score + delta).clamp(0.10, 0.95);
    }

    /// Records a categorized terminal mistake, gently softens adaptive difficulty (never removing XP),
    /// and closes the feedback loop by flagging learned `RetentionState` concepts for review on repeat errors.
    pub fn record_terminal_mistake(
        &mut self,
        command: &str,
        category: &str,
        headline: &str,
        lesson_id: Option<&str>,
    ) {
        let cmd = command.trim();
        *self.mistake_counts.entry(category.to_string()).or_insert(0) += 1;
        self.recent_mistakes.push(crate::adaptive::MistakeRecord {
            timestamp: Utc::now().to_rfc3339(),
            category: category.to_string(),
            command: cmd.to_string(),
            headline: headline.to_string(),
            lesson_id: lesson_id.map(str::to_string),
        });
        if self.recent_mistakes.len() > crate::adaptive::MAX_RECENT_MISTAKES {
            let drain = self.recent_mistakes.len() - crate::adaptive::MAX_RECENT_MISTAKES;
            self.recent_mistakes.drain(0..drain);
        }
        self.nudge_adaptive_score(-0.04);

        // Closed-loop feedback into spaced repetition when learner repeatedly struggles with a command
        let struggling = self
            .command_mastery
            .get(cmd)
            .is_some_and(|s| s.errors >= 2 || s.needs_practice());
        if struggling {
            if let Some(cdef) = crate::retention::find_concept_by_command(cmd) {
                if let Some(cp) = self.retention.concepts.get_mut(cdef.concept_id) {
                    cp.needs_practice = true;
                    cp.due_on_next_lesson = true;
                }
            }
        }
    }

    /// Adds active learning time in seconds (clamped to <= 3600 per event).
    pub fn record_learning_time(&mut self, secs: u64) {
        self.learning_seconds = self.learning_seconds.saturating_add(secs.min(3600));
    }

    pub fn record_hint_used(&mut self, commands: &[String]) {
        self.total_hints_used += 1;
        self.nudge_adaptive_score(-0.02);
        for cmd in commands {
            let entry = self.command_mastery.entry(cmd.clone()).or_default();
            entry.hints_used += 1;
        }
    }

    pub fn record_script_run(&mut self) -> Vec<UnlockedAchievement> {
        self.scripts_executed += 1;
        self.nudge_adaptive_score(0.03);
        self.evaluate_achievements(false)
    }

    /// Records completion of a Bash Scripting Studio exercise idempotently.
    pub fn record_script_exercise_complete(
        &mut self,
        id: &str,
        xp: u32,
    ) -> (u32, Vec<UnlockedAchievement>) {
        self.scripts_executed += 1;
        if self.completed_script_exercises.insert(id.to_string()) {
            self.nudge_adaptive_score(0.05);
            let unlocked = self.award_xp(xp, None);
            (xp, unlocked)
        } else {
            (0, self.evaluate_achievements(false))
        }
    }

    pub fn record_distro_visit(&mut self, distro_id: &str) -> Vec<UnlockedAchievement> {
        self.distros_visited.insert(distro_id.to_string());
        self.evaluate_achievements(false)
    }

    pub fn mark_exercise_done(&mut self, id: &str, xp: u32) -> (bool, Vec<UnlockedAchievement>) {
        if self.completed_exercises.insert(id.to_string()) {
            (true, self.award_xp(xp, None))
        } else {
            (false, Vec::new())
        }
    }

    pub fn record_exercise_completion(
        &mut self,
        id: &str,
        xp: u32,
        commands_covered: &[String],
    ) -> (bool, Vec<UnlockedAchievement>) {
        let (is_new, ach) = self.mark_exercise_done(id, xp);
        if is_new {
            self.nudge_adaptive_score(0.04);
            for cmd in commands_covered {
                let entry = self.command_mastery.entry(cmd.clone()).or_default();
                entry.exercises_passed += 1;
            }
        }
        (is_new, ach)
    }

    pub fn mark_challenge_done(&mut self, id: &str, xp: u32) -> (bool, Vec<UnlockedAchievement>) {
        if self.completed_challenges.insert(id.to_string()) {
            (true, self.award_xp(xp, None))
        } else {
            (false, Vec::new())
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_challenge_attempt(
        &mut self,
        id: &str,
        title: &str,
        difficulty: &str,
        duration_secs: u64,
        hints_used: u32,
        xp: u32,
        commands_covered: &[String],
    ) -> (bool, Vec<UnlockedAchievement>) {
        let (is_new, mut ach) = self.mark_challenge_done(id, xp);
        if is_new {
            self.nudge_adaptive_score(if hints_used == 0 { 0.07 } else { 0.04 });
            for cmd in commands_covered {
                let entry = self.command_mastery.entry(cmd.clone()).or_default();
                entry.challenges_passed += 1;
            }
            self.challenge_history.push(ChallengeAttempt {
                id: id.to_string(),
                title: title.to_string(),
                difficulty: difficulty.to_string(),
                completed_at: Utc::now().to_rfc3339(),
                duration_secs,
                hints_used,
                xp_earned: xp,
            });
            ach.extend(self.evaluate_achievements(false));
        }
        (is_new, ach)
    }

    /// Records completion of a troubleshooting scenario with difficulty-scaled XP and zero-hint bonus.
    /// Returns `(is_first_completion, total_xp_awarded, newly_unlocked_achievements)`.
    #[allow(clippy::too_many_arguments)]
    pub fn record_troubleshooting_complete(
        &mut self,
        id: &str,
        title: &str,
        difficulty: &str,
        duration_secs: u64,
        hints_used: u32,
        base_xp: u32,
        commands_covered: &[String],
    ) -> (bool, u32, Vec<UnlockedAchievement>) {
        if !self.completed_troubleshooting.insert(id.to_string()) {
            return (false, 0, Vec::new());
        }
        let no_hint_bonus = if hints_used == 0 { 25 } else { 0 };
        let total_xp = base_xp.saturating_add(no_hint_bonus);
        self.completed_challenges.insert(id.to_string());
        self.nudge_adaptive_score(if hints_used == 0 { 0.07 } else { 0.04 });
        for cmd in commands_covered {
            let entry = self.command_mastery.entry(cmd.clone()).or_default();
            entry.challenges_passed += 1;
        }
        self.challenge_history.push(ChallengeAttempt {
            id: id.to_string(),
            title: title.to_string(),
            difficulty: difficulty.to_string(),
            completed_at: Utc::now().to_rfc3339(),
            duration_secs,
            hints_used,
            xp_earned: total_xp,
        });
        let mut ach = self.award_xp(total_xp, None);
        ach.extend(self.evaluate_achievements(false));
        (true, total_xp, ach)
    }

    /// Records completion of a production incident scenario idempotently.
    pub fn record_incident_complete(
        &mut self,
        id: &str,
        xp: u32,
    ) -> (u32, Vec<UnlockedAchievement>) {
        if !self.completed_incidents.insert(id.to_string()) {
            return (0, Vec::new());
        }
        self.completed_challenges.insert(id.to_string());
        self.nudge_adaptive_score(0.06);
        let mut ach = self.award_xp(xp, None);
        ach.extend(self.evaluate_achievements(false));
        (xp, ach)
    }

    /// Records completion of a Daily Linux Mission on `date_str` (YYYY-MM-DD).
    /// Returns `(is_first_today, xp_earned, beat_speed_target, unlocked_achievements)`.
    pub fn record_daily_mission_complete(
        &mut self,
        date_str: &str,
        mission: &crate::missions::DailyMissionDef,
        duration_secs: u64,
    ) -> (bool, u32, bool, Vec<UnlockedAchievement>) {
        let already_today = self
            .daily_missions
            .completions_by_date
            .get(date_str)
            .is_some_and(|list| list.iter().any(|c| c.mission_id == mission.id));
        if already_today {
            return (false, 0, false, Vec::new());
        }

        let beat_speed_target = duration_secs <= mission.target_secs;
        let bonus = if beat_speed_target {
            mission.bonus_xp
        } else {
            0
        };
        let total_xp = mission.xp.saturating_add(bonus);

        // Update mission streak on first mission completed on a given date
        let first_today_any = self.daily_missions.last_completed_date.as_deref() != Some(date_str);
        if first_today_any {
            let parsed_today = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").ok();
            let parsed_prev = self
                .daily_missions
                .last_completed_date
                .as_deref()
                .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
            if let (Some(t), Some(p)) = (parsed_today, parsed_prev) {
                if t.signed_duration_since(p).num_days() == 1 {
                    self.daily_missions.mission_streak += 1;
                } else if t > p {
                    self.daily_missions.mission_streak = 1;
                }
            } else {
                self.daily_missions.mission_streak = 1;
            }
            if self.daily_missions.mission_streak > self.daily_missions.longest_mission_streak {
                self.daily_missions.longest_mission_streak = self.daily_missions.mission_streak;
            }
            self.daily_missions.last_completed_date = Some(date_str.to_string());
        }

        self.daily_missions
            .completions_by_date
            .entry(date_str.to_string())
            .or_default()
            .push(crate::missions::DailyMissionCompletion {
                mission_id: mission.id.clone(),
                date: date_str.to_string(),
                duration_secs,
                beat_speed_target,
                xp_earned: total_xp,
            });
        self.daily_missions.total_completed += 1;

        self.nudge_adaptive_score(if beat_speed_target { 0.05 } else { 0.03 });
        for cmd in &mission.commands_covered {
            let entry = self.command_mastery.entry(cmd.clone()).or_default();
            entry.challenges_passed += 1;
        }
        let mut ach = self.award_xp(total_xp, None);
        ach.extend(self.evaluate_achievements(false));
        (true, total_xp, beat_speed_target, ach)
    }

    pub fn mark_assessment_passed(
        &mut self,
        lesson_id: &str,
        xp: u32,
    ) -> (bool, Vec<UnlockedAchievement>) {
        self.completed_lessons.insert(lesson_id.to_string());
        if self.passed_assessments.insert(lesson_id.to_string()) {
            self.nudge_adaptive_score(0.05);
            (true, self.award_xp(xp, None))
        } else {
            (false, Vec::new())
        }
    }

    /// Registers concepts learned in a lesson into the spaced-repetition engine.
    pub fn record_lesson_concepts(
        &mut self,
        lesson_id: &str,
        commands_covered: &[String],
    ) -> Vec<String> {
        self.retention
            .record_lesson_learned(lesson_id, commands_covered, Utc::now())
    }

    /// Records a retention review attempt, awards earned XP, and evaluates achievements.
    pub fn record_retention_review(
        &mut self,
        question: &crate::retention::RetentionQuestion,
        correct: bool,
        hesitant: bool,
    ) -> (crate::retention::ReviewOutcome, Vec<UnlockedAchievement>) {
        let outcome = self
            .retention
            .record_review(question, correct, hesitant, Utc::now());
        if correct && !hesitant {
            self.nudge_adaptive_score(0.04);
        } else if !correct {
            self.nudge_adaptive_score(-0.05);
        }
        let unlocked = if outcome.xp_earned > 0 {
            self.award_xp(outcome.xp_earned, None)
        } else {
            Vec::new()
        };
        (outcome, unlocked)
    }

    fn evaluate_achievements(&mut self, used_pipe: bool) -> Vec<UnlockedAchievement> {
        let mut newly = Vec::new();
        let now = Utc::now();
        let now_rfc = now.to_rfc3339();
        let today = now.format("%Y-%m-%d").to_string();

        let count_distinct_success = |cmds: &[&str]| -> usize {
            cmds.iter()
                .filter(|c| {
                    self.command_mastery
                        .get(**c)
                        .is_some_and(|s| s.successes >= 1)
                })
                .count()
        };

        for def in achievement_catalog() {
            if self.achievements.iter().any(|a| a.id == def.id) {
                continue;
            }
            let earned = match def.id {
                "first_cmd" => self.total_commands >= 1,
                "ten_cmds" => self.total_successes >= 10,
                "fifty_cmds" => self.total_successes >= 50,
                "hundred_cmds" => self.total_successes >= 100,
                "pipeline_builder" => used_pipe,
                "first_sudo" => self
                    .command_mastery
                    .get("sudo")
                    .is_some_and(|s| s.executions >= 1),
                "permission_pro" => self
                    .command_mastery
                    .get("chmod")
                    .is_some_and(|s| s.successes >= 3),
                "archivist" => self
                    .command_mastery
                    .get("tar")
                    .is_some_and(|s| s.successes >= 1),
                "service_ops" => self
                    .command_mastery
                    .get("systemctl")
                    .is_some_and(|s| s.executions >= 1),
                "distro_hopper" => self.distros_visited.len() >= 3,
                "first_exercise" => !self.completed_exercises.is_empty(),
                "first_lesson" => !self.completed_lessons.is_empty(),
                "first_challenge" => !self.completed_challenges.is_empty(),
                "five_lessons" => self.completed_lessons.len() >= 5,
                "streak_3" => self.current_streak >= 3,
                "daily_goal" => self.today_xp() >= self.daily_xp_goal,
                "script_writer" => self.scripts_executed >= 1,
                "incident_responder" => {
                    self.challenge_history
                        .iter()
                        .filter(|c| c.id.starts_with("ch-"))
                        .count()
                        + self.completed_incidents.len()
                        >= 3
                }
                "no_hint_hero" => self
                    .challenge_history
                    .iter()
                    .any(|c| c.id.starts_with("ch-") && c.hints_used == 0),
                "first_dir" => self
                    .command_mastery
                    .get("mkdir")
                    .is_some_and(|s| s.successes >= 1),
                "terminal_master" => self.completed_lessons.len() >= 15 || self.level() >= 10,
                "fs_explorer" => {
                    count_distinct_success(&[
                        "ls", "cd", "find", "cp", "mv", "mkdir", "rm", "ln", "stat", "tree",
                    ]) >= 4
                }
                "process_manager" => {
                    count_distinct_success(&[
                        "ps", "top", "kill", "pkill", "nice", "renice", "jobs", "bg", "fg",
                    ]) >= 2
                }
                "network_investigator" => {
                    count_distinct_success(&[
                        "ping", "dig", "nslookup", "ip", "ss", "netstat", "curl", "wget", "nmap",
                        "ssh", "ifconfig",
                    ]) >= 3
                }
                "linux_troubleshooter" => {
                    self.completed_troubleshooting.len() + self.completed_incidents.len() >= 3
                }
                "sys_administrator" => {
                    self.command_mastery
                        .get("sudo")
                        .is_some_and(|s| s.executions >= 1)
                        && self
                            .command_mastery
                            .get("systemctl")
                            .is_some_and(|s| s.executions >= 1)
                        && self
                            .command_mastery
                            .get("chmod")
                            .is_some_and(|s| s.executions >= 1)
                        && self.packages_managed >= 1
                }
                "daily_mission_3" => self.daily_missions.total_completed >= 3,
                "package_curator" => self.packages_managed >= 3,
                _ => false,
            };
            if earned {
                self.xp += def.xp_bonus;
                *self.daily_log.entry(today.clone()).or_insert(0) += def.xp_bonus;
                let u = UnlockedAchievement {
                    id: def.id.into(),
                    title: def.title.into(),
                    description: def.description.into(),
                    icon: def.icon.into(),
                    unlocked_at: now_rfc.clone(),
                };
                self.achievements.push(u.clone());
                newly.push(u);
            }
        }
        newly
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        let payload = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&tmp, payload).map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let raw = fs::read(path).map_err(|e| e.to_string())?;
        serde_json::from_slice(&raw).map_err(|e| e.to_string())
    }
}
