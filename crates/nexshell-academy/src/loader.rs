use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::schema::{Lesson, LessonSummary, LevelIndex, LevelPack};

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

/// Lazy-loading curriculum catalog.
///
/// Prefers external JSON files under `<resources_dir>/content/lessons/` (enabling incremental
/// curriculum updates via the GitHub updater) with embedded `include_str!` fallback.
pub struct LessonCatalog {
    resources_dir: Option<PathBuf>,
    cache: BTreeMap<u8, LevelPack>,
}

impl LessonCatalog {
    pub fn new(resources_dir: Option<PathBuf>) -> Self {
        Self {
            resources_dir,
            cache: BTreeMap::new(),
        }
    }

    pub fn from_disk_dir(dir: &Path) -> Self {
        Self::new(Some(dir.to_path_buf()))
    }

    fn read_level_json(&self, filename: &str, fallback: &str) -> String {
        if let Some(dir) = &self.resources_dir {
            let candidates = [
                dir.join("lessons").join(filename),
                dir.join("content").join("lessons").join(filename),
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

    /// Loads and caches a single level pack on demand.
    pub fn load_level(&mut self, level: u8) -> Result<&LevelPack, String> {
        if !self.cache.contains_key(&level) {
            let (_, filename, fallback) = LEVEL_FILES
                .iter()
                .find(|(lvl, _, _)| *lvl == level)
                .ok_or_else(|| format!("Unknown curriculum level: {}", level))?;
            let raw = self.read_level_json(filename, fallback);
            let pack: LevelPack = serde_json::from_str(&raw)
                .map_err(|e| format!("Failed parsing {}: {}", filename, e))?;
            self.cache.insert(level, pack);
        }
        Ok(self.cache.get(&level).unwrap())
    }

    /// Returns lightweight index metadata for all 6 levels.
    pub fn index(&mut self) -> Result<Vec<LevelIndex>, String> {
        let mut out = Vec::new();
        for (lvl, _, _) in LEVEL_FILES {
            let pack = self.load_level(*lvl)?;
            out.push(LevelIndex {
                level: pack.level,
                title: pack.title.clone(),
                description: pack.description.clone(),
                lesson_count: pack.lessons.len(),
                lesson_summaries: pack
                    .lessons
                    .iter()
                    .map(|l| LessonSummary {
                        id: l.id.clone(),
                        level: l.level,
                        order: l.order,
                        title: l.title.clone(),
                        summary: l.summary.clone(),
                        duration_min: l.duration_min,
                        xp_reward: l.xp_reward,
                        commands_covered: l.commands_covered.clone(),
                        exercise_count: l.exercises.len(),
                    })
                    .collect(),
            });
        }
        Ok(out)
    }

    /// Finds a full lesson definition by its unique ID.
    pub fn get_lesson(&mut self, lesson_id: &str) -> Result<Lesson, String> {
        for (lvl, _, _) in LEVEL_FILES {
            let pack = self.load_level(*lvl)?;
            if let Some(lesson) = pack.lessons.iter().find(|l| l.id == lesson_id) {
                return Ok(lesson.clone());
            }
        }
        Err(format!("Lesson '{}' not found", lesson_id))
    }

    /// Returns all lessons across all levels (used mainly in validation tests).
    pub fn all_lessons(&mut self) -> Result<Vec<Lesson>, String> {
        let mut out = Vec::new();
        for (lvl, _, _) in LEVEL_FILES {
            out.extend(self.load_level(*lvl)?.lessons.clone());
        }
        Ok(out)
    }
}
