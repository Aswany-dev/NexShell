use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use nexshell_academy::{
    achievement_catalog, all_commands, analyze_input, apply_setup, diagnose_error, find_command,
    verify_checks, AchievementDef, AssistantMode, CommandDoc, ErrorDiagnosis, InputAnalysis,
    Lesson, LessonCatalog, LevelIndex, MasteryTier, ProgressSummary, UnlockedAchievement,
    UserProgress, VerificationReport,
};
use nexshell_distro::{
    all_profiles, build_initial_vfs, get_profile, DistroId, DistroProfile, PackageDatabase,
};
use nexshell_shell::{ExecResult, ShellSession};
use nexshell_updater::{
    apply_incremental_update, compute_update_plan, load_local_manifest, ApplyReport,
    FetchedManifest, GitHubUpdateClient, UpdatePlan, UpdaterConfig,
};
use nexshell_vfs::Vfs;
use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: String,
    pub font_size: u32,
    pub font_family: String,
    pub assistant_mode: AssistantMode,
    pub daily_xp_goal: u32,
    pub auto_check_updates: bool,
    pub active_distro: DistroId,
    pub line_height: f32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "nexshell-dark".into(),
            font_size: 14,
            font_family: "JetBrains Mono, Cascadia Code, Fira Code, monospace".into(),
            assistant_mode: AssistantMode::Guided,
            daily_xp_goal: 150,
            auto_check_updates: true,
            active_distro: DistroId::Ubuntu,
            line_height: 1.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabSnapshot {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub prompt: String,
    pub user: String,
    pub distro: DistroId,
    pub history: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveLab {
    pub lesson_id: String,
    pub lesson_title: String,
    pub item_id: String,
    pub is_challenge: bool,
    pub title: String,
    pub prompt: String,
    pub expected_output: String,
    pub hints: Vec<String>,
    pub xp: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapState {
    pub app_version: String,
    pub repo: String,
    pub active_distro: DistroProfile,
    pub all_distros: Vec<DistroProfile>,
    pub settings: AppSettings,
    pub progress: ProgressSummary,
    pub tabs: Vec<TabSnapshot>,
    pub levels: Vec<LevelIndex>,
    pub active_lab: Option<ActiveLab>,
    pub data_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecuteResponse {
    pub exec: ExecResult,
    pub diagnosis: Option<ErrorDiagnosis>,
    pub verification: Option<VerificationReport>,
    pub unlocked_achievements: Vec<UnlockedAchievement>,
    pub progress: ProgressSummary,
    pub lab_completed_now: bool,
    pub xp_gained: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasteryRow {
    pub command: String,
    pub executions: u32,
    pub successes: u32,
    pub errors: u32,
    pub flags_count: usize,
    pub tier: MasteryTier,
    pub needs_practice: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgressReport {
    pub summary: ProgressSummary,
    pub daily_log: BTreeMap<String, u32>,
    pub completed_lessons: Vec<String>,
    pub completed_exercises: Vec<String>,
    pub completed_challenges: Vec<String>,
    pub passed_assessments: Vec<String>,
    pub mastery: Vec<MasteryRow>,
    pub unlocked_achievements: Vec<UnlockedAchievement>,
    pub all_achievements: Vec<AchievementDef>,
    pub distros_visited: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssessmentSubmission {
    pub lesson_id: String,
    pub score: usize,
    pub total: usize,
    pub passed: bool,
    pub xp_gained: u32,
    pub details: Vec<bool>,
    pub unlocked_achievements: Vec<UnlockedAchievement>,
    pub progress: ProgressSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResponse {
    pub current_version: String,
    pub repo: String,
    pub plan: UpdatePlan,
    pub error: Option<String>,
}

/// Core application state shared verbatim by Tauri desktop (`src-tauri`) and dev preview (`nexshell-preview`).
pub struct AppState {
    pub data_dir: PathBuf,
    pub install_dir: PathBuf,
    pub settings: AppSettings,
    pub progress: UserProgress,
    pub catalog: LessonCatalog,
    pub updater_config: UpdaterConfig,
    pub tabs: BTreeMap<String, ShellSession>,
    pub tab_order: Vec<String>,
    pub next_tab_num: usize,
    pub active_lab: Option<ActiveLab>,
    pub active_lab_checks: Vec<nexshell_academy::CheckRule>,
    pub last_fetched_update: Option<(UpdatePlan, FetchedManifest)>,
}

impl AppState {
    pub fn initialize(data_dir: PathBuf, resources_dir: Option<PathBuf>) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let install_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_else(|| data_dir.clone());

        let settings =
            load_json::<AppSettings>(&data_dir.join("settings.json")).unwrap_or_default();
        let mut progress =
            UserProgress::load_from_file(&data_dir.join("progress.json")).unwrap_or_default();
        progress.daily_xp_goal = settings.daily_xp_goal;

        let catalog = LessonCatalog::new(resources_dir);
        let mut state = Self {
            data_dir,
            install_dir,
            settings,
            progress,
            catalog,
            updater_config: UpdaterConfig::default(),
            tabs: BTreeMap::new(),
            tab_order: Vec::new(),
            next_tab_num: 1,
            active_lab: None,
            active_lab_checks: Vec::new(),
            last_fetched_update: None,
        };

        let _ = state.create_tab_internal(state.settings.active_distro);
        state
    }

    fn vfs_path(&self, distro: DistroId) -> PathBuf {
        self.data_dir.join(format!("vfs_{}.json", distro.as_str()))
    }

    fn pkg_path(&self, distro: DistroId) -> PathBuf {
        self.data_dir.join(format!("pkgs_{}.json", distro.as_str()))
    }

    fn load_session_for(&self, distro: DistroId) -> ShellSession {
        let profile = get_profile(distro);
        let vfs = Vfs::load_from_file(&self.vfs_path(distro))
            .unwrap_or_else(|_| build_initial_vfs(&profile));
        let packages = load_json::<PackageDatabase>(&self.pkg_path(distro))
            .unwrap_or_else(|| PackageDatabase::for_distro(distro));
        ShellSession::with_state(profile, vfs, packages)
    }

    fn persist_session(&self, session: &ShellSession) {
        let distro = session.profile.id;
        let _ = session.vfs.save_to_file(&self.vfs_path(distro));
        save_json(&self.pkg_path(distro), &session.packages);
    }

    fn persist_meta(&self) {
        save_json(&self.data_dir.join("settings.json"), &self.settings);
        let _ = self
            .progress
            .save_to_file(&self.data_dir.join("progress.json"));
    }

    fn tab_snapshot(&self, id: &str, s: &ShellSession) -> TabSnapshot {
        TabSnapshot {
            id: id.to_string(),
            title: format!(
                "{} — {}",
                s.profile.name,
                s.cwd
                    .rsplit('/')
                    .next()
                    .filter(|x| !x.is_empty())
                    .unwrap_or("/")
            ),
            cwd: s.cwd.clone(),
            prompt: s.prompt(),
            user: s.user.username.clone(),
            distro: s.profile.id,
            history: s.history.clone(),
        }
    }

    pub fn get_bootstrap_state(&mut self) -> Result<BootstrapState, String> {
        let levels = self.catalog.index()?;
        let tabs: Vec<TabSnapshot> = self
            .tab_order
            .iter()
            .filter_map(|id| self.tabs.get(id).map(|s| self.tab_snapshot(id, s)))
            .collect();
        Ok(BootstrapState {
            app_version: APP_VERSION.to_string(),
            repo: self.updater_config.repo.clone(),
            active_distro: get_profile(self.settings.active_distro),
            all_distros: all_profiles(),
            settings: self.settings.clone(),
            progress: self.progress.summary(),
            tabs,
            levels,
            active_lab: self.active_lab.clone(),
            data_dir: self.data_dir.to_string_lossy().to_string(),
        })
    }

    pub fn create_tab_internal(&mut self, distro: DistroId) -> TabSnapshot {
        let id = format!("tab-{}", self.next_tab_num);
        self.next_tab_num += 1;
        let session = if let Some(existing_id) = self.tab_order.first() {
            if let Some(existing) = self.tabs.get(existing_id) {
                if existing.profile.id == distro {
                    ShellSession::with_state(
                        existing.profile.clone(),
                        existing.vfs.clone(),
                        existing.packages.clone(),
                    )
                } else {
                    self.load_session_for(distro)
                }
            } else {
                self.load_session_for(distro)
            }
        } else {
            self.load_session_for(distro)
        };
        let snap = self.tab_snapshot(&id, &session);
        self.tabs.insert(id.clone(), session);
        self.tab_order.push(id);
        snap
    }

    pub fn close_tab(&mut self, tab_id: &str) -> Result<Vec<TabSnapshot>, String> {
        if self.tab_order.len() <= 1 {
            return Err("At least one terminal tab must remain open.".into());
        }
        if let Some(s) = self.tabs.remove(tab_id) {
            self.persist_session(&s);
        }
        self.tab_order.retain(|id| id != tab_id);
        Ok(self
            .tab_order
            .iter()
            .filter_map(|id| self.tabs.get(id).map(|s| self.tab_snapshot(id, s)))
            .collect())
    }

    pub fn execute_command(
        &mut self,
        tab_id: &str,
        command: &str,
    ) -> Result<ExecuteResponse, String> {
        let prev_xp = self.progress.xp;
        let distro = self.settings.active_distro;
        let assistant_mode = self.settings.assistant_mode;

        let (exec, diagnosis, verification, unlocked_extra, lab_done_now) = {
            let session = self
                .tabs
                .get_mut(tab_id)
                .ok_or_else(|| format!("Tab '{}' not found", tab_id))?;

            let exec = session.execute(command);
            let diagnosis = if assistant_mode == AssistantMode::Off {
                None
            } else {
                diagnose_error(command, &exec, &session.cwd, distro, &session.vfs)
            };

            let mut verification = None;
            let mut extra_ach = Vec::new();
            let mut lab_done_now = false;

            if let Some(lab) = &self.active_lab {
                let rep = verify_checks(session, &exec, &self.active_lab_checks);
                if rep.passed {
                    if lab.is_challenge {
                        let (is_new, ach) = self.progress.mark_challenge_done(&lab.item_id, lab.xp);
                        lab_done_now = is_new;
                        extra_ach = ach;
                    } else {
                        let (is_new, ach) = self.progress.mark_exercise_done(&lab.item_id, lab.xp);
                        lab_done_now = is_new;
                        extra_ach = ach;
                    }
                }
                verification = Some(rep);
            }

            (exec, diagnosis, verification, extra_ach, lab_done_now)
        };

        let mut unlocked =
            self.progress
                .record_command(command, &exec.parsed_commands, exec.exit_code);
        unlocked.extend(unlocked_extra);

        if let Some(session) = self.tabs.get(tab_id) {
            self.persist_session(session);
        }
        self.persist_meta();

        let xp_gained = self.progress.xp.saturating_sub(prev_xp);
        Ok(ExecuteResponse {
            exec,
            diagnosis,
            verification,
            unlocked_achievements: unlocked,
            progress: self.progress.summary(),
            lab_completed_now: lab_done_now,
            xp_gained,
        })
    }

    pub fn analyze(&self, tab_id: &str, line: &str, cursor: usize) -> InputAnalysis {
        let Some(s) = self.tabs.get(tab_id) else {
            return InputAnalysis {
                tokens: Vec::new(),
                hint: None,
                ghost_completion: None,
                completions: Vec::new(),
            };
        };
        analyze_input(
            line,
            cursor,
            &s.cwd,
            s.profile.id,
            &s.vfs,
            &s.env,
            self.settings.assistant_mode,
        )
    }

    pub fn get_command_hover(&self, cmd: &str) -> Option<CommandDoc> {
        find_command(cmd)
    }

    pub fn list_commands(&self) -> Vec<CommandDoc> {
        all_commands()
    }

    pub fn switch_distro(&mut self, distro: DistroId) -> Result<BootstrapState, String> {
        // Save current active sessions first
        if let Some(first_id) = self.tab_order.first().cloned() {
            if let Some(s) = self.tabs.get(&first_id) {
                self.persist_session(s);
            }
        }
        self.settings.active_distro = distro;
        self.progress.record_distro_visit(distro.as_str());
        self.tabs.clear();
        self.tab_order.clear();
        let _ = self.create_tab_internal(distro);
        self.active_lab = None;
        self.active_lab_checks.clear();
        self.persist_meta();
        self.get_bootstrap_state()
    }

    pub fn reset_vfs(&mut self, tab_id: &str) -> Result<TabSnapshot, String> {
        let distro = self.settings.active_distro;
        let profile = get_profile(distro);
        let fresh_vfs = build_initial_vfs(&profile);
        let fresh_pkgs = PackageDatabase::for_distro(distro);
        let fresh_session = ShellSession::with_state(profile, fresh_vfs, fresh_pkgs);
        self.persist_session(&fresh_session);
        self.tabs.insert(tab_id.to_string(), fresh_session);
        // Also reset any other open tabs to clean state
        for id in &self.tab_order {
            if id != tab_id {
                let s = self.load_session_for(distro);
                self.tabs.insert(id.clone(), s);
            }
        }
        Ok(self.tab_snapshot(tab_id, &self.tabs[tab_id]))
    }

    pub fn get_lesson_detail(&mut self, lesson_id: &str) -> Result<Lesson, String> {
        self.catalog.get_lesson(lesson_id)
    }

    pub fn start_lab(
        &mut self,
        tab_id: &str,
        lesson_id: &str,
        exercise_index: Option<usize>,
    ) -> Result<ActiveLab, String> {
        let lesson = self.catalog.get_lesson(lesson_id)?;
        let (lab, setup, checks) = match exercise_index {
            Some(idx) => {
                let ex = lesson
                    .exercises
                    .get(idx)
                    .ok_or_else(|| format!("Exercise index {} out of range", idx))?;
                (
                    ActiveLab {
                        lesson_id: lesson.id.clone(),
                        lesson_title: lesson.title.clone(),
                        item_id: ex.id.clone(),
                        is_challenge: false,
                        title: ex.title.clone(),
                        prompt: ex.prompt.clone(),
                        expected_output: ex.expected_output.clone(),
                        hints: ex.hints.clone(),
                        xp: ex.xp,
                    },
                    ex.setup_vfs.clone(),
                    ex.checks.clone(),
                )
            }
            None => (
                ActiveLab {
                    lesson_id: lesson.id.clone(),
                    lesson_title: lesson.title.clone(),
                    item_id: lesson.challenge.id.clone(),
                    is_challenge: true,
                    title: lesson.challenge.title.clone(),
                    prompt: lesson.challenge.prompt.clone(),
                    expected_output: lesson.challenge.expected_output.clone(),
                    hints: lesson.challenge.hints.clone(),
                    xp: lesson.challenge.xp,
                },
                lesson.challenge.setup_vfs.clone(),
                lesson.challenge.checks.clone(),
            ),
        };

        if let Some(session) = self.tabs.get_mut(tab_id) {
            apply_setup(session, &setup);
        }
        if let Some(session) = self.tabs.get(tab_id) {
            self.persist_session(session);
        }

        self.active_lab = Some(lab.clone());
        self.active_lab_checks = checks;
        Ok(lab)
    }

    pub fn clear_active_lab(&mut self) {
        self.active_lab = None;
        self.active_lab_checks.clear();
    }

    pub fn submit_assessment(
        &mut self,
        lesson_id: &str,
        answers: &[usize],
    ) -> Result<AssessmentSubmission, String> {
        let lesson = self.catalog.get_lesson(lesson_id)?;
        let mut details = Vec::new();
        let mut score = 0usize;
        for (i, q) in lesson.assessment.iter().enumerate() {
            let ok = answers.get(i).copied() == Some(q.correct_index);
            if ok {
                score += 1;
            }
            details.push(ok);
        }
        let total = lesson.assessment.len();
        let passed = score == total && total > 0;
        let prev_xp = self.progress.xp;
        let unlocked = if passed {
            self.progress
                .mark_assessment_passed(lesson_id, lesson.xp_reward)
                .1
        } else {
            Vec::new()
        };
        self.persist_meta();
        Ok(AssessmentSubmission {
            lesson_id: lesson_id.to_string(),
            score,
            total,
            passed,
            xp_gained: self.progress.xp.saturating_sub(prev_xp),
            details,
            unlocked_achievements: unlocked,
            progress: self.progress.summary(),
        })
    }

    pub fn progress_report(&self) -> ProgressReport {
        let mut mastery: Vec<MasteryRow> = self
            .progress
            .command_mastery
            .iter()
            .map(|(cmd, s)| MasteryRow {
                command: cmd.clone(),
                executions: s.executions,
                successes: s.successes,
                errors: s.errors,
                flags_count: s.flags_used.len(),
                tier: s.tier(),
                needs_practice: s.needs_practice(),
            })
            .collect();
        mastery.sort_by_key(|a| std::cmp::Reverse(a.executions));

        ProgressReport {
            summary: self.progress.summary(),
            daily_log: self.progress.daily_log.clone(),
            completed_lessons: self.progress.completed_lessons.iter().cloned().collect(),
            completed_exercises: self.progress.completed_exercises.iter().cloned().collect(),
            completed_challenges: self.progress.completed_challenges.iter().cloned().collect(),
            passed_assessments: self.progress.passed_assessments.iter().cloned().collect(),
            mastery,
            unlocked_achievements: self.progress.achievements.clone(),
            all_achievements: achievement_catalog().to_vec(),
            distros_visited: self.progress.distros_visited.iter().cloned().collect(),
        }
    }

    pub fn update_settings(&mut self, settings: AppSettings) -> AppSettings {
        self.progress.daily_xp_goal = settings.daily_xp_goal;
        self.settings = settings;
        self.persist_meta();
        self.settings.clone()
    }

    pub fn export_progress_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(&self.progress).map_err(|e| e.to_string())
    }

    pub fn import_progress_json(&mut self, raw: &str) -> Result<ProgressSummary, String> {
        let imported: UserProgress =
            serde_json::from_str(raw).map_err(|e| format!("Invalid progress JSON: {}", e))?;
        self.progress = imported;
        self.persist_meta();
        Ok(self.progress.summary())
    }

    pub async fn check_for_updates(&mut self) -> UpdateCheckResponse {
        let client = match GitHubUpdateClient::new(
            APP_VERSION,
            &self.updater_config.api_base,
            &self.updater_config.repo,
            self.updater_config.public_key_b64.clone(),
            self.updater_config.allow_unsigned,
        ) {
            Ok(c) => c,
            Err(e) => {
                return UpdateCheckResponse {
                    current_version: APP_VERSION.into(),
                    repo: self.updater_config.repo.clone(),
                    plan: UpdatePlan::UpToDate {
                        current_version: APP_VERSION.into(),
                    },
                    error: Some(e.to_string()),
                };
            }
        };

        match client.fetch_latest_manifest().await {
            Ok(fetched) => {
                let local = load_local_manifest(&self.install_dir);
                match compute_update_plan(
                    APP_VERSION,
                    &self.install_dir,
                    local.as_ref(),
                    &fetched.manifest,
                    fetched.signature_status.clone(),
                ) {
                    Ok(plan) => {
                        self.last_fetched_update = Some((plan.clone(), fetched));
                        UpdateCheckResponse {
                            current_version: APP_VERSION.into(),
                            repo: self.updater_config.repo.clone(),
                            plan,
                            error: None,
                        }
                    }
                    Err(e) => UpdateCheckResponse {
                        current_version: APP_VERSION.into(),
                        repo: self.updater_config.repo.clone(),
                        plan: UpdatePlan::UpToDate {
                            current_version: APP_VERSION.into(),
                        },
                        error: Some(e.to_string()),
                    },
                }
            }
            Err(e) => UpdateCheckResponse {
                current_version: APP_VERSION.into(),
                repo: self.updater_config.repo.clone(),
                plan: UpdatePlan::UpToDate {
                    current_version: APP_VERSION.into(),
                },
                error: Some(e.to_string()),
            },
        }
    }

    pub async fn apply_available_update(&mut self) -> Result<ApplyReport, String> {
        let Some((plan, fetched)) = self.last_fetched_update.clone() else {
            return Err("No update check has found an applicable update yet.".into());
        };
        let client = GitHubUpdateClient::new(
            APP_VERSION,
            &self.updater_config.api_base,
            &self.updater_config.repo,
            self.updater_config.public_key_b64.clone(),
            self.updater_config.allow_unsigned,
        )
        .map_err(|e| e.to_string())?;
        apply_incremental_update(&client, &self.install_dir, &plan, &fetched.manifest)
            .await
            .map_err(|e| e.to_string())
    }
}

fn load_json<T: for<'de> Deserialize<'de>>(path: &PathBuf) -> Option<T> {
    let raw = fs::read(path).ok()?;
    serde_json::from_slice(&raw).ok()
}

fn save_json<T: Serialize>(path: &PathBuf, value: &T) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if let Ok(raw) = serde_json::to_vec_pretty(value) {
        if fs::write(&tmp, raw).is_ok() {
            let _ = fs::rename(&tmp, path);
        }
    }
}
