use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::schema::{
    ChallengeScenario, LearningTrackIndex, Lesson, LessonSummary, LevelIndex, LevelPack,
    TroubleshootingScenario,
};

const LEVEL_FILES: &[(u8, &str, &str)] = &[
    (
        1,
        "level1_foundations.json",
        include_str!("../../../content/lessons/level1_foundations.json"),
    ),
    (
        2,
        "level2_filesystem.json",
        include_str!("../../../content/lessons/level2_filesystem.json"),
    ),
    (
        3,
        "level3_sysadmin.json",
        include_str!("../../../content/lessons/level3_sysadmin.json"),
    ),
    (
        4,
        "level4_power_user.json",
        include_str!("../../../content/lessons/level4_power_user.json"),
    ),
    (
        5,
        "level5_advanced.json",
        include_str!("../../../content/lessons/level5_advanced.json"),
    ),
    (
        6,
        "level6_challenges.json",
        include_str!("../../../content/lessons/level6_challenges.json"),
    ),
];

const EXPANSION_FILE: (u8, &str, &str) = (
    7,
    "level7_tracks_expansion.json",
    include_str!("../../../content/lessons/level7_tracks_expansion.json"),
);

const SCENARIOS_FALLBACK: &str = include_str!("../../../content/challenges/scenarios.json");
const TROUBLESHOOTING_FALLBACK: &str =
    include_str!("../../../content/challenges/troubleshooting.json");

struct TrackSpec {
    id: &'static str,
    order: u8,
    title: &'static str,
    description: &'static str,
    difficulty: &'static str,
    lesson_ids: &'static [&'static str],
    challenge_ids: &'static [&'static str],
}

const TRACK_SPECS: &[TrackSpec] = &[
    TrackSpec {
        id: "fundamentals",
        order: 1,
        title: "Linux Fundamentals",
        description: "Core shell concepts, help pages, identity commands, and creating your first files.",
        difficulty: "Beginner",
        lesson_ids: &["l1-intro", "l1-reading", "l1-files"],
        challenge_ids: &[],
    },
    TrackSpec {
        id: "filesystem",
        order: 2,
        title: "Filesystem Mastery",
        description: "Linux FHS layout, file manipulation, hidden dotfiles, symlinks, and searching with find.",
        difficulty: "Beginner",
        lesson_ids: &["l1-files", "l2-manip", "l2-links", "l2-find-own"],
        challenge_ids: &["ch-disk-space"],
    },
    TrackSpec {
        id: "permissions",
        order: 3,
        title: "Permissions & Ownership",
        description: "Octal & symbolic chmod bits, umask, chown/chgrp, and least-privilege access.",
        difficulty: "Intermediate",
        lesson_ids: &["l2-perms", "l2-find-own", "l3-users"],
        challenge_ids: &["ch-fix-script-perms", "ch-user-permissions"],
    },
    TrackSpec {
        id: "navigation",
        order: 4,
        title: "Shell Navigation",
        description: "Rapid movement across directories, relative/absolute paths, wildcards, and shortcuts.",
        difficulty: "Beginner",
        lesson_ids: &["l1-nav", "t4-paths-globs"],
        challenge_ids: &[],
    },
    TrackSpec {
        id: "packages",
        order: 5,
        title: "Package Management",
        description: "Installing, querying, auditing, and removing software across apt, pacman, and dnf.",
        difficulty: "Intermediate",
        lesson_ids: &["l5-packages", "t5-pkg-audit"],
        challenge_ids: &[],
    },
    TrackSpec {
        id: "processes",
        order: 6,
        title: "Process Management",
        description: "Inspecting running processes, interpreting signals, and stopping runaway jobs safely.",
        difficulty: "Intermediate",
        lesson_ids: &["l3-proc", "t6-jobs-signals"],
        challenge_ids: &["ch-runaway-process"],
    },
    TrackSpec {
        id: "sysadmin",
        order: 7,
        title: "System Administration",
        description: "Managing users, sudo privileges, systemd units, journal logs, storage, and archives.",
        difficulty: "Intermediate",
        lesson_ids: &["l3-users", "l3-services", "l3-storage"],
        challenge_ids: &["ch-disk-space", "ch-service-troubleshoot"],
    },
    TrackSpec {
        id: "networking",
        order: 8,
        title: "Networking",
        description: "Diagnosing simulated interfaces, listening sockets, DNS resolution, HTTP probes, and SSH.",
        difficulty: "Intermediate",
        lesson_ids: &["l5-network", "t8-net-diag"],
        challenge_ids: &["ch-network-troubleshoot"],
    },
    TrackSpec {
        id: "scripting",
        order: 9,
        title: "Bash Scripting",
        description: "Variables, conditionals, loops, functions, local scope, arithmetic, and exit codes.",
        difficulty: "Advanced",
        lesson_ids: &["l5-scripting", "t9-bash-functions"],
        challenge_ids: &["ch-bash-log-rotator"],
    },
    TrackSpec {
        id: "cli-tools",
        order: 10,
        title: "Advanced Command-Line Tools",
        description: "I/O redirection, multi-stage pipelines, env vars, grep, cut, sort, sed, awk, and xargs.",
        difficulty: "Advanced",
        lesson_ids: &["l4-redir", "l4-pipes", "l4-env", "l4-text", "l5-streams"],
        challenge_ids: &["ch-log-investigation"],
    },
    TrackSpec {
        id: "troubleshooting",
        order: 11,
        title: "Linux Troubleshooting",
        description: "Real-world incident triage: downed services, auth forensics, disk exhaustion, and network checks.",
        difficulty: "Professional",
        lesson_ids: &["l6-nginx-triage", "l6-auth-forensics", "l6-disk-backup"],
        challenge_ids: &[
            "ch-service-troubleshoot",
            "ch-log-investigation",
            "ch-disk-space",
            "ch-network-troubleshoot",
        ],
    },
    TrackSpec {
        id: "workflows",
        order: 12,
        title: "Professional Linux Workflows",
        description: "Repeatable release pipelines, backup automation, verification scripts, and operational hygiene.",
        difficulty: "Professional",
        lesson_ids: &["l6-release-script", "t12-ops-workflow"],
        challenge_ids: &["ch-bash-log-rotator", "ch-fix-script-perms"],
    },
];

/// Lazy-loading curriculum catalog supporting 6 core levels, 12 tracks (30 lessons), and 8 realistic challenges.
pub struct LessonCatalog {
    resources_dir: Option<PathBuf>,
    cache: BTreeMap<u8, LevelPack>,
    scenarios_cache: Option<Vec<ChallengeScenario>>,
    troubleshooting_cache: Option<Vec<TroubleshootingScenario>>,
}

impl LessonCatalog {
    pub fn new(resources_dir: Option<PathBuf>) -> Self {
        Self {
            resources_dir,
            cache: BTreeMap::new(),
            scenarios_cache: None,
            troubleshooting_cache: None,
        }
    }

    pub fn from_disk_dir(dir: &Path) -> Self {
        Self::new(Some(dir.to_path_buf()))
    }

    fn read_json_asset(&self, rel_subdir: &str, filename: &str, fallback: &str) -> String {
        if let Some(dir) = &self.resources_dir {
            let candidates = [
                dir.join(rel_subdir).join(filename),
                dir.join("content").join(rel_subdir).join(filename),
                dir.join(filename),
            ];
            for path in candidates {
                if let Ok(text) = fs::read_to_string(&path) {
                    return text;
                }
            }
        }
        fallback.to_string()
    }

    /// Loads and caches a single level pack on demand (levels 1–6 core + 7 expansion).
    pub fn load_level(&mut self, level: u8) -> Result<&LevelPack, String> {
        if !self.cache.contains_key(&level) {
            let (_, filename, fallback) = if level == EXPANSION_FILE.0 {
                EXPANSION_FILE
            } else {
                *LEVEL_FILES
                    .iter()
                    .find(|(lvl, _, _)| *lvl == level)
                    .ok_or_else(|| format!("Unknown curriculum level: {}", level))?
            };
            let raw = self.read_json_asset("lessons", filename, fallback);
            let pack: LevelPack = serde_json::from_str(&raw)
                .map_err(|e| format!("Failed parsing {}: {}", filename, e))?;
            self.cache.insert(level, pack);
        }
        Ok(self.cache.get(&level).unwrap())
    }

    fn summarize(l: &Lesson) -> LessonSummary {
        LessonSummary {
            id: l.id.clone(),
            level: l.level,
            order: l.order,
            title: l.title.clone(),
            summary: l.summary.clone(),
            duration_min: l.duration_min,
            xp_reward: l.xp_reward,
            commands_covered: l.commands_covered.clone(),
            exercise_count: l.exercises.len(),
        }
    }

    /// Returns lightweight index metadata for the 6 core levels (24 lessons).
    pub fn index(&mut self) -> Result<Vec<LevelIndex>, String> {
        let mut out = Vec::new();
        for (lvl, _, _) in LEVEL_FILES {
            let pack = self.load_level(*lvl)?;
            out.push(LevelIndex {
                level: pack.level,
                title: pack.title.clone(),
                description: pack.description.clone(),
                lesson_count: pack.lessons.len(),
                lesson_summaries: pack.lessons.iter().map(Self::summarize).collect(),
            });
        }
        Ok(out)
    }

    /// Returns all 12 structured learning tracks covering all 30 lessons and linked challenge scenarios.
    pub fn tracks(&mut self) -> Result<Vec<LearningTrackIndex>, String> {
        let mut by_id: BTreeMap<String, LessonSummary> = BTreeMap::new();
        for (lvl, _, _) in LEVEL_FILES.iter().chain(std::iter::once(&EXPANSION_FILE)) {
            let pack = self.load_level(*lvl)?;
            for l in &pack.lessons {
                by_id.insert(l.id.clone(), Self::summarize(l));
            }
        }
        let mut out = Vec::with_capacity(TRACK_SPECS.len());
        for spec in TRACK_SPECS {
            let lesson_summaries = spec
                .lesson_ids
                .iter()
                .filter_map(|id| by_id.get(*id).cloned())
                .collect();
            out.push(LearningTrackIndex {
                id: spec.id.to_string(),
                order: spec.order,
                title: spec.title.to_string(),
                description: spec.description.to_string(),
                difficulty: spec.difficulty.to_string(),
                lesson_summaries,
                challenge_ids: spec
                    .challenge_ids
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect(),
            });
        }
        Ok(out)
    }

    /// Finds a full lesson definition by its unique ID across core and expansion packs.
    pub fn get_lesson(&mut self, lesson_id: &str) -> Result<Lesson, String> {
        for (lvl, _, _) in LEVEL_FILES.iter().chain(std::iter::once(&EXPANSION_FILE)) {
            let pack = self.load_level(*lvl)?;
            if let Some(lesson) = pack.lessons.iter().find(|l| l.id == lesson_id) {
                return Ok(lesson.clone());
            }
        }
        Err(format!("Lesson '{}' not found", lesson_id))
    }

    /// Returns all 30 lessons across levels 1–7.
    pub fn all_lessons(&mut self) -> Result<Vec<Lesson>, String> {
        let mut out = Vec::new();
        for (lvl, _, _) in LEVEL_FILES.iter().chain(std::iter::once(&EXPANSION_FILE)) {
            out.extend(self.load_level(*lvl)?.lessons.clone());
        }
        Ok(out)
    }

    /// Loads all 8 standalone realistic Linux challenge scenarios.
    pub fn scenarios(&mut self) -> Result<Vec<ChallengeScenario>, String> {
        if self.scenarios_cache.is_none() {
            let raw = self.read_json_asset("challenges", "scenarios.json", SCENARIOS_FALLBACK);
            let parsed: Vec<ChallengeScenario> = serde_json::from_str(&raw)
                .map_err(|e| format!("Failed parsing scenarios.json: {}", e))?;
            self.scenarios_cache = Some(parsed);
        }
        Ok(self.scenarios_cache.as_ref().unwrap().clone())
    }

    /// Returns a specific realistic challenge scenario by ID.
    pub fn get_scenario(&mut self, id: &str) -> Result<ChallengeScenario, String> {
        self.scenarios()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("Challenge scenario '{}' not found", id))
    }

    /// Loads all curated "Fix This System" troubleshooting scenarios.
    pub fn troubleshooting_scenarios(&mut self) -> Result<Vec<TroubleshootingScenario>, String> {
        if self.troubleshooting_cache.is_none() {
            let raw = self.read_json_asset(
                "challenges",
                "troubleshooting.json",
                TROUBLESHOOTING_FALLBACK,
            );
            let parsed: Vec<TroubleshootingScenario> = serde_json::from_str(&raw)
                .map_err(|e| format!("Failed parsing troubleshooting.json: {}", e))?;
            self.troubleshooting_cache = Some(parsed);
        }
        Ok(self.troubleshooting_cache.as_ref().unwrap().clone())
    }

    /// Returns a specific troubleshooting scenario by ID.
    pub fn get_troubleshooting_scenario(
        &mut self,
        id: &str,
    ) -> Result<TroubleshootingScenario, String> {
        self.troubleshooting_scenarios()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("Troubleshooting scenario '{}' not found", id))
    }
}
