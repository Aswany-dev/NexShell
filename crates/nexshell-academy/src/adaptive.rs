use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::assistant::ErrorDiagnosis;
use crate::progress::UserProgress;
use crate::retention::{concept_catalog, find_concept_by_command};
use crate::schema::{ChallengeScenario, LearningTrackIndex, TroubleshootingScenario};

pub const MAX_RECENT_MISTAKES: usize = 40;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MistakeRecord {
    pub timestamp: String,
    pub category: String,
    pub command: String,
    pub headline: String,
    #[serde(default)]
    pub lesson_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AdaptiveTier {
    Supportive,
    Balanced,
    Stretch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StruggleSpot {
    #[serde(default)]
    pub concept_id: Option<String>,
    pub command: String,
    pub category: String,
    pub error_count: u32,
    pub accuracy_pct: u32,
    pub urgency_score: f32,
    pub plain_explanation: String,
    pub reinforcement_tip: String,
    #[serde(default)]
    pub lesson_id: Option<String>,
    pub practice_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdaptiveRecommendation {
    /// "review" | "command" | "lesson" | "challenge" | "troubleshoot" | "playground"
    pub kind: String,
    pub title: String,
    pub reason: String,
    pub action_label: String,
    pub target_id: String,
    pub priority_score: f32,
    pub difficulty: String,
    pub is_reinforcement: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdaptiveProfile {
    pub tier: AdaptiveTier,
    pub confidence_pct: u32,
    pub recommended_difficulty: String,
    pub scaffolding_level: String,
    pub learning_minutes: u64,
    #[serde(default)]
    pub top_mistake_category: Option<String>,
    #[serde(default)]
    pub mistake_breakdown: BTreeMap<String, u32>,
    #[serde(default)]
    pub struggle_spots: Vec<StruggleSpot>,
    #[serde(default)]
    pub recommendations: Vec<AdaptiveRecommendation>,
    pub coaching_banner: String,
}

/// Classifies a failed shell execution into a canonical mistake taxonomy category.
pub fn classify_mistake(stderr: &str, diagnosis: Option<&ErrorDiagnosis>) -> &'static str {
    let lower = stderr.to_ascii_lowercase();
    let headline_lower = diagnosis
        .map(|d| d.headline.to_ascii_lowercase())
        .unwrap_or_default();

    if lower.contains("permission denied") || lower.contains("operation not permitted") {
        "permission_denied"
    } else if lower.contains("command not found") || headline_lower.contains("did you mean") {
        "typo_or_unknown"
    } else if lower.contains("invalid option")
        || lower.contains("unrecognized option")
        || lower.contains("unknown flag")
        || lower.contains("unknown command verb")
        || lower.contains("illegal option")
    {
        "invalid_flag"
    } else if lower.contains("unterminated")
        || lower.contains("unexpected token")
        || lower.contains("syntax error")
        || lower.contains("missing quote")
        || lower.contains("expected `")
    {
        "syntax_or_quoting"
    } else if lower.contains("is a directory")
        || lower.contains("not a directory")
        || lower.contains("directory not empty")
    {
        "directory_mismatch"
    } else if lower.contains("no such file or directory") || lower.contains("could not be found") {
        if lower.contains("unit ") {
            "service_or_process"
        } else {
            "path_not_found"
        }
    } else if lower.contains("failed to start")
        || lower.contains("failed to stop")
        || lower.contains("no such process")
        || lower.contains("connection refused")
        || lower.contains("unit not found")
    {
        "service_or_process"
    } else {
        "other"
    }
}

fn category_explanation(category: &str) -> (&'static str, &'static str) {
    match category {
        "permission_denied" => (
            "You hit a Linux permission boundary (read, write, execute, or root ownership).",
            "Inspect `ls -la` first, then adjust mode bits with `chmod` or elevate safely with `sudo`.",
        ),
        "path_not_found" => (
            "A referenced file or directory path did not exist from your current working directory.",
            "Check `pwd` and `ls` before using relative paths, or pass an absolute path starting with `/`.",
        ),
        "invalid_flag" => (
            "One of the options or flags was not recognized by that command.",
            "Use `man <cmd>` or check the inline syntax hint to confirm supported short/long flags.",
        ),
        "typo_or_unknown" => (
            "The command name was misspelled or not installed in the active environment's `$PATH`.",
            "Use Tab completion and `which <cmd>` / `help` to verify exact command names.",
        ),
        "syntax_or_quoting" => (
            "Shell parsing stopped because quotes, pipes, or control-flow syntax were unbalanced.",
            "Close matching `'...'` / `\"...\"` quotes and check the Command Visualizer for pipe structure.",
        ),
        "directory_mismatch" => (
            "A directory was passed where a regular file was expected (or vice versa).",
            "Use `ls -F` or `stat` to verify file type, and add `-r` for recursive directory operations.",
        ),
        "service_or_process" => (
            "A service unit or process PID was missing, stopped, or refusing connections.",
            "Inspect live state with `systemctl status <unit>` and `ps aux` before restarting or signaling.",
        ),
        _ => (
            "A command exited with a non-zero status code during practice.",
            "Read the stderr message carefully — every error teaches something about how Linux validates input.",
        ),
    }
}

fn default_lesson_for_command(cmd: &str) -> Option<String> {
    find_concept_by_command(cmd)
        .map(|c| c.introduced_in_lesson.to_string())
        .or_else(|| {
            concept_catalog()
                .iter()
                .find(|c| c.command == cmd)
                .map(|c| c.introduced_in_lesson.to_string())
        })
}

fn difficulty_rank(diff: &str) -> u8 {
    match diff.to_ascii_lowercase().as_str() {
        "beginner" => 1,
        "intermediate" => 2,
        "advanced" | "professional" => 3,
        _ => 2,
    }
}

/// Computes a holistic, non-punitive adaptive learning profile from real progress history.
pub fn build_adaptive_profile(
    progress: &UserProgress,
    tracks: &[LearningTrackIndex],
    scenarios: &[ChallengeScenario],
    troubleshooting: &[TroubleshootingScenario],
    now: DateTime<Utc>,
) -> AdaptiveProfile {
    let cmd_acc = if progress.total_commands == 0 {
        0.5
    } else {
        (progress.total_successes as f32 / progress.total_commands as f32).clamp(0.0, 1.0)
    };
    let rev_acc = if progress.retention.total_reviews == 0 {
        cmd_acc
    } else {
        (progress.retention.total_correct as f32 / progress.retention.total_reviews as f32)
            .clamp(0.0, 1.0)
    };
    let solved_items = progress.completed_exercises.len()
        + progress.completed_challenges.len()
        + progress.completed_troubleshooting.len();
    let hint_ratio = if solved_items == 0 {
        0.0
    } else {
        (progress.total_hints_used as f32 / (solved_items as f32 + 1.0)).min(2.0)
    };
    let score = progress.adaptive_difficulty_score.clamp(0.10, 0.95);
    let confidence = ((cmd_acc * 35.0) + (rev_acc * 30.0) + (score * 35.0) - (hint_ratio * 8.0))
        .clamp(5.0, 100.0);
    let confidence_pct = confidence.round() as u32;

    let retention_needs_practice = progress
        .retention
        .concepts
        .values()
        .filter(|cp| cp.needs_practice)
        .count();
    let tier = if score < 0.38
        || (progress.recent_mistakes.len() >= 3 && progress.total_commands >= 4 && cmd_acc < 0.55)
        || retention_needs_practice >= 3
    {
        AdaptiveTier::Supportive
    } else if score >= 0.70 && confidence_pct >= 75 && progress.completed_lessons.len() >= 3 {
        AdaptiveTier::Stretch
    } else {
        AdaptiveTier::Balanced
    };

    let (recommended_difficulty, scaffolding_level, coaching_banner) = match tier {
        AdaptiveTier::Supportive => (
            "Beginner".to_string(),
            "high".to_string(),
            "Taking it step by step — mistakes are part of building real Linux intuition. Focus on the short reinforcement tips below before moving up.".to_string(),
        ),
        AdaptiveTier::Balanced => (
            "Intermediate".to_string(),
            "standard".to_string(),
            "Steady momentum! You are balancing exploration and accuracy well — try pairing a guided lesson with a hands-on lab.".to_string(),
        ),
        AdaptiveTier::Stretch => (
            "Advanced".to_string(),
            "minimal".to_string(),
            "Strong command confidence! You are ready for harder multi-fault troubleshooting labs and unguided scenarios.".to_string(),
        ),
    };

    let top_mistake_category = progress
        .mistake_counts
        .iter()
        .max_by_key(|(_, count)| *count)
        .map(|(cat, _)| cat.clone());

    // Build struggle spots ranked by urgency + error count
    let mut struggle_spots: Vec<StruggleSpot> = Vec::new();
    let mut seen_cmds = std::collections::BTreeSet::new();

    for cp in progress.retention.concepts.values() {
        let urgency = cp.forgetting_urgency(now);
        if cp.needs_practice || urgency >= 0.55 {
            let cmd_stats = progress.command_mastery.get(&cp.command);
            let errors = cmd_stats.map(|s| s.errors).unwrap_or(0) + cp.incorrect_reviews;
            let accuracy_pct = cmd_stats.map(|s| s.accuracy_pct()).unwrap_or(0);
            let recent_cat = progress
                .recent_mistakes
                .iter()
                .rev()
                .find(|m| m.command == cp.command)
                .map(|m| m.category.as_str())
                .unwrap_or("other");
            let (plain, tip) = if cp.needs_practice && errors == 0 {
                (
                    "This concept is ready for reinforcement before it fades from memory.",
                    "Run a quick Memory Check or practice its core flags in the terminal.",
                )
            } else {
                category_explanation(recent_cat)
            };
            seen_cmds.insert(cp.command.clone());
            struggle_spots.push(StruggleSpot {
                concept_id: Some(cp.concept_id.clone()),
                command: cp.command.clone(),
                category: recent_cat.to_string(),
                error_count: errors,
                accuracy_pct,
                urgency_score: urgency,
                plain_explanation: plain.to_string(),
                reinforcement_tip: tip.to_string(),
                lesson_id: Some(cp.introduced_in_lesson.clone()),
                practice_command: format!("man {}", cp.command),
            });
        }
    }

    for (cmd, stats) in &progress.command_mastery {
        if seen_cmds.contains(cmd) {
            continue;
        }
        if stats.needs_practice() || stats.errors >= 2 {
            let recent_cat = progress
                .recent_mistakes
                .iter()
                .rev()
                .find(|m| &m.command == cmd)
                .map(|m| m.category.as_str())
                .unwrap_or("other");
            let (plain, tip) = category_explanation(recent_cat);
            let urgency = ((stats.errors as f32 / stats.executions.max(1) as f32) * 0.8 + 0.2)
                .clamp(0.0, 1.0);
            struggle_spots.push(StruggleSpot {
                concept_id: find_concept_by_command(cmd).map(|c| c.concept_id.to_string()),
                command: cmd.clone(),
                category: recent_cat.to_string(),
                error_count: stats.errors,
                accuracy_pct: stats.accuracy_pct(),
                urgency_score: urgency,
                plain_explanation: plain.to_string(),
                reinforcement_tip: tip.to_string(),
                lesson_id: default_lesson_for_command(cmd),
                practice_command: format!("{} ", cmd),
            });
        }
    }

    struggle_spots.sort_by(|a, b| {
        b.urgency_score
            .partial_cmp(&a.urgency_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.error_count.cmp(&a.error_count))
    });
    struggle_spots.truncate(5);

    // Build adaptive, non-locking recommendations
    let mut recommendations: Vec<AdaptiveRecommendation> = Vec::new();
    let due_count = progress.retention.due_count(now, None);
    if due_count > 0 {
        recommendations.push(AdaptiveRecommendation {
            kind: "review".into(),
            title: format!("Quick Memory Check ({} due)", due_count),
            reason: "Spaced repetition keeps commands you learned earlier sharp with 60-second recall prompts.".into(),
            action_label: "Start Review".into(),
            target_id: "review".into(),
            priority_score: 0.95,
            difficulty: "Beginner".into(),
            is_reinforcement: true,
        });
    }

    if let Some(spot) = struggle_spots.first() {
        recommendations.push(AdaptiveRecommendation {
            kind: if spot.lesson_id.is_some() && tier == AdaptiveTier::Supportive {
                "lesson".into()
            } else {
                "command".into()
            },
            title: format!("Reinforce `{}`", spot.command),
            reason: format!(
                "{} error(s) ({}% accuracy). {}",
                spot.error_count, spot.accuracy_pct, spot.reinforcement_tip
            ),
            action_label: if spot.lesson_id.is_some() && tier == AdaptiveTier::Supportive {
                "Revisit Lesson".into()
            } else {
                format!("Practice `{}`", spot.command)
            },
            target_id: if spot.lesson_id.is_some() && tier == AdaptiveTier::Supportive {
                spot.lesson_id
                    .clone()
                    .unwrap_or_else(|| spot.command.clone())
            } else {
                spot.practice_command.clone()
            },
            priority_score: 0.90,
            difficulty: "Beginner".into(),
            is_reinforcement: true,
        });
    }

    let desired_rank = difficulty_rank(&recommended_difficulty);
    // Next uncompleted lesson matching desired difficulty first, otherwise earliest track
    let mut lesson_candidate = None;
    for track in tracks {
        let tr = difficulty_rank(&track.difficulty);
        if let Some(next_l) = track
            .lesson_summaries
            .iter()
            .find(|l| !progress.completed_lessons.contains(&l.id))
        {
            if lesson_candidate.is_none()
                || (tr == desired_rank && tier != AdaptiveTier::Supportive)
            {
                lesson_candidate = Some((track, next_l));
                if tr == desired_rank {
                    break;
                }
            }
        }
    }
    if let Some((track, lesson)) = lesson_candidate {
        recommendations.push(AdaptiveRecommendation {
            kind: "lesson".into(),
            title: format!("Continue: {}", lesson.title),
            reason: format!(
                "Matches your {} pace in Track {} ({}).",
                recommended_difficulty, track.order, track.title
            ),
            action_label: "Open Lesson".into(),
            target_id: lesson.id.clone(),
            priority_score: 0.80,
            difficulty: track.difficulty.clone(),
            is_reinforcement: false,
        });
    }

    // Difficulty-matched unsolved troubleshooting lab (for Balanced / Stretch) or challenge
    if tier == AdaptiveTier::Stretch {
        if let Some(ts) = troubleshooting
            .iter()
            .filter(|s| !progress.completed_troubleshooting.contains(&s.id))
            .max_by_key(|s| difficulty_rank(&s.difficulty))
        {
            recommendations.push(AdaptiveRecommendation {
                kind: "troubleshoot".into(),
                title: format!("Fix This System: {}", ts.title),
                reason: format!(
                    "{} unguided fault lab (+{} XP) tuned to your high confidence.",
                    ts.difficulty, ts.xp
                ),
                action_label: "Investigate".into(),
                target_id: ts.id.clone(),
                priority_score: 0.84,
                difficulty: ts.difficulty.clone(),
                is_reinforcement: false,
            });
        }
    } else if let Some(sc) = scenarios
        .iter()
        .filter(|s| !progress.completed_challenges.contains(&s.id))
        .min_by_key(|s| difficulty_rank(&s.difficulty).abs_diff(desired_rank))
    {
        recommendations.push(AdaptiveRecommendation {
            kind: "challenge".into(),
            title: format!("Challenge #{}: {}", sc.number, sc.title),
            reason: format!(
                "{} practical scenario (~{}m · +{} XP).",
                sc.difficulty, sc.estimated_min, sc.xp
            ),
            action_label: "Launch Challenge".into(),
            target_id: sc.id.clone(),
            priority_score: 0.72,
            difficulty: sc.difficulty.clone(),
            is_reinforcement: false,
        });
    }

    recommendations.sort_by(|a, b| {
        b.priority_score
            .partial_cmp(&a.priority_score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    recommendations.truncate(4);

    AdaptiveProfile {
        tier,
        confidence_pct,
        recommended_difficulty,
        scaffolding_level,
        learning_minutes: progress.learning_seconds / 60,
        top_mistake_category,
        mistake_breakdown: progress.mistake_counts.clone(),
        struggle_spots,
        recommendations,
        coaching_banner,
    }
}
