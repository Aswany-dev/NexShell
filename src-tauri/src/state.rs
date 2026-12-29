use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::Utc;
use nexshell_academy::{
    achievement_catalog, all_commands, analyze_with_context, apply_setup, build_adaptive_profile,
    classify_mistake, daily_missions_for_date, diagnose_error, evaluate_skill_tree, find_command,
    find_daily_mission, find_incident, find_question, incident_cards, validate_custom_challenge,
    verify_checks, verify_checks_with_history, AchievementDef, ActiveReviewPrompt, AdaptiveProfile,
    AnalysisContext, AssistantMode, ChallengeAttempt, ChallengeScenario, CommandDoc,
    CustomChallengeExport, DailyMissionsSnapshot, ErrorDiagnosis, ErrorMode, IncidentScenarioCard,
    InputAnalysis, LearningRecommendation, LearningTrackIndex, Lesson, LessonCatalog, LevelIndex,
    MasteryTier, ProgressSummary, RetentionDashboard, ReviewOutcome, ReviewQuestionType,
    SkillLevel, SkillTreeSnapshot, TerminalMode, TroubleshootingScenarioCard, UnlockedAchievement,
    UserProgress, UserTitleInfo, VerificationReport, CUSTOM_CHALLENGE_FORMAT_VERSION,
};
use nexshell_distro::{
    all_profiles, build_initial_vfs, get_profile, DistroId, DistroProfile, PackageDatabase,
};
use nexshell_shell::runtime::{ProcessTable, ServiceManager};
use nexshell_shell::{
    bundled_sample_plugins, check_plugin_compatibility, validate_plugin_manifest,
    CommandExecutionTrace, CommandStatus, DockerState, ExecResult, GitPullRequest, GitRepo,
    GitState, InstalledPlugin, NetworkState, PluginManifest, RegisteredPluginCommand, ShellSession,
    SshState, TraceStep, PLUGIN_API_VERSION,
};
use nexshell_updater::{
    apply_incremental_update_with_log, compute_update_plan, load_local_manifest, ApplyReport,
    FetchedManifest, GitHubUpdateClient, UpdatePlan, UpdaterConfig,
};
use nexshell_vfs::{
    can_write, expand_tilde, format_mode, normalize_path, split_parent_name, Mode, NodeKind,
    UserContext, Vfs,
};
use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_PREVIEW_BYTES: usize = 128 * 1024;
const MAX_SEARCH_RESULTS: usize = 200;
const MAX_PERSISTED_HISTORY: usize = 200;
const MAX_TAB_TITLE_LEN: usize = 48;
const MAX_AUTO_SNAPSHOTS: usize = 30;

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn difficulty_for_level(level: u8) -> &'static str {
    match level {
        1..=2 => "Beginner",
        3..=4 => "Intermediate",
        5 => "Advanced",
        _ => "Professional",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiLanguage {
    #[default]
    En,
    Ar,
}

fn default_accent_color() -> String {
    "emerald".into()
}
fn default_cursor_style() -> String {
    "bar".into()
}
fn default_ghost_opacity() -> f32 {
    0.42
}
fn default_true() -> bool {
    true
}
fn default_sound_volume() -> f32 {
    0.45
}
fn default_experience_level() -> String {
    "beginner".into()
}
fn default_immersive_shortcut() -> String {
    "F11".into()
}

pub fn normalize_immersive_shortcut(raw: &str) -> String {
    match raw.trim() {
        "F11" | "Ctrl+Shift+F" | "Alt+Enter" => raw.trim().to_string(),
        _ => default_immersive_shortcut(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: String,
    pub font_size: u32,
    pub font_family: String,
    pub assistant_mode: AssistantMode,
    #[serde(default)]
    pub terminal_mode: TerminalMode,
    #[serde(default)]
    pub error_mode: ErrorMode,
    #[serde(default)]
    pub language: UiLanguage,
    pub daily_xp_goal: u32,
    pub auto_check_updates: bool,
    pub active_distro: DistroId,
    pub line_height: f32,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(default = "default_cursor_style")]
    pub cursor_style: String,
    #[serde(default = "default_ghost_opacity")]
    pub ghost_opacity: f32,
    #[serde(default = "default_true")]
    pub sound_enabled: bool,
    #[serde(default = "default_sound_volume")]
    pub sound_volume: f32,
    #[serde(default = "default_true")]
    pub sound_errors: bool,
    #[serde(default = "default_true")]
    pub sound_achievements: bool,
    #[serde(default = "default_true")]
    pub animations_enabled: bool,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default = "default_experience_level")]
    pub experience_level: String,
    #[serde(default = "default_true")]
    pub show_welcome_on_start: bool,
    #[serde(default = "default_true")]
    pub retention_reviews_enabled: bool,
    #[serde(default)]
    pub immersive_mode: bool,
    #[serde(default = "default_true")]
    pub immersive_remember_on_restart: bool,
    #[serde(default = "default_true")]
    pub immersive_boot_sequence: bool,
    #[serde(default = "default_immersive_shortcut")]
    pub immersive_shortcut: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "nexshell-dark".into(),
            font_size: 14,
            font_family: "JetBrains Mono, Cascadia Code, Fira Code, monospace".into(),
            assistant_mode: AssistantMode::Guided,
            terminal_mode: TerminalMode::Learn,
            error_mode: ErrorMode::Educational,
            language: UiLanguage::En,
            daily_xp_goal: 150,
            auto_check_updates: true,
            active_distro: DistroId::Ubuntu,
            line_height: 1.5,
            accent_color: default_accent_color(),
            cursor_style: default_cursor_style(),
            ghost_opacity: default_ghost_opacity(),
            sound_enabled: true,
            sound_volume: default_sound_volume(),
            sound_errors: true,
            sound_achievements: true,
            animations_enabled: true,
            reduced_motion: false,
            onboarding_completed: false,
            experience_level: default_experience_level(),
            show_welcome_on_start: true,
            retention_reviews_enabled: true,
            immersive_mode: false,
            immersive_remember_on_restart: true,
            immersive_boot_sequence: true,
            immersive_shortcut: default_immersive_shortcut(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SplitMode {
    #[default]
    None,
    Vertical,
    Horizontal,
}

fn default_split_ratio() -> f32 {
    0.5
}

fn default_next_workspace_num() -> usize {
    2
}

const MAX_WORKSPACE_NAME_LEN: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceLayout {
    pub active_tab_id: String,
    #[serde(default)]
    pub split_mode: SplitMode,
    #[serde(default)]
    pub secondary_tab_id: Option<String>,
    #[serde(default = "default_split_ratio")]
    pub split_ratio: f32,
    #[serde(default)]
    pub explorer_open: bool,
}

impl Default for WorkspaceLayout {
    fn default() -> Self {
        Self {
            active_tab_id: "tab-1".into(),
            split_mode: SplitMode::None,
            secondary_tab_id: None,
            split_ratio: default_split_ratio(),
            explorer_open: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalWorkspaceDef {
    pub id: String,
    pub name: String,
    pub tab_ids: Vec<String>,
    pub active_tab_id: String,
    #[serde(default)]
    pub split_mode: SplitMode,
    #[serde(default)]
    pub secondary_tab_id: Option<String>,
    #[serde(default = "default_split_ratio")]
    pub split_ratio: f32,
    #[serde(default)]
    pub explorer_open: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedTab {
    id: String,
    custom_title: Option<String>,
    cwd: String,
    history: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedSession {
    next_tab_num: usize,
    layout: WorkspaceLayout,
    tabs: Vec<PersistedTab>,
    #[serde(default)]
    workspaces: Vec<TerminalWorkspaceDef>,
    #[serde(default)]
    active_workspace_id: Option<String>,
    #[serde(default = "default_next_workspace_num")]
    next_workspace_num: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabSnapshot {
    pub id: String,
    pub title: String,
    pub custom_title: Option<String>,
    pub cwd: String,
    pub prompt: String,
    pub user: String,
    pub distro: DistroId,
    pub history: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TroubleshootingDebrief {
    pub root_cause: String,
    #[serde(default)]
    pub how_diagnosed: String,
    pub why_solution_works: String,
    #[serde(default)]
    pub prevention_tip: String,
    #[serde(default)]
    pub solution_commands: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveLab {
    pub lesson_id: String,
    pub lesson_title: String,
    pub item_id: String,
    pub is_challenge: bool,
    #[serde(default)]
    pub is_scenario: bool,
    #[serde(default)]
    pub is_troubleshooting: bool,
    #[serde(default)]
    pub is_daily_mission: bool,
    #[serde(default)]
    pub target_secs: Option<u64>,
    #[serde(default)]
    pub concept_brief: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub difficulty: String,
    #[serde(default)]
    pub scenario_context: Option<String>,
    pub title: String,
    pub prompt: String,
    pub expected_output: String,
    pub hints: Vec<String>,
    pub xp: u32,
    #[serde(default)]
    pub commands_covered: Vec<String>,
    #[serde(default)]
    pub solution_explanation: String,
    #[serde(default)]
    pub solution_commands: Vec<String>,
    #[serde(default)]
    pub root_cause: String,
    #[serde(default)]
    pub how_diagnosed: String,
    #[serde(default)]
    pub why_solution_works: String,
    #[serde(default)]
    pub prevention_tip: String,
    #[serde(default)]
    pub pre_lab_snapshot_id: Option<String>,
    #[serde(default)]
    pub hints_revealed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMeta {
    pub id: String,
    pub name: String,
    pub description: String,
    pub distro: DistroId,
    pub created_at: i64,
    #[serde(default)]
    pub automatic: bool,
    #[serde(default)]
    pub trigger_command: Option<String>,
    pub vfs_nodes: usize,
    pub installed_packages: usize,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentSnapshot {
    pub meta: SnapshotMeta,
    pub vfs: Vfs,
    pub packages: PackageDatabase,
    pub services: ServiceManager,
    pub processes: ProcessTable,
    #[serde(default)]
    pub network: NetworkState,
    #[serde(default)]
    pub docker: DockerState,
    #[serde(default)]
    pub ssh: SshState,
    #[serde(default)]
    pub git: GitState,
    #[serde(default)]
    pub tab_cwd: String,
    #[serde(default)]
    pub tab_env: BTreeMap<String, String>,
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
    pub workspace_layout: WorkspaceLayout,
    #[serde(default)]
    pub workspaces: Vec<TerminalWorkspaceDef>,
    #[serde(default)]
    pub active_workspace_id: String,
    pub vfs_revision: u64,
    pub levels: Vec<LevelIndex>,
    pub tracks: Vec<LearningTrackIndex>,
    pub scenarios: Vec<ChallengeScenario>,
    pub custom_scenarios: Vec<ChallengeScenario>,
    #[serde(default)]
    pub troubleshooting_scenarios: Vec<TroubleshootingScenarioCard>,
    pub snapshots: Vec<SnapshotMeta>,
    pub plugins: Vec<InstalledPlugin>,
    pub plugin_api_version: String,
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
    pub vfs_revision: u64,
    #[serde(default)]
    pub auto_snapshot: Option<SnapshotMeta>,
    #[serde(default)]
    pub troubleshooting_debrief: Option<TroubleshootingDebrief>,
    #[serde(default)]
    pub execution_trace: Option<CommandExecutionTrace>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VfsNodeEntry {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub is_hidden: bool,
    pub is_executable: bool,
    pub mode_rwx: String,
    pub mode_octal: String,
    pub owner: String,
    pub group: String,
    pub uid: u32,
    pub gid: u32,
    pub size_bytes: u64,
    pub modified_at: i64,
    pub symlink_target: Option<String>,
    #[serde(default)]
    pub is_broken_symlink: bool,
    pub child_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VfsDirListing {
    pub path: String,
    pub entries: Vec<VfsNodeEntry>,
    pub revision: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VfsFilePreview {
    pub meta: VfsNodeEntry,
    pub content: String,
    pub is_binary: bool,
    pub truncated: bool,
    pub editable: bool,
    pub total_bytes: u64,
    pub line_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VfsMutationResult {
    pub path: String,
    pub revision: u64,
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
    pub hints_used: u32,
    pub exercises_passed: u32,
    pub challenges_passed: u32,
    pub accuracy_pct: u32,
    pub skill_level: SkillLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackProgressRow {
    pub id: String,
    pub order: u8,
    pub title: String,
    pub difficulty: String,
    pub completed_lessons: usize,
    pub total_lessons: usize,
    pub completed_challenges: usize,
    pub total_challenges: usize,
    pub pct: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaygroundRunResponse {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub duration_ms: u64,
    pub trace: Vec<TraceStep>,
    pub final_variables: BTreeMap<String, String>,
    pub unlocked_achievements: Vec<UnlockedAchievement>,
    pub progress: ProgressSummary,
    pub vfs_revision: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgressReport {
    pub summary: ProgressSummary,
    pub overall_proficiency_pct: u32,
    pub total_lessons: usize,
    pub total_scenarios: usize,
    pub avg_challenge_duration_secs: Option<u64>,
    pub total_hints_used: u32,
    pub daily_log: BTreeMap<String, u32>,
    pub completed_lessons: Vec<String>,
    pub completed_exercises: Vec<String>,
    pub completed_challenges: Vec<String>,
    pub passed_assessments: Vec<String>,
    pub challenge_history: Vec<ChallengeAttempt>,
    pub track_progress: Vec<TrackProgressRow>,
    pub recommendations: Vec<LearningRecommendation>,
    pub weak_commands: Vec<MasteryRow>,
    pub mastery: Vec<MasteryRow>,
    pub unlocked_achievements: Vec<UnlockedAchievement>,
    pub all_achievements: Vec<AchievementDef>,
    pub titles: Vec<UserTitleInfo>,
    pub distros_visited: Vec<String>,
    pub retention: RetentionDashboard,
    pub adaptive_profile: AdaptiveProfile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewSubmissionResult {
    pub outcome: ReviewOutcome,
    pub unlocked_achievements: Vec<UnlockedAchievement>,
    pub progress: ProgressSummary,
    pub dashboard: RetentionDashboard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewMiniTaskResult {
    pub passed: bool,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub verification: VerificationReport,
    pub submission: Option<ReviewSubmissionResult>,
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
    /// Canonical live virtual environment shared across every terminal tab and the Visual Explorer.
    pub shared_vfs: Vfs,
    pub shared_packages: PackageDatabase,
    pub shared_services: ServiceManager,
    pub shared_processes: ProcessTable,
    pub shared_network: NetworkState,
    pub shared_docker: DockerState,
    pub shared_ssh: SshState,
    pub shared_git: GitState,
    pub vfs_revision: u64,
    pub tabs: BTreeMap<String, ShellSession>,
    pub tab_titles: BTreeMap<String, String>,
    pub tab_order: Vec<String>,
    pub next_tab_num: usize,
    pub workspace_layout: WorkspaceLayout,
    pub workspaces: Vec<TerminalWorkspaceDef>,
    pub active_workspace_id: String,
    pub next_workspace_num: usize,
    pub active_lab: Option<ActiveLab>,
    pub active_lab_checks: Vec<nexshell_academy::CheckRule>,
    pub active_lab_started_at: Option<i64>,
    pub active_lab_hints_used: u32,
    pub active_lab_commands: Vec<String>,
    pub active_lab_hidden_debrief: Option<TroubleshootingDebrief>,
    pub custom_challenges: Vec<ChallengeScenario>,
    pub plugins: Vec<InstalledPlugin>,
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

        let mut catalog = LessonCatalog::new(resources_dir);
        if !progress.completed_lessons.is_empty() {
            if let Ok(all_lessons) = catalog.all_lessons() {
                progress.retention.sync_completed_lessons(
                    &progress.completed_lessons,
                    &all_lessons,
                    Utc::now(),
                );
            }
        }
        let distro = settings.active_distro;
        let (
            shared_vfs,
            shared_packages,
            shared_services,
            shared_processes,
            shared_network,
            shared_docker,
            shared_ssh,
            shared_git,
        ) = load_shared_env(&data_dir, distro);

        let custom_challenges =
            load_json::<Vec<ChallengeScenario>>(&data_dir.join("custom_challenges.json"))
                .unwrap_or_default();

        let plugins_path = data_dir.join("plugins").join("plugins.json");
        let plugins: Vec<InstalledPlugin> = if plugins_path.exists() {
            let mut loaded = load_json::<Vec<InstalledPlugin>>(&plugins_path).unwrap_or_default();
            for p in &mut loaded {
                let (compat, note) = check_plugin_compatibility(&p.manifest, APP_VERSION);
                p.compatible = compat;
                p.compatibility_note = note;
                if !compat {
                    p.enabled = false;
                }
            }
            loaded
        } else {
            let seeded = bundled_sample_plugins(APP_VERSION);
            save_json(&plugins_path, &seeded);
            seeded
        };

        let mut state = Self {
            data_dir,
            install_dir,
            settings,
            progress,
            catalog,
            updater_config: UpdaterConfig::default(),
            shared_vfs,
            shared_packages,
            shared_services,
            shared_processes,
            shared_network,
            shared_docker,
            shared_ssh,
            shared_git,
            vfs_revision: 1,
            tabs: BTreeMap::new(),
            tab_titles: BTreeMap::new(),
            tab_order: Vec::new(),
            next_tab_num: 1,
            workspace_layout: WorkspaceLayout::default(),
            workspaces: Vec::new(),
            active_workspace_id: "ws-1".into(),
            next_workspace_num: 2,
            active_lab: None,
            active_lab_checks: Vec::new(),
            active_lab_started_at: None,
            active_lab_hints_used: 0,
            active_lab_commands: Vec::new(),
            active_lab_hidden_debrief: None,
            custom_challenges,
            plugins,
            last_fetched_update: None,
        };

        state.restore_or_init_tabs(distro);
        state.sync_plugin_commands();
        state
    }

    fn custom_challenges_path(&self) -> PathBuf {
        self.data_dir.join("custom_challenges.json")
    }

    fn plugins_path(&self) -> PathBuf {
        self.data_dir.join("plugins").join("plugins.json")
    }

    fn snapshots_dir(&self, distro: DistroId) -> PathBuf {
        self.data_dir.join("snapshots").join(distro.as_str())
    }

    fn enabled_plugin_commands(&self) -> BTreeMap<String, RegisteredPluginCommand> {
        let mut map = BTreeMap::new();
        for p in &self.plugins {
            if !p.enabled || !p.compatible {
                continue;
            }
            for spec in &p.manifest.commands {
                map.entry(spec.name.clone())
                    .or_insert_with(|| RegisteredPluginCommand {
                        plugin_id: p.manifest.id.clone(),
                        plugin_name: p.manifest.name.clone(),
                        plugin_version: p.manifest.version.clone(),
                        permissions: p.manifest.permissions.clone(),
                        spec: spec.clone(),
                    });
            }
        }
        map
    }

    fn sync_plugin_commands(&mut self) {
        let map = self.enabled_plugin_commands();
        for session in self.tabs.values_mut() {
            session.plugin_commands = map.clone();
        }
    }

    fn vfs_path_for(data_dir: &Path, distro: DistroId) -> PathBuf {
        data_dir.join(format!("vfs_{}.json", distro.as_str()))
    }

    fn pkg_path_for(data_dir: &Path, distro: DistroId) -> PathBuf {
        data_dir.join(format!("pkgs_{}.json", distro.as_str()))
    }

    fn net_path_for(data_dir: &Path, distro: DistroId) -> PathBuf {
        data_dir.join(format!("net_{}.json", distro.as_str()))
    }

    fn docker_path_for(data_dir: &Path, distro: DistroId) -> PathBuf {
        data_dir.join(format!("docker_{}.json", distro.as_str()))
    }

    fn ssh_path_for(data_dir: &Path, distro: DistroId) -> PathBuf {
        data_dir.join(format!("ssh_{}.json", distro.as_str()))
    }

    fn git_path_for(data_dir: &Path, distro: DistroId) -> PathBuf {
        data_dir.join(format!("git_{}.json", distro.as_str()))
    }

    fn session_path(&self, distro: DistroId) -> PathBuf {
        self.data_dir
            .join(format!("session_{}.json", distro.as_str()))
    }

    fn make_tab_shell(&self, distro: DistroId) -> ShellSession {
        let profile = get_profile(distro);
        let placeholder_vfs = Vfs::new(distro.as_str(), &profile.name, &profile.hostname);
        let placeholder_pkgs = PackageDatabase {
            distro,
            installed: BTreeMap::new(),
            available: BTreeMap::new(),
            last_updated: None,
        };
        let mut session = ShellSession::with_state(profile, placeholder_vfs, placeholder_pkgs);
        session.plugin_commands = self.enabled_plugin_commands();
        session
    }

    /// Runs `f` against the specified tab with the canonical shared environment swapped in.
    fn with_live_session<F, R>(&mut self, tab_id: &str, f: F) -> Result<R, String>
    where
        F: FnOnce(&mut ShellSession) -> R,
    {
        let session = self
            .tabs
            .get_mut(tab_id)
            .ok_or_else(|| format!("Tab '{}' not found", tab_id))?;

        std::mem::swap(&mut session.vfs, &mut self.shared_vfs);
        std::mem::swap(&mut session.packages, &mut self.shared_packages);
        std::mem::swap(&mut session.services, &mut self.shared_services);
        std::mem::swap(&mut session.processes, &mut self.shared_processes);
        std::mem::swap(&mut session.network, &mut self.shared_network);
        std::mem::swap(&mut session.docker, &mut self.shared_docker);
        std::mem::swap(&mut session.ssh, &mut self.shared_ssh);
        std::mem::swap(&mut session.git, &mut self.shared_git);

        let result = f(session);

        std::mem::swap(&mut session.vfs, &mut self.shared_vfs);
        std::mem::swap(&mut session.packages, &mut self.shared_packages);
        std::mem::swap(&mut session.services, &mut self.shared_services);
        std::mem::swap(&mut session.processes, &mut self.shared_processes);
        std::mem::swap(&mut session.network, &mut self.shared_network);
        std::mem::swap(&mut session.docker, &mut self.shared_docker);
        std::mem::swap(&mut session.ssh, &mut self.shared_ssh);
        std::mem::swap(&mut session.git, &mut self.shared_git);

        Ok(result)
    }

    fn restore_or_init_tabs(&mut self, distro: DistroId) {
        self.tabs.clear();
        self.tab_titles.clear();
        self.tab_order.clear();
        self.workspaces.clear();
        self.active_workspace_id = "ws-1".into();
        self.next_workspace_num = 2;
        self.next_tab_num = 1;

        let profile = get_profile(distro);
        let home = profile.home_dir(&profile.default_user);

        if let Some(saved) = load_json::<PersistedSession>(&self.session_path(distro)) {
            if !saved.tabs.is_empty() {
                let mut max_num = 0usize;
                for pt in saved.tabs {
                    if let Some(n) = pt
                        .id
                        .strip_prefix("tab-")
                        .and_then(|s| s.parse::<usize>().ok())
                    {
                        max_num = max_num.max(n);
                    }
                    let mut shell = self.make_tab_shell(distro);
                    if self.shared_vfs.is_dir("/", &pt.cwd) {
                        shell.cwd = pt.cwd;
                    } else {
                        shell.cwd = home.clone();
                    }
                    shell.prev_cwd = shell.cwd.clone();
                    shell.history = pt.history;
                    if let Some(ct) = pt.custom_title.filter(|t| !t.trim().is_empty()) {
                        self.tab_titles.insert(pt.id.clone(), ct);
                    }
                    self.tabs.insert(pt.id.clone(), shell);
                    self.tab_order.push(pt.id);
                }
                self.next_tab_num = saved.next_tab_num.max(max_num + 1);
                let mut layout = saved.layout;
                layout.split_ratio = layout.split_ratio.clamp(0.25, 0.75);
                if !self.tabs.contains_key(&layout.active_tab_id) {
                    layout.active_tab_id = self.tab_order[0].clone();
                }
                if let Some(sec) = &layout.secondary_tab_id {
                    if !self.tabs.contains_key(sec) || sec == &layout.active_tab_id {
                        layout.secondary_tab_id = None;
                        layout.split_mode = SplitMode::None;
                    }
                } else {
                    layout.split_mode = SplitMode::None;
                }

                // Restore workspaces or migrate legacy single-workspace session cleanly
                let mut restored_ws: Vec<TerminalWorkspaceDef> = Vec::new();
                let mut assigned = std::collections::BTreeSet::new();
                let mut max_ws_num = 1usize;
                for mut ws in saved.workspaces {
                    if let Some(n) = ws
                        .id
                        .strip_prefix("ws-")
                        .and_then(|s| s.parse::<usize>().ok())
                    {
                        max_ws_num = max_ws_num.max(n);
                    }
                    ws.tab_ids
                        .retain(|id| self.tabs.contains_key(id) && assigned.insert(id.clone()));
                    if ws.tab_ids.is_empty() {
                        continue;
                    }
                    if !ws.tab_ids.contains(&ws.active_tab_id) {
                        ws.active_tab_id = ws.tab_ids[0].clone();
                    }
                    if let Some(sec) = &ws.secondary_tab_id {
                        if !ws.tab_ids.contains(sec) || sec == &ws.active_tab_id {
                            ws.secondary_tab_id = None;
                            ws.split_mode = SplitMode::None;
                        }
                    } else {
                        ws.split_mode = SplitMode::None;
                    }
                    ws.split_ratio = ws.split_ratio.clamp(0.25, 0.75);
                    restored_ws.push(ws);
                }

                if restored_ws.is_empty() {
                    restored_ws.push(TerminalWorkspaceDef {
                        id: "ws-1".into(),
                        name: "Main".into(),
                        tab_ids: self.tab_order.clone(),
                        active_tab_id: layout.active_tab_id.clone(),
                        split_mode: layout.split_mode,
                        secondary_tab_id: layout.secondary_tab_id.clone(),
                        split_ratio: layout.split_ratio,
                        explorer_open: layout.explorer_open,
                    });
                } else {
                    // Attach any orphaned tabs to the first workspace
                    for tid in &self.tab_order {
                        if !assigned.contains(tid) {
                            restored_ws[0].tab_ids.push(tid.clone());
                        }
                    }
                }

                let active_ws_id = saved
                    .active_workspace_id
                    .filter(|id| restored_ws.iter().any(|w| &w.id == id))
                    .unwrap_or_else(|| restored_ws[0].id.clone());

                if let Some(ws) = restored_ws.iter().find(|w| w.id == active_ws_id) {
                    layout = WorkspaceLayout {
                        active_tab_id: ws.active_tab_id.clone(),
                        split_mode: ws.split_mode,
                        secondary_tab_id: ws.secondary_tab_id.clone(),
                        split_ratio: ws.split_ratio,
                        explorer_open: ws.explorer_open,
                    };
                }

                self.workspaces = restored_ws;
                self.active_workspace_id = active_ws_id;
                self.next_workspace_num = saved.next_workspace_num.max(max_ws_num + 1);
                self.workspace_layout = layout;
                return;
            }
        }

        let id = format!("tab-{}", self.next_tab_num);
        self.next_tab_num += 1;
        let session = self.make_tab_shell(distro);
        self.tabs.insert(id.clone(), session);
        self.tab_order.push(id.clone());
        self.workspaces.push(TerminalWorkspaceDef {
            id: "ws-1".into(),
            name: "Main".into(),
            tab_ids: vec![id.clone()],
            active_tab_id: id.clone(),
            split_mode: SplitMode::None,
            secondary_tab_id: None,
            split_ratio: default_split_ratio(),
            explorer_open: false,
        });
        self.active_workspace_id = "ws-1".into();
        self.next_workspace_num = 2;
        self.workspace_layout = WorkspaceLayout {
            active_tab_id: id,
            split_mode: SplitMode::None,
            secondary_tab_id: None,
            split_ratio: default_split_ratio(),
            explorer_open: false,
        };
        self.persist_session_layout();
    }

    fn persist_shared_env(&self) {
        let distro = self.settings.active_distro;
        let _ = self
            .shared_vfs
            .save_to_file(&Self::vfs_path_for(&self.data_dir, distro));
        save_json(
            &Self::pkg_path_for(&self.data_dir, distro),
            &self.shared_packages,
        );
        save_json(
            &Self::net_path_for(&self.data_dir, distro),
            &self.shared_network,
        );
        save_json(
            &Self::docker_path_for(&self.data_dir, distro),
            &self.shared_docker,
        );
        save_json(
            &Self::ssh_path_for(&self.data_dir, distro),
            &self.shared_ssh,
        );
        save_json(
            &Self::git_path_for(&self.data_dir, distro),
            &self.shared_git,
        );
    }

    fn persist_session_layout(&self) {
        let distro = self.settings.active_distro;
        let tabs: Vec<PersistedTab> = self
            .tab_order
            .iter()
            .filter_map(|id| {
                let s = self.tabs.get(id)?;
                let hist_len = s.history.len();
                let start = hist_len.saturating_sub(MAX_PERSISTED_HISTORY);
                Some(PersistedTab {
                    id: id.clone(),
                    custom_title: self.tab_titles.get(id).cloned(),
                    cwd: s.cwd.clone(),
                    history: s.history[start..].to_vec(),
                })
            })
            .collect();
        let persisted = PersistedSession {
            next_tab_num: self.next_tab_num,
            layout: self.workspace_layout.clone(),
            tabs,
            workspaces: self.workspaces.clone(),
            active_workspace_id: Some(self.active_workspace_id.clone()),
            next_workspace_num: self.next_workspace_num,
        };
        save_json(&self.session_path(distro), &persisted);
    }

    fn persist_meta(&self) {
        save_json(&self.data_dir.join("settings.json"), &self.settings);
        let _ = self
            .progress
            .save_to_file(&self.data_dir.join("progress.json"));
    }

    fn ensure_valid_tab_cwds(
        &mut self,
        deleted_or_moved_from: Option<&str>,
        new_target: Option<&str>,
    ) {
        let home = get_profile(self.settings.active_distro)
            .home_dir(&get_profile(self.settings.active_distro).default_user);
        for session in self.tabs.values_mut() {
            if let (Some(old), Some(newp)) = (deleted_or_moved_from, new_target) {
                let prefix = format!("{}/", old.trim_end_matches('/'));
                if session.cwd == old {
                    session.cwd = newp.to_string();
                } else if let Some(rest) = session.cwd.strip_prefix(&prefix) {
                    session.cwd = format!("{}/{}", newp.trim_end_matches('/'), rest);
                }
            }
            if !self.shared_vfs.is_dir("/", &session.cwd) {
                let (parent, _) = split_parent_name(&session.cwd);
                if self.shared_vfs.is_dir("/", &parent) {
                    session.cwd = parent;
                } else {
                    session.cwd = home.clone();
                }
            }
        }
    }

    fn tab_snapshot(&self, id: &str, s: &ShellSession) -> TabSnapshot {
        let custom_title = self.tab_titles.get(id).cloned();
        let auto_title = format!(
            "{} — {}",
            s.profile.name,
            s.cwd
                .rsplit('/')
                .next()
                .filter(|x| !x.is_empty())
                .unwrap_or("/")
        );
        TabSnapshot {
            id: id.to_string(),
            title: custom_title.clone().unwrap_or(auto_title),
            custom_title,
            cwd: s.cwd.clone(),
            prompt: s.prompt(),
            user: s.user.username.clone(),
            distro: s.profile.id,
            history: s.history.clone(),
        }
    }

    fn tab_user(&self, tab_id: &str) -> Result<UserContext, String> {
        self.tabs
            .get(tab_id)
            .map(|s| s.user.clone())
            .ok_or_else(|| format!("Tab '{}' not found", tab_id))
    }

    pub fn get_bootstrap_state(&mut self) -> Result<BootstrapState, String> {
        let levels = self.catalog.index()?;
        let tracks = self.catalog.tracks()?;
        let scenarios = self.catalog.scenarios()?;
        let troubleshooting_scenarios = self.list_troubleshooting_scenarios()?;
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
            workspace_layout: self.workspace_layout.clone(),
            workspaces: self.workspaces.clone(),
            active_workspace_id: self.active_workspace_id.clone(),
            vfs_revision: self.vfs_revision,
            levels,
            tracks,
            scenarios,
            custom_scenarios: self.custom_challenges.clone(),
            troubleshooting_scenarios,
            snapshots: self.list_snapshots(),
            plugins: self.plugins.clone(),
            plugin_api_version: PLUGIN_API_VERSION.to_string(),
            active_lab: self.active_lab.clone(),
            data_dir: self.data_dir.to_string_lossy().to_string(),
        })
    }

    pub fn create_tab_internal(&mut self, distro: DistroId) -> TabSnapshot {
        let id = format!("tab-{}", self.next_tab_num);
        self.next_tab_num += 1;
        let session = self.make_tab_shell(distro);
        let snap = self.tab_snapshot(&id, &session);
        self.tabs.insert(id.clone(), session);
        self.tab_order.push(id.clone());
        if let Some(ws) = self
            .workspaces
            .iter_mut()
            .find(|w| w.id == self.active_workspace_id)
        {
            ws.tab_ids.push(id);
        }
        self.persist_session_layout();
        snap
    }

    pub fn duplicate_tab(&mut self, tab_id: &str) -> Result<TabSnapshot, String> {
        let (src_distro, src_cwd) = {
            let src = self
                .tabs
                .get(tab_id)
                .ok_or_else(|| format!("Tab '{}' not found", tab_id))?;
            (src.profile.id, src.cwd.clone())
        };
        let id = format!("tab-{}", self.next_tab_num);
        self.next_tab_num += 1;
        let mut session = self.make_tab_shell(src_distro);
        if self.shared_vfs.is_dir("/", &src_cwd) {
            session.cwd = src_cwd.clone();
            session.prev_cwd = src_cwd;
        }
        if let Some(src_title) = self.tab_titles.get(tab_id) {
            let dup_title: String = format!("{} (copy)", src_title)
                .chars()
                .take(MAX_TAB_TITLE_LEN)
                .collect();
            self.tab_titles.insert(id.clone(), dup_title);
        }
        let snap = self.tab_snapshot(&id, &session);
        self.tabs.insert(id.clone(), session);
        self.tab_order.push(id.clone());
        if let Some(ws) = self
            .workspaces
            .iter_mut()
            .find(|w| w.id == self.active_workspace_id)
        {
            ws.tab_ids.push(id);
        }
        self.persist_session_layout();
        Ok(snap)
    }

    pub fn close_tab(&mut self, tab_id: &str) -> Result<Vec<TabSnapshot>, String> {
        if self.tab_order.len() <= 1 {
            return Err("At least one terminal tab must remain open.".into());
        }
        if let Some(ws) = self
            .workspaces
            .iter()
            .find(|w| w.tab_ids.iter().any(|t| t == tab_id))
        {
            if ws.tab_ids.len() <= 1 {
                return Err(
                    "Each workspace must keep at least one open tab. Close the workspace instead."
                        .into(),
                );
            }
        }
        self.tabs.remove(tab_id);
        self.tab_titles.remove(tab_id);
        self.tab_order.retain(|id| id != tab_id);
        for ws in &mut self.workspaces {
            ws.tab_ids.retain(|id| id != tab_id);
            if ws.active_tab_id == tab_id {
                if let Some(first) = ws.tab_ids.first() {
                    ws.active_tab_id = first.clone();
                }
            }
            if ws.secondary_tab_id.as_deref() == Some(tab_id) {
                ws.secondary_tab_id = None;
                ws.split_mode = SplitMode::None;
            }
        }
        if self.workspace_layout.active_tab_id == tab_id {
            self.workspace_layout.active_tab_id = self
                .workspaces
                .iter()
                .find(|w| w.id == self.active_workspace_id)
                .and_then(|w| w.tab_ids.first().cloned())
                .unwrap_or_else(|| self.tab_order[0].clone());
        }
        if self.workspace_layout.secondary_tab_id.as_deref() == Some(tab_id) {
            self.workspace_layout.secondary_tab_id = None;
            self.workspace_layout.split_mode = SplitMode::None;
        }
        self.persist_shared_env();
        self.persist_session_layout();
        Ok(self
            .tab_order
            .iter()
            .filter_map(|id| self.tabs.get(id).map(|s| self.tab_snapshot(id, s)))
            .collect())
    }

    pub fn rename_tab(&mut self, tab_id: &str, title: &str) -> Result<TabSnapshot, String> {
        if !self.tabs.contains_key(tab_id) {
            return Err(format!("Tab '{}' not found", tab_id));
        }
        let clean: String = title.trim().chars().take(MAX_TAB_TITLE_LEN).collect();
        if clean.is_empty() {
            self.tab_titles.remove(tab_id);
        } else {
            self.tab_titles.insert(tab_id.to_string(), clean);
        }
        self.persist_session_layout();
        Ok(self.tab_snapshot(tab_id, &self.tabs[tab_id]))
    }

    pub fn save_workspace_layout(&mut self, layout: WorkspaceLayout) -> WorkspaceLayout {
        let mut clean = layout;
        clean.split_ratio = if clean.split_ratio.is_finite() {
            clean.split_ratio.clamp(0.25, 0.75)
        } else {
            default_split_ratio()
        };
        if !self.tabs.contains_key(&clean.active_tab_id) {
            if let Some(first) = self
                .workspaces
                .iter()
                .find(|w| w.id == self.active_workspace_id)
                .and_then(|w| w.tab_ids.first())
                .or_else(|| self.tab_order.first())
            {
                clean.active_tab_id = first.clone();
            }
        }
        if let Some(sec) = &clean.secondary_tab_id {
            if !self.tabs.contains_key(sec) || sec == &clean.active_tab_id {
                clean.secondary_tab_id = None;
                clean.split_mode = SplitMode::None;
            }
        } else {
            clean.split_mode = SplitMode::None;
        }
        if let Some(ws) = self
            .workspaces
            .iter_mut()
            .find(|w| w.id == self.active_workspace_id)
        {
            ws.active_tab_id = clean.active_tab_id.clone();
            ws.split_mode = clean.split_mode;
            ws.secondary_tab_id = clean.secondary_tab_id.clone();
            ws.split_ratio = clean.split_ratio;
            ws.explorer_open = clean.explorer_open;
        }
        self.workspace_layout = clean.clone();
        self.persist_session_layout();
        clean
    }

    pub fn create_workspace(&mut self, name: Option<&str>) -> Result<BootstrapState, String> {
        let distro = self.settings.active_distro;
        let ws_num = self.next_workspace_num;
        self.next_workspace_num += 1;
        let ws_id = format!("ws-{}", ws_num);
        let ws_name: String = name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Workspace {}", ws_num))
            .chars()
            .take(MAX_WORKSPACE_NAME_LEN)
            .collect();

        // Save current workspace layout snapshot
        if let Some(cur) = self
            .workspaces
            .iter_mut()
            .find(|w| w.id == self.active_workspace_id)
        {
            cur.active_tab_id = self.workspace_layout.active_tab_id.clone();
            cur.split_mode = self.workspace_layout.split_mode;
            cur.secondary_tab_id = self.workspace_layout.secondary_tab_id.clone();
            cur.split_ratio = self.workspace_layout.split_ratio;
            cur.explorer_open = self.workspace_layout.explorer_open;
        }

        let tab_id = format!("tab-{}", self.next_tab_num);
        self.next_tab_num += 1;
        let session = self.make_tab_shell(distro);
        self.tabs.insert(tab_id.clone(), session);
        self.tab_order.push(tab_id.clone());

        self.workspaces.push(TerminalWorkspaceDef {
            id: ws_id.clone(),
            name: ws_name,
            tab_ids: vec![tab_id.clone()],
            active_tab_id: tab_id.clone(),
            split_mode: SplitMode::None,
            secondary_tab_id: None,
            split_ratio: default_split_ratio(),
            explorer_open: false,
        });
        self.active_workspace_id = ws_id;
        self.workspace_layout = WorkspaceLayout {
            active_tab_id: tab_id,
            split_mode: SplitMode::None,
            secondary_tab_id: None,
            split_ratio: default_split_ratio(),
            explorer_open: false,
        };
        self.persist_session_layout();
        self.get_bootstrap_state()
    }

    pub fn switch_workspace(&mut self, workspace_id: &str) -> Result<BootstrapState, String> {
        if !self.workspaces.iter().any(|w| w.id == workspace_id) {
            return Err(format!("Workspace '{}' not found", workspace_id));
        }
        if let Some(cur) = self
            .workspaces
            .iter_mut()
            .find(|w| w.id == self.active_workspace_id)
        {
            cur.active_tab_id = self.workspace_layout.active_tab_id.clone();
            cur.split_mode = self.workspace_layout.split_mode;
            cur.secondary_tab_id = self.workspace_layout.secondary_tab_id.clone();
            cur.split_ratio = self.workspace_layout.split_ratio;
            cur.explorer_open = self.workspace_layout.explorer_open;
        }
        let target = self
            .workspaces
            .iter()
            .find(|w| w.id == workspace_id)
            .expect("workspace exists");
        self.active_workspace_id = target.id.clone();
        self.workspace_layout = WorkspaceLayout {
            active_tab_id: target.active_tab_id.clone(),
            split_mode: target.split_mode,
            secondary_tab_id: target.secondary_tab_id.clone(),
            split_ratio: target.split_ratio.clamp(0.25, 0.75),
            explorer_open: target.explorer_open,
        };
        self.persist_session_layout();
        self.get_bootstrap_state()
    }

    pub fn rename_workspace(
        &mut self,
        workspace_id: &str,
        name: &str,
    ) -> Result<Vec<TerminalWorkspaceDef>, String> {
        let clean: String = name.trim().chars().take(MAX_WORKSPACE_NAME_LEN).collect();
        if clean.is_empty() {
            return Err("Workspace name cannot be empty.".into());
        }
        let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == workspace_id) else {
            return Err(format!("Workspace '{}' not found", workspace_id));
        };
        ws.name = clean;
        self.persist_session_layout();
        Ok(self.workspaces.clone())
    }

    pub fn delete_workspace(&mut self, workspace_id: &str) -> Result<BootstrapState, String> {
        if self.workspaces.len() <= 1 {
            return Err("At least one workspace must remain open.".into());
        }
        let Some(pos) = self.workspaces.iter().position(|w| w.id == workspace_id) else {
            return Err(format!("Workspace '{}' not found", workspace_id));
        };
        let removed = self.workspaces.remove(pos);
        for tid in removed.tab_ids {
            self.tabs.remove(&tid);
            self.tab_titles.remove(&tid);
            self.tab_order.retain(|id| id != &tid);
        }
        if self.active_workspace_id == workspace_id {
            let next = &self.workspaces[0];
            self.active_workspace_id = next.id.clone();
            self.workspace_layout = WorkspaceLayout {
                active_tab_id: next.active_tab_id.clone(),
                split_mode: next.split_mode,
                secondary_tab_id: next.secondary_tab_id.clone(),
                split_ratio: next.split_ratio.clamp(0.25, 0.75),
                explorer_open: next.explorer_open,
            };
        }
        self.persist_shared_env();
        self.persist_session_layout();
        self.get_bootstrap_state()
    }

    pub fn execute_command(
        &mut self,
        tab_id: &str,
        command: &str,
        capture_trace: bool,
    ) -> Result<ExecuteResponse, String> {
        let prev_xp = self.progress.xp;
        let distro = self.settings.active_distro;
        let assistant_mode = self.settings.assistant_mode;
        let terminal_mode = self.settings.terminal_mode;
        let error_mode = self.settings.error_mode;

        let active_lab = self.active_lab.clone();
        let active_checks = self.active_lab_checks.clone();
        let prior_lab_cmds = self.active_lab_commands.clone();

        let auto_snapshot = if let Some(reason) = is_dangerous_command(command) {
            self.create_snapshot(
                tab_id,
                &format!("Auto: {}", reason),
                &format!("Automatic safety snapshot before `{}`", command.trim()),
                true,
                Some(command.trim().to_string()),
            )
            .ok()
        } else {
            None
        };

        let (exec, execution_trace, diagnosis, verification, lab_passed_flag) = self
            .with_live_session(tab_id, |session| {
                let (exec, execution_trace) = session.execute_with_trace(command, capture_trace);
                let diagnosis = if terminal_mode == TerminalMode::Learn
                    && error_mode == ErrorMode::Educational
                    && assistant_mode != AssistantMode::Off
                {
                    diagnose_error(command, &exec, &session.cwd, distro, &session.vfs)
                } else {
                    None
                };

                let mut verification = None;
                let mut passed = false;
                if active_lab.is_some() {
                    let mut all_lab_cmds = prior_lab_cmds.clone();
                    all_lab_cmds.extend(exec.parsed_commands.clone());
                    let rep =
                        verify_checks_with_history(session, &exec, &all_lab_cmds, &active_checks);
                    passed = rep.passed;
                    verification = Some(rep);
                }

                (exec, execution_trace, diagnosis, verification, passed)
            })?;

        if active_lab.is_some() {
            for cmd_name in &exec.parsed_commands {
                if !self.active_lab_commands.contains(cmd_name) {
                    self.active_lab_commands.push(cmd_name.clone());
                }
            }
        }

        let mut unlocked_extra = Vec::new();
        let mut lab_done_now = false;
        let mut troubleshooting_debrief = None;
        if lab_passed_flag {
            if let Some(lab) = self.active_lab.clone() {
                let duration_secs = self
                    .active_lab_started_at
                    .map(|t| now_unix_secs().saturating_sub(t).max(0) as u64)
                    .unwrap_or(0);
                self.progress.record_learning_time(duration_secs.max(15));
                if lab.is_daily_mission {
                    if let Some(mission) = find_daily_mission(&lab.item_id) {
                        let today = Utc::now().format("%Y-%m-%d").to_string();
                        let (is_new, _earned, _beat_speed, ach) = self
                            .progress
                            .record_daily_mission_complete(&today, mission, duration_secs);
                        lab_done_now = is_new;
                        unlocked_extra = ach;
                    }
                } else if lab.is_troubleshooting {
                    if lab.lesson_id == "incident" {
                        let (earned, ach) =
                            self.progress.record_incident_complete(&lab.item_id, lab.xp);
                        lab_done_now = earned > 0;
                        unlocked_extra = ach;
                    } else {
                        let (is_new, _earned, ach) = self.progress.record_troubleshooting_complete(
                            &lab.item_id,
                            &lab.title,
                            &lab.difficulty,
                            duration_secs,
                            self.active_lab_hints_used,
                            lab.xp,
                            &lab.commands_covered,
                        );
                        lab_done_now = is_new;
                        unlocked_extra = ach;
                    }
                    if let Some(debrief) = self.active_lab_hidden_debrief.clone() {
                        if let Some(active) = self.active_lab.as_mut() {
                            active.root_cause = debrief.root_cause.clone();
                            active.how_diagnosed = debrief.how_diagnosed.clone();
                            active.why_solution_works = debrief.why_solution_works.clone();
                            active.prevention_tip = debrief.prevention_tip.clone();
                            active.solution_commands = debrief.solution_commands.clone();
                        }
                        troubleshooting_debrief = Some(debrief);
                    }
                } else if lab.is_challenge {
                    let (is_new, ach) = self.progress.record_challenge_attempt(
                        &lab.item_id,
                        &lab.title,
                        &lab.difficulty,
                        duration_secs,
                        self.active_lab_hints_used,
                        lab.xp,
                        &lab.commands_covered,
                    );
                    lab_done_now = is_new;
                    unlocked_extra = ach;
                } else {
                    let (is_new, ach) = self.progress.record_exercise_completion(
                        &lab.item_id,
                        lab.xp,
                        &lab.commands_covered,
                    );
                    lab_done_now = is_new;
                    unlocked_extra = ach;
                }
                if lab_done_now && !lab.is_scenario && !lab.is_troubleshooting {
                    self.progress
                        .record_lesson_concepts(&lab.lesson_id, &lab.commands_covered);
                }
            }
        }

        self.ensure_valid_tab_cwds(None, None);
        self.vfs_revision += 1;

        let mut unlocked =
            self.progress
                .record_command(command, &exec.parsed_commands, exec.exit_code);
        if exec.exit_code == 0 {
            let trimmed_cmd = command.to_ascii_lowercase();
            let is_pkg_op = exec
                .parsed_commands
                .iter()
                .any(|c| matches!(c.as_str(), "apt" | "apt-get" | "pacman" | "yay" | "dnf"))
                && (trimmed_cmd.contains(" install ")
                    || trimmed_cmd.contains(" upgrade")
                    || trimmed_cmd.contains(" -s ")
                    || trimmed_cmd.contains(" -syu"));
            if is_pkg_op {
                unlocked.extend(self.progress.record_package_operation());
            }
        }
        if exec.exit_code != 0 {
            let cat = classify_mistake(&exec.stderr, diagnosis.as_ref());
            let primary_cmd = exec
                .parsed_commands
                .first()
                .map(String::as_str)
                .unwrap_or_else(|| command.split_whitespace().next().unwrap_or(""));
            let headline = diagnosis
                .as_ref()
                .map(|d| d.headline.as_str())
                .unwrap_or("");
            let active_lesson_id = active_lab.as_ref().map(|l| l.lesson_id.as_str());
            self.progress
                .record_terminal_mistake(primary_cmd, cat, headline, active_lesson_id);
        }
        unlocked.extend(unlocked_extra);

        self.persist_shared_env();
        self.persist_session_layout();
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
            vfs_revision: self.vfs_revision,
            auto_snapshot,
            troubleshooting_debrief,
            execution_trace,
        })
    }

    pub fn analyze(&self, tab_id: &str, line: &str, cursor: usize) -> InputAnalysis {
        let Some(s) = self.tabs.get(tab_id) else {
            return InputAnalysis {
                tokens: Vec::new(),
                hint: None,
                ghost_completion: None,
                completions: Vec::new(),
                replace_start: cursor,
                replace_end: cursor,
                active_token_index: None,
            };
        };
        let effective_mode = if self.settings.terminal_mode == TerminalMode::Pro {
            AssistantMode::Off
        } else {
            self.settings.assistant_mode
        };
        let ctx = AnalysisContext {
            cwd: &s.cwd,
            distro: s.profile.id,
            vfs: &self.shared_vfs,
            env: &s.env,
            aliases: &s.aliases,
            history: &s.history,
            packages: Some(&self.shared_packages),
            services: Some(&self.shared_services),
            processes: Some(&self.shared_processes),
            user: &s.user,
        };
        analyze_with_context(line, cursor, &ctx, effective_mode)
    }

    pub fn get_command_hover(&self, cmd: &str) -> Option<CommandDoc> {
        if let Some(doc) = find_command(cmd) {
            return Some(doc);
        }
        let pcmd = self.enabled_plugin_commands().remove(cmd)?;
        Some(plugin_cmd_to_doc(&pcmd))
    }

    pub fn list_commands(&self) -> Vec<CommandDoc> {
        let mut docs = all_commands();
        for pcmd in self.enabled_plugin_commands().values() {
            docs.push(plugin_cmd_to_doc(pcmd));
        }
        docs
    }

    pub fn switch_distro(&mut self, distro: DistroId) -> Result<BootstrapState, String> {
        // Persist current distro's environment and tab session layout before switching
        self.persist_shared_env();
        self.persist_session_layout();

        self.settings.active_distro = distro;
        self.progress.record_distro_visit(distro.as_str());
        let (vfs, pkgs, svcs, procs, net, docker, ssh, git) =
            load_shared_env(&self.data_dir, distro);
        self.shared_vfs = vfs;
        self.shared_packages = pkgs;
        self.shared_services = svcs;
        self.shared_processes = procs;
        self.shared_network = net;
        self.shared_docker = docker;
        self.shared_ssh = ssh;
        self.shared_git = git;
        self.vfs_revision += 1;

        self.restore_or_init_tabs(distro);
        self.sync_plugin_commands();
        self.clear_active_lab();
        self.persist_meta();
        self.get_bootstrap_state()
    }

    pub fn reset_vfs(&mut self, tab_id: &str) -> Result<TabSnapshot, String> {
        let _ = self.create_snapshot(
            tab_id,
            "Auto-backup before VFS reset",
            "Automatic safety snapshot taken before resetting the virtual filesystem.",
            true,
            Some("reset_vfs".into()),
        );
        let distro = self.settings.active_distro;
        let profile = get_profile(distro);
        let home = profile.home_dir(&profile.default_user);
        self.shared_vfs = build_initial_vfs(&profile);
        self.shared_packages = PackageDatabase::for_distro(distro);
        self.shared_services = ServiceManager::default_for(&profile.hostname);
        self.shared_processes =
            ProcessTable::default_for(&profile.default_user, &profile.shell_name);
        self.shared_network = NetworkState::default();
        self.shared_docker = DockerState::default();
        self.shared_ssh = SshState::default();
        self.shared_git = GitState::default();
        self.vfs_revision += 1;

        for id in self.tab_order.clone() {
            let mut fresh = self.make_tab_shell(distro);
            fresh.cwd = home.clone();
            fresh.prev_cwd = home.clone();
            self.tabs.insert(id, fresh);
        }
        self.persist_shared_env();
        self.persist_session_layout();
        let target = if self.tabs.contains_key(tab_id) {
            tab_id
        } else {
            &self.tab_order[0]
        };
        Ok(self.tab_snapshot(target, &self.tabs[target]))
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
        let difficulty = difficulty_for_level(lesson.level).to_string();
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
                        is_scenario: false,
                        is_troubleshooting: false,
                        is_daily_mission: false,
                        target_secs: None,
                        concept_brief: String::new(),
                        category: String::new(),
                        difficulty,
                        scenario_context: None,
                        title: ex.title.clone(),
                        prompt: ex.prompt.clone(),
                        expected_output: ex.expected_output.clone(),
                        hints: ex.hints.clone(),
                        xp: ex.xp,
                        commands_covered: lesson.commands_covered.clone(),
                        solution_explanation: ex.solution_explanation.clone(),
                        solution_commands: ex.solution_commands.clone(),
                        root_cause: String::new(),
                        why_solution_works: String::new(),
                        how_diagnosed: String::new(),
                        prevention_tip: String::new(),
                        pre_lab_snapshot_id: None,
                        hints_revealed: 0,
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
                    is_scenario: false,
                    is_troubleshooting: false,
                    is_daily_mission: false,
                    target_secs: None,
                    concept_brief: String::new(),
                    category: String::new(),
                    difficulty,
                    scenario_context: None,
                    title: lesson.challenge.title.clone(),
                    prompt: lesson.challenge.prompt.clone(),
                    expected_output: lesson.challenge.expected_output.clone(),
                    hints: lesson.challenge.hints.clone(),
                    xp: lesson.challenge.xp,
                    commands_covered: lesson.commands_covered.clone(),
                    solution_explanation: lesson.challenge.solution_explanation.clone(),
                    solution_commands: lesson.challenge.solution_commands.clone(),
                    root_cause: String::new(),
                    why_solution_works: String::new(),
                    how_diagnosed: String::new(),
                    prevention_tip: String::new(),
                    pre_lab_snapshot_id: None,
                    hints_revealed: 0,
                },
                lesson.challenge.setup_vfs.clone(),
                lesson.challenge.checks.clone(),
            ),
        };

        self.shared_vfs.set_max_bytes(None);
        self.with_live_session(tab_id, |session| {
            apply_setup(session, &setup);
        })?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        self.persist_session_layout();

        self.active_lab = Some(lab.clone());
        self.active_lab_checks = checks;
        self.active_lab_started_at = Some(now_unix_secs());
        self.active_lab_hints_used = 0;
        self.active_lab_commands.clear();
        self.active_lab_hidden_debrief = None;
        Ok(lab)
    }

    pub fn start_scenario(&mut self, tab_id: &str, scenario_id: &str) -> Result<ActiveLab, String> {
        let sc = match self.catalog.get_scenario(scenario_id) {
            Ok(s) => s,
            Err(_) => self
                .custom_challenges
                .iter()
                .find(|c| c.id == scenario_id)
                .cloned()
                .ok_or_else(|| format!("Challenge scenario '{}' not found", scenario_id))?,
        };
        let lab = ActiveLab {
            lesson_id: sc.track_id.clone(),
            lesson_title: format!("Challenge #{}", sc.number),
            item_id: sc.id.clone(),
            is_challenge: true,
            is_scenario: true,
            is_troubleshooting: false,
            is_daily_mission: false,
            target_secs: None,
            concept_brief: String::new(),
            category: sc.track_id.clone(),
            difficulty: sc.difficulty.clone(),
            scenario_context: Some(sc.scenario.clone()),
            title: sc.title.clone(),
            prompt: sc.prompt.clone(),
            expected_output: sc.expected_output.clone(),
            hints: sc.hints.clone(),
            xp: sc.xp,
            commands_covered: sc.commands_covered.clone(),
            solution_explanation: sc.solution_explanation.clone(),
            solution_commands: sc.solution_commands.clone(),
            root_cause: String::new(),
            why_solution_works: String::new(),
            how_diagnosed: String::new(),
            prevention_tip: String::new(),
            pre_lab_snapshot_id: None,
            hints_revealed: 0,
        };
        let setup = sc.setup_vfs.clone();
        let checks = sc.checks.clone();

        self.shared_vfs.set_max_bytes(None);
        self.with_live_session(tab_id, |session| {
            apply_setup(session, &setup);
        })?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        self.persist_session_layout();

        self.active_lab = Some(lab.clone());
        self.active_lab_checks = checks;
        self.active_lab_started_at = Some(now_unix_secs());
        self.active_lab_hints_used = 0;
        self.active_lab_commands.clear();
        self.active_lab_hidden_debrief = None;
        Ok(lab)
    }

    pub fn get_daily_missions(&self) -> DailyMissionsSnapshot {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        daily_missions_for_date(&today, &self.progress)
    }

    pub fn start_daily_mission(
        &mut self,
        tab_id: &str,
        mission_id: &str,
    ) -> Result<ActiveLab, String> {
        let mission = find_daily_mission(mission_id)
            .ok_or_else(|| format!("Daily mission '{}' not found", mission_id))?;
        let lab = ActiveLab {
            lesson_id: "daily-missions".into(),
            lesson_title: "Daily Mission".into(),
            item_id: mission.id.clone(),
            is_challenge: true,
            is_scenario: true,
            is_troubleshooting: false,
            is_daily_mission: true,
            target_secs: Some(mission.target_secs),
            concept_brief: mission.concept_brief.clone(),
            category: mission.category.clone(),
            difficulty: mission.difficulty.clone(),
            scenario_context: Some(mission.scenario_context.clone()),
            title: mission.title.clone(),
            prompt: mission.prompt.clone(),
            expected_output: String::new(),
            hints: mission.hints.clone(),
            xp: mission.xp,
            commands_covered: mission.commands_covered.clone(),
            solution_explanation: String::new(),
            solution_commands: mission.solution_commands.clone(),
            root_cause: String::new(),
            why_solution_works: String::new(),
            how_diagnosed: String::new(),
            prevention_tip: String::new(),
            pre_lab_snapshot_id: None,
            hints_revealed: 0,
        };
        let setup = mission.setup_vfs.clone();
        let checks = mission.checks.clone();

        self.shared_vfs.set_max_bytes(None);
        self.with_live_session(tab_id, |session| {
            apply_setup(session, &setup);
        })?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        self.persist_session_layout();

        self.active_lab = Some(lab.clone());
        self.active_lab_checks = checks;
        self.active_lab_started_at = Some(now_unix_secs());
        self.active_lab_hints_used = 0;
        self.active_lab_commands.clear();
        self.active_lab_hidden_debrief = None;
        Ok(lab)
    }

    pub fn list_troubleshooting_scenarios(
        &mut self,
    ) -> Result<Vec<TroubleshootingScenarioCard>, String> {
        let scenarios = self.catalog.troubleshooting_scenarios()?;
        Ok(scenarios
            .into_iter()
            .map(|sc| TroubleshootingScenarioCard {
                solved: self.progress.completed_troubleshooting.contains(&sc.id),
                id: sc.id,
                number: sc.number,
                title: sc.title,
                category: sc.category,
                difficulty: sc.difficulty,
                estimated_min: sc.estimated_min,
                xp: sc.xp,
                symptoms: sc.symptoms,
                commands_covered: sc.commands_covered,
                hint_count: sc.hints.len(),
            })
            .collect())
    }

    fn start_troubleshooting_with_snapshot(
        &mut self,
        tab_id: &str,
        scenario_id: &str,
        existing_snapshot_id: Option<String>,
    ) -> Result<ActiveLab, String> {
        let sc = self.catalog.get_troubleshooting_scenario(scenario_id)?;
        let snapshot_id = match existing_snapshot_id {
            Some(id) => Some(id),
            None => self
                .create_snapshot(
                    tab_id,
                    &format!("Pre-lab: {}", sc.title),
                    "Automatic safety snapshot captured before starting a troubleshooting lab.",
                    true,
                    Some(format!("troubleshooting:{}", sc.id)),
                )
                .ok()
                .map(|m| m.id),
        };

        let lab = ActiveLab {
            lesson_id: "troubleshooting".into(),
            lesson_title: format!("Fix This System #{}", sc.number),
            item_id: sc.id.clone(),
            is_challenge: true,
            is_scenario: true,
            is_troubleshooting: true,
            is_daily_mission: false,
            target_secs: None,
            concept_brief: String::new(),
            category: sc.category.clone(),
            difficulty: sc.difficulty.clone(),
            scenario_context: Some(sc.symptoms.clone()),
            title: sc.title.clone(),
            prompt: sc.prompt.clone(),
            expected_output: sc.expected_output.clone(),
            hints: sc.hints.clone(),
            xp: sc.xp,
            commands_covered: sc.commands_covered.clone(),
            // Never leak solutions or root cause before verification passes!
            solution_explanation: String::new(),
            solution_commands: Vec::new(),
            root_cause: String::new(),
            why_solution_works: String::new(),
            how_diagnosed: String::new(),
            prevention_tip: String::new(),
            pre_lab_snapshot_id: snapshot_id,
            hints_revealed: 0,
        };
        let hidden = TroubleshootingDebrief {
            root_cause: sc.root_cause.clone(),
            how_diagnosed: String::new(),
            why_solution_works: sc.why_solution_works.clone(),
            prevention_tip: sc.prevention_tip.clone(),
            solution_commands: sc.solution_commands.clone(),
        };
        let setup = sc.setup_vfs.clone();
        let checks = sc.checks.clone();

        self.shared_vfs.set_max_bytes(None);
        self.with_live_session(tab_id, |session| {
            apply_setup(session, &setup);
        })?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        self.persist_session_layout();

        self.active_lab = Some(lab.clone());
        self.active_lab_checks = checks;
        self.active_lab_started_at = Some(now_unix_secs());
        self.active_lab_hints_used = 0;
        self.active_lab_commands.clear();
        self.active_lab_hidden_debrief = Some(hidden);
        Ok(lab)
    }

    pub fn list_incidents(&self) -> Vec<IncidentScenarioCard> {
        incident_cards(&self.progress)
    }

    fn start_incident_with_snapshot(
        &mut self,
        tab_id: &str,
        incident_id: &str,
        existing_snapshot_id: Option<String>,
    ) -> Result<ActiveLab, String> {
        let inc = find_incident(incident_id)
            .ok_or_else(|| format!("Unknown incident '{}'.", incident_id))?;
        let snapshot_id = match existing_snapshot_id {
            Some(id) => Some(id),
            None => self
                .create_snapshot(
                    tab_id,
                    &format!("Pre-incident: {}", inc.code),
                    "Automatic safety snapshot captured before responding to a production incident.",
                    true,
                    Some(format!("incident:{}", inc.id)),
                )
                .ok()
                .map(|m| m.id),
        };

        let lab = ActiveLab {
            lesson_id: "incident".into(),
            lesson_title: format!("{} · {}", inc.code, inc.severity),
            item_id: inc.id.clone(),
            is_challenge: true,
            is_scenario: true,
            is_troubleshooting: true,
            is_daily_mission: false,
            target_secs: None,
            concept_brief: String::new(),
            category: inc.category.clone(),
            difficulty: inc.difficulty.clone(),
            scenario_context: Some(format!("{} — {}", inc.alert_summary, inc.symptoms)),
            title: inc.title.clone(),
            prompt: inc.prompt.clone(),
            expected_output: inc.expected_output.clone(),
            hints: inc.hints.clone(),
            xp: inc.xp,
            commands_covered: inc.commands_covered.clone(),
            // Never leak postmortem or solution commands before verification passes!
            solution_explanation: String::new(),
            solution_commands: Vec::new(),
            root_cause: String::new(),
            how_diagnosed: String::new(),
            why_solution_works: String::new(),
            prevention_tip: String::new(),
            pre_lab_snapshot_id: snapshot_id,
            hints_revealed: 0,
        };
        let hidden = TroubleshootingDebrief {
            root_cause: inc.what_went_wrong.clone(),
            how_diagnosed: inc.how_diagnosed.clone(),
            why_solution_works: inc.what_fixed_it.clone(),
            prevention_tip: inc.how_to_prevent.clone(),
            solution_commands: inc.solution_commands.clone(),
        };
        let setup = inc.setup_vfs.clone();
        let checks = inc.checks.clone();

        self.shared_vfs.set_max_bytes(None);
        self.with_live_session(tab_id, |session| {
            apply_setup(session, &setup);
        })?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        self.persist_session_layout();

        self.active_lab = Some(lab.clone());
        self.active_lab_checks = checks;
        self.active_lab_started_at = Some(now_unix_secs());
        self.active_lab_hints_used = 0;
        self.active_lab_commands.clear();
        self.active_lab_hidden_debrief = Some(hidden);
        Ok(lab)
    }

    pub fn start_incident(&mut self, tab_id: &str, incident_id: &str) -> Result<ActiveLab, String> {
        self.start_incident_with_snapshot(tab_id, incident_id, None)
    }

    pub fn start_troubleshooting_scenario(
        &mut self,
        tab_id: &str,
        scenario_id: &str,
    ) -> Result<ActiveLab, String> {
        self.start_troubleshooting_with_snapshot(tab_id, scenario_id, None)
    }

    pub fn reset_troubleshooting_scenario(&mut self, tab_id: &str) -> Result<ActiveLab, String> {
        let (scenario_id, snap_id, is_incident) = match self.active_lab.as_ref() {
            Some(lab) if lab.is_troubleshooting => (
                lab.item_id.clone(),
                lab.pre_lab_snapshot_id.clone(),
                lab.lesson_id == "incident",
            ),
            _ => return Err("No active troubleshooting scenario to reset.".into()),
        };
        if let Some(ref sid) = snap_id {
            let _ = self.restore_snapshot(tab_id, sid);
        }
        if is_incident {
            self.start_incident_with_snapshot(tab_id, &scenario_id, snap_id)
        } else {
            self.start_troubleshooting_with_snapshot(tab_id, &scenario_id, snap_id)
        }
    }

    pub fn exit_troubleshooting_scenario(
        &mut self,
        tab_id: &str,
        restore_snapshot: bool,
    ) -> Result<Option<BootstrapState>, String> {
        let snap_id = self
            .active_lab
            .as_ref()
            .and_then(|l| l.pre_lab_snapshot_id.clone());
        self.shared_vfs.set_max_bytes(None);
        self.clear_active_lab();
        if restore_snapshot {
            if let Some(sid) = snap_id {
                return self.restore_snapshot(tab_id, &sid).map(Some);
            }
        }
        self.persist_shared_env();
        Ok(None)
    }

    pub fn record_lab_hint(&mut self) -> Result<u32, String> {
        let cmds = match self.active_lab.as_mut() {
            Some(lab) => {
                lab.hints_revealed = lab.hints_revealed.saturating_add(1);
                lab.commands_covered.clone()
            }
            None => return Err("No active lab to record a hint for.".into()),
        };
        self.active_lab_hints_used = self.active_lab_hints_used.saturating_add(1);
        self.progress.record_hint_used(&cmds);
        self.persist_meta();
        Ok(self.active_lab_hints_used)
    }

    pub fn clear_active_lab(&mut self) {
        self.active_lab = None;
        self.active_lab_checks.clear();
        self.active_lab_started_at = None;
        self.active_lab_hints_used = 0;
        self.active_lab_commands.clear();
        self.active_lab_hidden_debrief = None;
    }

    // --- Live Visual Filesystem Explorer API (directly backed by `self.shared_vfs`) ---

    fn build_node_entry(&self, abs_path: &str, name: &str) -> Result<VfsNodeEntry, String> {
        let info = self
            .shared_vfs
            .lstat("/", abs_path)
            .map_err(|e| e.to_string())?;
        let (kind_str, symlink_target, child_count) = match &info.kind {
            NodeKind::Directory { children } => ("dir", None, Some(children.len())),
            NodeKind::File { .. } => ("file", None, None),
            NodeKind::Symlink { target } => ("symlink", Some(target.clone()), None),
            NodeKind::Device(_) => ("device", None, None),
            NodeKind::ProcVirtual(_) => ("proc", None, None),
            NodeKind::SysVirtual(_) => ("sys", None, None),
        };
        let is_executable = !info.kind.is_dir() && (info.meta.mode.bits() & 0o111 != 0);
        let is_broken_symlink =
            info.kind.is_symlink() && self.shared_vfs.is_broken_symlink("/", abs_path);
        Ok(VfsNodeEntry {
            name: name.to_string(),
            path: info.path,
            kind: kind_str.into(),
            is_dir: info.kind.is_dir(),
            is_symlink: info.kind.is_symlink(),
            is_hidden: name.starts_with('.'),
            is_executable,
            mode_rwx: format_mode(&info.kind, info.meta.mode),
            mode_octal: info.meta.mode.format_octal(),
            owner: info.meta.owner,
            group: info.meta.group,
            uid: info.meta.uid,
            gid: info.meta.gid,
            size_bytes: info.kind.size_bytes() as u64,
            modified_at: info.meta.modified_at,
            symlink_target,
            is_broken_symlink,
            child_count,
        })
    }

    fn resolve_explorer_path(&self, tab_id: &str, path: &str) -> Result<String, String> {
        let session = self
            .tabs
            .get(tab_id)
            .ok_or_else(|| format!("Tab '{}' not found", tab_id))?;
        let home = session.home();
        let expanded = expand_tilde(path, &home);
        Ok(normalize_path(&session.cwd, &expanded))
    }

    pub fn vfs_list_dir(
        &self,
        tab_id: &str,
        path: &str,
        show_hidden: bool,
    ) -> Result<VfsDirListing, String> {
        let user = self.tab_user(tab_id)?;
        let abs = self.resolve_explorer_path(tab_id, path)?;
        let dir_entries = self
            .shared_vfs
            .list_dir("/", &abs, &user)
            .map_err(|e| e.to_string())?;
        let mut entries = Vec::with_capacity(dir_entries.len());
        for de in dir_entries {
            if !show_hidden && de.name.starts_with('.') {
                continue;
            }
            let child_path = if abs == "/" {
                format!("/{}", de.name)
            } else {
                format!("{}/{}", abs.trim_end_matches('/'), de.name)
            };
            if let Ok(entry) = self.build_node_entry(&child_path, &de.name) {
                entries.push(entry);
            }
        }
        entries.sort_by(|a, b| {
            b.is_dir.cmp(&a.is_dir).then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
        });
        Ok(VfsDirListing {
            path: abs,
            entries,
            revision: self.vfs_revision,
        })
    }

    pub fn vfs_stat(&self, tab_id: &str, path: &str) -> Result<VfsNodeEntry, String> {
        let abs = self.resolve_explorer_path(tab_id, path)?;
        let (_, name) = split_parent_name(&abs);
        let display_name = if abs == "/" { "/" } else { &name };
        self.build_node_entry(&abs, display_name)
    }

    pub fn vfs_read_preview(&self, tab_id: &str, path: &str) -> Result<VfsFilePreview, String> {
        let user = self.tab_user(tab_id)?;
        let abs = self.resolve_explorer_path(tab_id, path)?;
        let (_, name) = split_parent_name(&abs);
        let meta = self.build_node_entry(&abs, if abs == "/" { "/" } else { &name })?;
        let bytes = self
            .shared_vfs
            .read_file("/", &abs, &user)
            .map_err(|e| e.to_string())?;
        let total_bytes = bytes.len() as u64;
        let truncated = bytes.len() > MAX_PREVIEW_BYTES;
        let slice = if truncated {
            &bytes[..MAX_PREVIEW_BYTES]
        } else {
            &bytes[..]
        };
        let is_binary = slice.contains(&0) || std::str::from_utf8(slice).is_err();
        let content = if is_binary {
            String::new()
        } else {
            String::from_utf8_lossy(slice).into_owned()
        };
        let line_count = if is_binary || content.is_empty() {
            0
        } else {
            content.lines().count()
        };

        let editable = match self.shared_vfs.stat("/", &abs) {
            Ok(info) => {
                matches!(info.kind, NodeKind::File { .. })
                    && !is_binary
                    && !truncated
                    && can_write(
                        &user,
                        info.meta.mode,
                        info.meta.uid,
                        info.meta.gid,
                        &info.meta.group,
                    )
            }
            Err(_) => false,
        };

        Ok(VfsFilePreview {
            meta,
            content,
            is_binary,
            truncated,
            editable,
            total_bytes,
            line_count,
        })
    }

    pub fn vfs_create_file(
        &mut self,
        tab_id: &str,
        path: &str,
        content: &str,
    ) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let abs = self.resolve_explorer_path(tab_id, path)?;
        if self.shared_vfs.lstat("/", &abs).is_ok() {
            return Err(format!("Cannot create '{}': File exists", abs));
        }
        self.shared_vfs
            .write_file("/", &abs, content.as_bytes(), &user)
            .map_err(|e| e.to_string())?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(VfsMutationResult {
            path: abs,
            revision: self.vfs_revision,
        })
    }

    pub fn vfs_write_file(
        &mut self,
        tab_id: &str,
        path: &str,
        content: &str,
    ) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let abs = self.resolve_explorer_path(tab_id, path)?;
        self.shared_vfs
            .write_file("/", &abs, content.as_bytes(), &user)
            .map_err(|e| e.to_string())?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(VfsMutationResult {
            path: abs,
            revision: self.vfs_revision,
        })
    }

    pub fn vfs_mkdir(&mut self, tab_id: &str, path: &str) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let abs = self.resolve_explorer_path(tab_id, path)?;
        self.shared_vfs
            .mkdir("/", &abs, Mode::new(0o755), &user)
            .map_err(|e| e.to_string())?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(VfsMutationResult {
            path: abs,
            revision: self.vfs_revision,
        })
    }

    pub fn vfs_rename(
        &mut self,
        tab_id: &str,
        old_path: &str,
        new_path: &str,
    ) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let old_abs = self.resolve_explorer_path(tab_id, old_path)?;
        let new_abs = self.resolve_explorer_path(tab_id, new_path)?;
        self.shared_vfs
            .move_node("/", &old_abs, &new_abs, &user)
            .map_err(|e| e.to_string())?;
        self.ensure_valid_tab_cwds(Some(&old_abs), Some(&new_abs));
        self.vfs_revision += 1;
        self.persist_shared_env();
        self.persist_session_layout();
        Ok(VfsMutationResult {
            path: new_abs,
            revision: self.vfs_revision,
        })
    }

    pub fn vfs_delete(
        &mut self,
        tab_id: &str,
        path: &str,
        recursive: bool,
    ) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let abs = self.resolve_explorer_path(tab_id, path)?;
        if abs == "/" {
            return Err("Refusing to remove root directory '/'".into());
        }
        if recursive {
            self.shared_vfs
                .remove_all("/", &abs, &user)
                .map_err(|e| e.to_string())?;
        } else {
            self.shared_vfs
                .remove_file("/", &abs, &user)
                .map_err(|e| e.to_string())?;
        }
        self.ensure_valid_tab_cwds(None, None);
        self.vfs_revision += 1;
        self.persist_shared_env();
        self.persist_session_layout();
        Ok(VfsMutationResult {
            path: abs,
            revision: self.vfs_revision,
        })
    }

    pub fn vfs_search(
        &self,
        tab_id: &str,
        root_path: &str,
        query: &str,
        show_hidden: bool,
    ) -> Result<Vec<VfsNodeEntry>, String> {
        let user = self.tab_user(tab_id)?;
        let root_abs = self.resolve_explorer_path(tab_id, root_path)?;
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }

        let skip_virtual = root_abs == "/";
        let mut results = Vec::new();
        let mut queue = VecDeque::new();
        queue.push_back(root_abs);

        while let Some(dir_path) = queue.pop_front() {
            if results.len() >= MAX_SEARCH_RESULTS {
                break;
            }
            let Ok(entries) = self.shared_vfs.list_dir("/", &dir_path, &user) else {
                continue;
            };
            for de in entries {
                if !show_hidden && de.name.starts_with('.') {
                    continue;
                }
                let child_path = if dir_path == "/" {
                    format!("/{}", de.name)
                } else {
                    format!("{}/{}", dir_path.trim_end_matches('/'), de.name)
                };
                if skip_virtual && (child_path == "/proc" || child_path == "/dev") {
                    continue;
                }
                if de.name.to_ascii_lowercase().contains(&needle)
                    || child_path.to_ascii_lowercase().contains(&needle)
                {
                    if let Ok(entry) = self.build_node_entry(&child_path, &de.name) {
                        results.push(entry);
                        if results.len() >= MAX_SEARCH_RESULTS {
                            break;
                        }
                    }
                }
                if de.kind.is_dir() {
                    queue.push_back(child_path);
                }
            }
        }

        Ok(results)
    }

    fn resolve_target_path(&self, src_abs: &str, dst_abs: &str) -> String {
        if self.shared_vfs.is_dir("/", dst_abs) {
            let (_, src_name) = split_parent_name(src_abs);
            if let Ok(info) = self.shared_vfs.stat("/", dst_abs) {
                return format!("{}/{}", info.path.trim_end_matches('/'), src_name);
            }
        }
        dst_abs.to_string()
    }

    pub fn vfs_move(
        &mut self,
        tab_id: &str,
        src_path: &str,
        dst_path: &str,
    ) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let src_abs = self.resolve_explorer_path(tab_id, src_path)?;
        let dst_abs = self.resolve_explorer_path(tab_id, dst_path)?;
        let final_path = self.resolve_target_path(&src_abs, &dst_abs);
        self.shared_vfs
            .move_node("/", &src_abs, &dst_abs, &user)
            .map_err(|e| e.to_string())?;
        self.ensure_valid_tab_cwds(Some(&src_abs), Some(&final_path));
        self.vfs_revision += 1;
        self.persist_shared_env();
        self.persist_session_layout();
        Ok(VfsMutationResult {
            path: final_path,
            revision: self.vfs_revision,
        })
    }

    pub fn vfs_copy(
        &mut self,
        tab_id: &str,
        src_path: &str,
        dst_path: &str,
        recursive: bool,
    ) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let src_abs = self.resolve_explorer_path(tab_id, src_path)?;
        let dst_abs = self.resolve_explorer_path(tab_id, dst_path)?;
        let final_path = self.resolve_target_path(&src_abs, &dst_abs);
        self.shared_vfs
            .copy_node("/", &src_abs, &dst_abs, recursive, &user)
            .map_err(|e| e.to_string())?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(VfsMutationResult {
            path: final_path,
            revision: self.vfs_revision,
        })
    }

    pub fn vfs_chmod(
        &mut self,
        tab_id: &str,
        path: &str,
        mode_spec: &str,
        recursive: bool,
    ) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let abs = self.resolve_explorer_path(tab_id, path)?;
        let spec = mode_spec.trim();
        if spec.is_empty() {
            return Err("Permission mode cannot be empty".into());
        }
        self.shared_vfs
            .chmod("/", &abs, spec, recursive, &user)
            .map_err(|e| e.to_string())?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(VfsMutationResult {
            path: abs,
            revision: self.vfs_revision,
        })
    }

    pub fn vfs_chown(
        &mut self,
        tab_id: &str,
        path: &str,
        owner: Option<&str>,
        group: Option<&str>,
        recursive: bool,
    ) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let abs = self.resolve_explorer_path(tab_id, path)?;
        let clean_owner = owner.map(str::trim).filter(|s| !s.is_empty());
        let clean_group = group.map(str::trim).filter(|s| !s.is_empty());
        if clean_owner.is_none() && clean_group.is_none() {
            return Err("Specify an owner or group name".into());
        }
        self.shared_vfs
            .chown("/", &abs, clean_owner, clean_group, recursive, &user)
            .map_err(|e| e.to_string())?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(VfsMutationResult {
            path: abs,
            revision: self.vfs_revision,
        })
    }

    pub fn vfs_create_symlink(
        &mut self,
        tab_id: &str,
        target: &str,
        link_path: &str,
    ) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let clean_target = target.trim();
        if clean_target.is_empty() {
            return Err("Symlink target cannot be empty".into());
        }
        let abs = self.resolve_explorer_path(tab_id, link_path)?;
        self.shared_vfs
            .create_symlink("/", clean_target, &abs, &user)
            .map_err(|e| e.to_string())?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(VfsMutationResult {
            path: abs,
            revision: self.vfs_revision,
        })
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
                .record_lesson_concepts(lesson_id, &lesson.commands_covered);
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

    // --- Smart Learning Retention (Spaced Repetition) API ---

    pub fn get_due_review(
        &mut self,
        current_lesson_id: Option<&str>,
        force_practice: bool,
    ) -> Result<Option<ActiveReviewPrompt>, String> {
        // Respect user setting for automatic surprise reviews inside lessons;
        // manual on-demand practice from the Memory Review dashboard always works.
        if !force_practice
            && current_lesson_id.is_some()
            && !self.settings.retention_reviews_enabled
        {
            return Ok(None);
        }

        if let Ok(all_lessons) = self.catalog.all_lessons() {
            if !self.progress.completed_lessons.is_empty() {
                let added = self.progress.retention.sync_completed_lessons(
                    &self.progress.completed_lessons,
                    &all_lessons,
                    Utc::now(),
                );
                if added > 0 {
                    self.persist_meta();
                }
            }
        }

        let current_commands = current_lesson_id
            .and_then(|lid| self.catalog.get_lesson(lid).ok())
            .map(|l| l.commands_covered)
            .unwrap_or_default();

        Ok(self.progress.retention.select_review(
            current_lesson_id,
            &current_commands,
            Utc::now(),
            force_practice,
        ))
    }

    pub fn submit_review_answer(
        &mut self,
        question_id: &str,
        selected_index: usize,
        hesitant: bool,
    ) -> Result<ReviewSubmissionResult, String> {
        let question = find_question(question_id)
            .ok_or_else(|| format!("Unknown retention question: {}", question_id))?;
        let correct_index = question.correct_index.ok_or_else(|| {
            "Question is a practical mini-task; use verify_review_mini_task".to_string()
        })?;
        let correct = selected_index == correct_index;
        let (outcome, unlocked) = self
            .progress
            .record_retention_review(&question, correct, hesitant);
        self.persist_meta();
        Ok(ReviewSubmissionResult {
            outcome,
            unlocked_achievements: unlocked,
            progress: self.progress.summary(),
            dashboard: self.progress.retention.dashboard(Utc::now()),
        })
    }

    pub fn verify_review_mini_task(
        &mut self,
        question_id: &str,
        command: &str,
        hesitant: bool,
        record_failure: bool,
    ) -> Result<ReviewMiniTaskResult, String> {
        let question = find_question(question_id)
            .ok_or_else(|| format!("Unknown retention question: {}", question_id))?;
        if question.question_type != ReviewQuestionType::PracticalMiniTask {
            return Err("Question is not a practical mini-task".into());
        }

        // Execute inside an isolated scratch simulation session so quick memory checks
        // never disturb the user's active lesson workspace or virtual filesystem.
        let mut scratch = ShellSession::new(self.settings.active_distro);
        apply_setup(&mut scratch, &question.setup_vfs);
        let exec = scratch.execute(command);
        let verification = verify_checks(&scratch, &exec, &question.checks);
        let passed = verification.passed;

        let submission = if passed || record_failure {
            let (outcome, unlocked) = self
                .progress
                .record_retention_review(&question, passed, hesitant);
            self.persist_meta();
            Some(ReviewSubmissionResult {
                outcome,
                unlocked_achievements: unlocked,
                progress: self.progress.summary(),
                dashboard: self.progress.retention.dashboard(Utc::now()),
            })
        } else {
            None
        };

        Ok(ReviewMiniTaskResult {
            passed,
            stdout: exec.stdout,
            stderr: exec.stderr,
            exit_code: exec.exit_code,
            verification,
            submission,
        })
    }

    pub fn postpone_review(
        &mut self,
        concept_id: &str,
        current_lesson_id: Option<&str>,
    ) -> RetentionDashboard {
        self.progress
            .retention
            .postpone(concept_id, current_lesson_id);
        self.persist_meta();
        self.progress.retention.dashboard(Utc::now())
    }

    pub fn get_retention_dashboard(&mut self) -> RetentionDashboard {
        if !self.progress.completed_lessons.is_empty() {
            if let Ok(all_lessons) = self.catalog.all_lessons() {
                let added = self.progress.retention.sync_completed_lessons(
                    &self.progress.completed_lessons,
                    &all_lessons,
                    Utc::now(),
                );
                if added > 0 {
                    self.persist_meta();
                }
            }
        }
        self.progress.retention.dashboard(Utc::now())
    }

    pub fn get_adaptive_profile(&mut self) -> AdaptiveProfile {
        let tracks = self.catalog.tracks().unwrap_or_default();
        let scenarios = self.catalog.scenarios().unwrap_or_default();
        let troubleshooting = self.catalog.troubleshooting_scenarios().unwrap_or_default();
        build_adaptive_profile(
            &self.progress,
            &tracks,
            &scenarios,
            &troubleshooting,
            Utc::now(),
        )
    }

    pub fn get_skill_tree(&mut self) -> SkillTreeSnapshot {
        evaluate_skill_tree(&self.progress, &mut self.catalog)
    }

    pub fn progress_report(&mut self) -> ProgressReport {
        let tracks = self.catalog.tracks().unwrap_or_default();
        let scenarios = self.catalog.scenarios().unwrap_or_default();
        let troubleshooting = self.catalog.troubleshooting_scenarios().unwrap_or_default();
        let total_lessons = self.catalog.all_lessons().map(|l| l.len()).unwrap_or(30);
        let total_scenarios = scenarios.len();
        let adaptive_profile = build_adaptive_profile(
            &self.progress,
            &tracks,
            &scenarios,
            &troubleshooting,
            Utc::now(),
        );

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
                hints_used: s.hints_used,
                exercises_passed: s.exercises_passed,
                challenges_passed: s.challenges_passed,
                accuracy_pct: s.accuracy_pct(),
                skill_level: s.skill_level(),
            })
            .collect();
        mastery.sort_by_key(|a| std::cmp::Reverse(a.executions));

        let weak_commands: Vec<MasteryRow> = mastery
            .iter()
            .filter(|r| r.needs_practice)
            .cloned()
            .collect();

        let track_progress: Vec<TrackProgressRow> = tracks
            .iter()
            .map(|t| {
                let done_l = t
                    .lesson_summaries
                    .iter()
                    .filter(|l| self.progress.completed_lessons.contains(&l.id))
                    .count();
                let total_l = t.lesson_summaries.len();
                let done_c = t
                    .challenge_ids
                    .iter()
                    .filter(|cid| self.progress.completed_challenges.contains(*cid))
                    .count();
                let total_c = t.challenge_ids.len();
                let denom = (total_l + total_c).max(1);
                let pct = (((done_l + done_c) * 100) / denom) as u32;
                TrackProgressRow {
                    id: t.id.clone(),
                    order: t.order,
                    title: t.title.clone(),
                    difficulty: t.difficulty.clone(),
                    completed_lessons: done_l,
                    total_lessons: total_l,
                    completed_challenges: done_c,
                    total_challenges: total_c,
                    pct,
                }
            })
            .collect();

        let mut challenge_history = self.progress.challenge_history.clone();
        challenge_history.reverse();
        let recommendations = self.progress.generate_recommendations(&tracks, &scenarios);
        let overall_proficiency_pct = self
            .progress
            .overall_proficiency_pct(total_lessons, total_scenarios);
        let avg_challenge_duration_secs = self.progress.avg_challenge_duration_secs();

        ProgressReport {
            summary: self.progress.summary(),
            overall_proficiency_pct,
            total_lessons,
            total_scenarios,
            avg_challenge_duration_secs,
            total_hints_used: self.progress.total_hints_used,
            daily_log: self.progress.daily_log.clone(),
            completed_lessons: self.progress.completed_lessons.iter().cloned().collect(),
            completed_exercises: self.progress.completed_exercises.iter().cloned().collect(),
            completed_challenges: self.progress.completed_challenges.iter().cloned().collect(),
            passed_assessments: self.progress.passed_assessments.iter().cloned().collect(),
            challenge_history,
            track_progress,
            recommendations,
            weak_commands,
            mastery,
            unlocked_achievements: self.progress.achievements.clone(),
            all_achievements: achievement_catalog().to_vec(),
            titles: self.progress.all_titles(),
            distros_visited: self.progress.distros_visited.iter().cloned().collect(),
            retention: self.get_retention_dashboard(),
            adaptive_profile,
        }
    }

    pub fn set_user_title(&mut self, title: Option<&str>) -> Result<ProgressSummary, String> {
        self.progress.select_title(title)?;
        self.persist_meta();
        Ok(self.progress.summary())
    }

    // --- Bash Scripting Playground API (strictly simulated inside shared_vfs) ---

    pub fn list_playground_scripts(&mut self, tab_id: &str) -> Result<Vec<String>, String> {
        let user = self.tab_user(tab_id)?;
        let home = self
            .tabs
            .get(tab_id)
            .ok_or_else(|| format!("Tab '{}' not found", tab_id))?
            .home();
        let scripts_dir = format!("{}/scripts", home.trim_end_matches('/'));
        if !self.shared_vfs.exists("/", &scripts_dir)
            && self
                .shared_vfs
                .mkdir_all("/", &scripts_dir, Mode::new(0o755), &user)
                .is_ok()
        {
            self.vfs_revision += 1;
            self.persist_shared_env();
        }

        let mut paths = Vec::new();
        for dir in [&scripts_dir, &home] {
            if let Ok(entries) = self.shared_vfs.list_dir("/", dir, &user) {
                for de in entries {
                    if !de.kind.is_dir() && de.name.ends_with(".sh") {
                        paths.push(format!("{}/{}", dir.trim_end_matches('/'), de.name));
                    }
                }
            }
        }
        paths.sort();
        paths.dedup();
        Ok(paths)
    }

    pub fn save_playground_script(
        &mut self,
        tab_id: &str,
        path: &str,
        content: &str,
    ) -> Result<VfsMutationResult, String> {
        let user = self.tab_user(tab_id)?;
        let abs = self.resolve_explorer_path(tab_id, path)?;
        let (parent, _) = split_parent_name(&abs);
        if !parent.is_empty() && parent != "/" && !self.shared_vfs.exists("/", &parent) {
            self.shared_vfs
                .mkdir_all("/", &parent, Mode::new(0o755), &user)
                .map_err(|e| e.to_string())?;
        }
        self.shared_vfs
            .write_file("/", &abs, content.as_bytes(), &user)
            .map_err(|e| e.to_string())?;
        let _ = self.shared_vfs.chmod("/", &abs, "755", false, &user);
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(VfsMutationResult {
            path: abs,
            revision: self.vfs_revision,
        })
    }

    pub fn run_playground_script(
        &mut self,
        tab_id: &str,
        script: &str,
        args: Vec<String>,
        trace: bool,
    ) -> Result<PlaygroundRunResponse, String> {
        let res = self.with_live_session(tab_id, |session| {
            session.execute_script_traced(script, args, trace)
        })?;
        self.ensure_valid_tab_cwds(None, None);
        let unlocked_achievements = self.progress.record_script_run();
        self.vfs_revision += 1;
        self.persist_shared_env();
        self.persist_meta();
        Ok(PlaygroundRunResponse {
            stdout: res.stdout,
            stderr: res.stderr,
            exit_code: res.exit_code,
            duration_ms: res.duration_ms,
            trace: res.trace,
            final_variables: res.final_variables,
            unlocked_achievements,
            progress: self.progress.summary(),
            vfs_revision: self.vfs_revision,
        })
    }

    // --- Snapshots & Restore API (strictly isolated under data_dir/snapshots/<distro>/) ---

    pub fn list_snapshots(&self) -> Vec<SnapshotMeta> {
        let dir = self.snapshots_dir(self.settings.active_distro);
        let Ok(rd) = fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut metas = Vec::new();
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Some(snap) = load_json::<EnvironmentSnapshot>(&path) {
                metas.push(snap.meta);
            }
        }
        metas.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| b.id.cmp(&a.id))
        });
        metas
    }

    pub fn create_snapshot(
        &mut self,
        tab_id: &str,
        name: &str,
        description: &str,
        automatic: bool,
        trigger_command: Option<String>,
    ) -> Result<SnapshotMeta, String> {
        let distro = self.settings.active_distro;
        let dir = self.snapshots_dir(distro);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

        let now = now_unix_secs();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let prefix = if automatic { "auto" } else { "snap" };
        let id = format!("{}-{}-{:08x}", prefix, now, nanos);
        let clean_name = if name.trim().is_empty() {
            format!("Snapshot {}", now)
        } else {
            name.trim().chars().take(80).collect()
        };
        let clean_desc: String = description.trim().chars().take(240).collect();

        let (tab_cwd, tab_env) = self
            .tabs
            .get(tab_id)
            .map(|s| (s.cwd.clone(), s.env.clone()))
            .unwrap_or_else(|| {
                let p = get_profile(distro);
                (p.home_dir(&p.default_user), BTreeMap::new())
            });

        let meta_placeholder = SnapshotMeta {
            id: id.clone(),
            name: clean_name,
            description: clean_desc,
            distro,
            created_at: now,
            automatic,
            trigger_command,
            vfs_nodes: self.shared_vfs.node_count(),
            installed_packages: self.shared_packages.installed.len(),
            size_bytes: 0,
        };
        let mut snap = EnvironmentSnapshot {
            meta: meta_placeholder,
            vfs: self.shared_vfs.clone(),
            packages: self.shared_packages.clone(),
            services: self.shared_services.clone(),
            processes: self.shared_processes.clone(),
            network: self.shared_network.clone(),
            docker: self.shared_docker.clone(),
            ssh: self.shared_ssh.clone(),
            git: self.shared_git.clone(),
            tab_cwd,
            tab_env,
        };

        let raw_initial = serde_json::to_vec(&snap).map_err(|e| e.to_string())?;
        snap.meta.size_bytes = raw_initial.len() as u64;
        let payload = serde_json::to_vec(&snap).map_err(|e| e.to_string())?;
        let target = dir.join(format!("{}.json", id));
        let tmp = dir.join(format!("{}.json.tmp", id));
        fs::write(&tmp, &payload).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &target).map_err(|e| e.to_string())?;

        // Prune excess automatic snapshots to keep local disk usage tidy
        if automatic {
            let mut autos: Vec<SnapshotMeta> = self
                .list_snapshots()
                .into_iter()
                .filter(|m| m.automatic)
                .collect();
            if autos.len() > MAX_AUTO_SNAPSHOTS {
                autos.sort_by(|a, b| {
                    a.created_at
                        .cmp(&b.created_at)
                        .then_with(|| a.id.cmp(&b.id))
                });
                for old in autos.iter().take(autos.len() - MAX_AUTO_SNAPSHOTS) {
                    let _ = fs::remove_file(dir.join(format!("{}.json", old.id)));
                }
            }
        }

        Ok(snap.meta)
    }

    pub fn restore_snapshot(
        &mut self,
        tab_id: &str,
        snapshot_id: &str,
    ) -> Result<BootstrapState, String> {
        if !is_valid_snapshot_id(snapshot_id) {
            return Err(format!("Invalid snapshot id '{}'", snapshot_id));
        }
        let path = self
            .snapshots_dir(self.settings.active_distro)
            .join(format!("{}.json", snapshot_id));
        let raw = fs::read(&path).map_err(|_| format!("Snapshot '{}' not found", snapshot_id))?;
        let snap: EnvironmentSnapshot = serde_json::from_slice(&raw)
            .map_err(|e| format!("Failed reading snapshot '{}': {}", snapshot_id, e))?;

        self.shared_vfs = snap.vfs;
        self.shared_packages = snap.packages;
        self.shared_services = snap.services;
        self.shared_processes = snap.processes;
        self.shared_network = snap.network;
        self.shared_docker = snap.docker;
        self.shared_ssh = snap.ssh;
        self.shared_git = snap.git;
        if let Some(session) = self.tabs.get_mut(tab_id) {
            if !snap.tab_cwd.is_empty() && self.shared_vfs.is_dir("/", &snap.tab_cwd) {
                session.cwd = snap.tab_cwd.clone();
                session.prev_cwd = snap.tab_cwd;
            }
            if !snap.tab_env.is_empty() {
                session.env = snap.tab_env;
            }
        }
        self.ensure_valid_tab_cwds(None, None);
        self.vfs_revision += 1;
        self.persist_shared_env();
        self.persist_session_layout();
        self.get_bootstrap_state()
    }

    pub fn delete_snapshot(&self, snapshot_id: &str) -> Result<Vec<SnapshotMeta>, String> {
        if !is_valid_snapshot_id(snapshot_id) {
            return Err(format!("Invalid snapshot id '{}'", snapshot_id));
        }
        let path = self
            .snapshots_dir(self.settings.active_distro)
            .join(format!("{}.json", snapshot_id));
        if !path.exists() {
            return Err(format!("Snapshot '{}' not found", snapshot_id));
        }
        fs::remove_file(&path).map_err(|e| e.to_string())?;
        Ok(self.list_snapshots())
    }

    // --- Custom Challenge Creator API (persisted in data_dir/custom_challenges.json) ---

    pub fn save_custom_challenge(
        &mut self,
        mut challenge: ChallengeScenario,
    ) -> Result<Vec<ChallengeScenario>, String> {
        let raw_id = challenge.id.trim().to_ascii_lowercase();
        let slug: String = if raw_id.is_empty() {
            challenge
                .title
                .to_ascii_lowercase()
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '-'
                    }
                })
                .collect::<String>()
                .trim_matches('-')
                .to_string()
        } else {
            raw_id
        };
        let normalized_id = if slug.starts_with("custom-") {
            slug
        } else if slug.is_empty() {
            format!("custom-{}", now_unix_secs())
        } else {
            format!("custom-{}", slug)
        };
        challenge.id = normalized_id;
        if challenge.track_id.trim().is_empty() {
            challenge.track_id = "custom".into();
        }
        if challenge.number == 0 {
            challenge.number = (self.custom_challenges.len() + 1) as u8;
        }
        validate_custom_challenge(&challenge)?;

        if let Some(existing) = self
            .custom_challenges
            .iter_mut()
            .find(|c| c.id == challenge.id)
        {
            *existing = challenge;
        } else {
            self.custom_challenges.push(challenge);
        }
        save_json(&self.custom_challenges_path(), &self.custom_challenges);
        Ok(self.custom_challenges.clone())
    }

    pub fn delete_custom_challenge(&mut self, id: &str) -> Result<Vec<ChallengeScenario>, String> {
        let before = self.custom_challenges.len();
        self.custom_challenges.retain(|c| c.id != id);
        if self.custom_challenges.len() == before {
            return Err(format!("Custom challenge '{}' not found", id));
        }
        save_json(&self.custom_challenges_path(), &self.custom_challenges);
        Ok(self.custom_challenges.clone())
    }

    pub fn export_custom_challenge(&self, id: &str) -> Result<String, String> {
        let challenge = self
            .custom_challenges
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .ok_or_else(|| format!("Custom challenge '{}' not found", id))?;
        let wrapped = CustomChallengeExport {
            format_version: CUSTOM_CHALLENGE_FORMAT_VERSION.to_string(),
            challenge,
        };
        serde_json::to_string_pretty(&wrapped).map_err(|e| e.to_string())
    }

    pub fn import_custom_challenge(&mut self, raw_json: &str) -> Result<ChallengeScenario, String> {
        let challenge = if let Ok(wrapped) = serde_json::from_str::<CustomChallengeExport>(raw_json)
        {
            let major = wrapped
                .format_version
                .trim()
                .split('.')
                .next()
                .unwrap_or("");
            if major != "1" {
                return Err(format!(
                    "Unsupported custom challenge format_version '{}' (expected 1.x)",
                    wrapped.format_version
                ));
            }
            wrapped.challenge
        } else {
            serde_json::from_str::<ChallengeScenario>(raw_json)
                .map_err(|e| format!("Invalid custom challenge JSON: {}", e))?
        };
        let expected_id = if challenge.id.trim().starts_with("custom-") {
            challenge.id.trim().to_ascii_lowercase()
        } else {
            format!("custom-{}", challenge.id.trim().to_ascii_lowercase())
        };
        let saved_list = self.save_custom_challenge(challenge)?;
        saved_list
            .into_iter()
            .find(|c| c.id == expected_id)
            .or_else(|| self.custom_challenges.last().cloned())
            .ok_or_else(|| "Failed to save imported custom challenge".into())
    }

    // --- Sandboxed Plugin Architecture API (Plugin API v1.0) ---

    pub fn list_plugins(&self) -> Vec<InstalledPlugin> {
        self.plugins.clone()
    }

    pub fn install_plugin(&mut self, raw_json: &str) -> Result<Vec<InstalledPlugin>, String> {
        let manifest: PluginManifest =
            serde_json::from_str(raw_json).map_err(|e| format!("Invalid plugin JSON: {}", e))?;
        validate_plugin_manifest(&manifest, APP_VERSION)?;

        // Check command collisions against already-enabled other plugins
        for existing in &self.plugins {
            if !existing.enabled || existing.manifest.id == manifest.id {
                continue;
            }
            for cmd in &manifest.commands {
                if existing
                    .manifest
                    .commands
                    .iter()
                    .any(|c| c.name == cmd.name)
                {
                    return Err(format!(
                        "Plugin command '{}' collides with enabled plugin '{}'.",
                        cmd.name, existing.manifest.id
                    ));
                }
            }
        }

        let (compatible, compatibility_note) = check_plugin_compatibility(&manifest, APP_VERSION);
        let entry = InstalledPlugin {
            manifest,
            enabled: true,
            built_in_sample: false,
            compatible,
            compatibility_note,
        };
        if let Some(slot) = self
            .plugins
            .iter_mut()
            .find(|p| p.manifest.id == entry.manifest.id)
        {
            *slot = entry;
        } else {
            self.plugins.push(entry);
        }
        save_json(&self.plugins_path(), &self.plugins);
        self.sync_plugin_commands();
        Ok(self.plugins.clone())
    }

    pub fn toggle_plugin(
        &mut self,
        plugin_id: &str,
        enabled: bool,
    ) -> Result<Vec<InstalledPlugin>, String> {
        let idx = self
            .plugins
            .iter()
            .position(|p| p.manifest.id == plugin_id)
            .ok_or_else(|| format!("Plugin '{}' not found", plugin_id))?;

        if enabled {
            let candidate = self.plugins[idx].manifest.clone();
            validate_plugin_manifest(&candidate, APP_VERSION)?;
            for (i, other) in self.plugins.iter().enumerate() {
                if i == idx || !other.enabled {
                    continue;
                }
                for cmd in &candidate.commands {
                    if other.manifest.commands.iter().any(|c| c.name == cmd.name) {
                        return Err(format!(
                            "Cannot enable '{}': command '{}' collides with enabled plugin '{}'.",
                            plugin_id, cmd.name, other.manifest.id
                        ));
                    }
                }
            }
        }

        self.plugins[idx].enabled = enabled;
        save_json(&self.plugins_path(), &self.plugins);
        self.sync_plugin_commands();
        Ok(self.plugins.clone())
    }

    pub fn uninstall_plugin(&mut self, plugin_id: &str) -> Result<Vec<InstalledPlugin>, String> {
        let before = self.plugins.len();
        self.plugins.retain(|p| p.manifest.id != plugin_id);
        if self.plugins.len() == before {
            return Err(format!("Plugin '{}' not found", plugin_id));
        }
        save_json(&self.plugins_path(), &self.plugins);
        self.sync_plugin_commands();
        Ok(self.plugins.clone())
    }

    pub fn update_settings(&mut self, mut settings: AppSettings) -> AppSettings {
        settings.ghost_opacity = settings.ghost_opacity.clamp(0.15, 0.85);
        settings.sound_volume = settings.sound_volume.clamp(0.0, 1.0);
        settings.font_size = settings.font_size.clamp(11, 22);
        settings.line_height = settings.line_height.clamp(1.2, 2.0);
        settings.immersive_shortcut = normalize_immersive_shortcut(&settings.immersive_shortcut);
        self.progress.daily_xp_goal = settings.daily_xp_goal;
        self.settings = settings;
        self.persist_meta();
        self.settings.clone()
    }

    pub fn export_progress_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(&self.progress).map_err(|e| e.to_string())
    }

    pub fn import_progress_json(&mut self, raw: &str) -> Result<ProgressSummary, String> {
        let mut imported: UserProgress =
            serde_json::from_str(raw).map_err(|e| format!("Invalid progress JSON: {}", e))?;
        if !imported.completed_lessons.is_empty() {
            if let Ok(all_lessons) = self.catalog.all_lessons() {
                imported.retention.sync_completed_lessons(
                    &imported.completed_lessons,
                    &all_lessons,
                    Utc::now(),
                );
            }
        }
        self.progress = imported;
        self.persist_meta();
        Ok(self.progress.summary())
    }

    pub async fn check_for_updates(&mut self) -> UpdateCheckResponse {
        let client = match GitHubUpdateClient::from_config(APP_VERSION, &self.updater_config) {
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
        let client = GitHubUpdateClient::from_config(APP_VERSION, &self.updater_config)
            .map_err(|e| e.to_string())?;
        let log_path = self.data_dir.join("update-install.log");
        apply_incremental_update_with_log(
            &client,
            &self.install_dir,
            &log_path,
            &plan,
            &fetched.manifest,
        )
        .await
        .map_err(|e| e.to_string())
    }

    // --- System Monitor API (Phase 6 — deterministic telemetry over shared simulation state) ---

    pub fn get_system_monitor(&self, tab_id: &str) -> Result<SystemMonitorSnapshot, String> {
        let session = self
            .tabs
            .get(tab_id)
            .ok_or_else(|| format!("Tab '{}' not found", tab_id))?;
        let hostname = session.profile.hostname.clone();
        let active_user = session.user.username.clone();
        let is_root = session.user.is_root();

        let mut processes = self.shared_processes.processes.clone();
        processes.sort_by(|a, b| {
            b.cpu
                .partial_cmp(&a.cpu)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.pid.cmp(&b.pid))
        });

        let cpu_total_pct = processes.iter().map(|p| p.cpu).sum::<f32>().min(100.0);
        let cpu_user_pct = (cpu_total_pct * 0.78).min(100.0);
        let cpu_sys_pct = (cpu_total_pct - cpu_user_pct).max(0.0);
        let cpu_idle_pct = (100.0 - cpu_total_pct).max(0.0);

        let running_count = processes.iter().filter(|p| p.stat.starts_with('R')).count();
        let base_load = (cpu_total_pct / 25.0) + (running_count as f32 * 0.12);
        let load_avg = [
            ((base_load * 100.0).round() / 100.0),
            (((base_load * 0.85 + 0.08) * 100.0).round() / 100.0),
            (((base_load * 0.70 + 0.11) * 100.0).round() / 100.0),
        ];

        let mem_total_mb = 8000.0_f32;
        let proc_rss_mb: f32 = processes.iter().map(|p| p.rss_kb as f32 / 1024.0).sum();
        let mem_used_mb = (proc_rss_mb + 1280.0).min(mem_total_mb);
        let mem_cached_mb = 1332.0_f32.min((mem_total_mb - mem_used_mb).max(0.0));
        let mem_free_mb = (mem_total_mb - mem_used_mb - mem_cached_mb).max(0.0);
        let swap_total_mb = 2048.0_f32;
        let swap_used_mb = if mem_used_mb > 6400.0 {
            (mem_used_mb - 6400.0).min(swap_total_mb)
        } else {
            0.0
        };

        let raw_vfs_used = self.shared_vfs.disk_usage("/", "/").unwrap_or(0);
        let (disk_total_bytes, disk_used_bytes, disk_has_quota) =
            if let Some(cap) = self.shared_vfs.max_bytes() {
                (cap, raw_vfs_used.min(cap), true)
            } else {
                let total = 50_331_648_u64 * 1024;
                let used = raw_vfs_used.saturating_add(4_200_000 * 1024).min(total);
                (total, used, false)
            };
        let disk_avail_bytes = disk_total_bytes.saturating_sub(disk_used_bytes);
        let disk_used_pct = if disk_total_bytes == 0 {
            100.0
        } else {
            ((disk_used_bytes as f64 / disk_total_bytes as f64) * 100.0).min(100.0) as f32
        };

        let active_services = self
            .shared_services
            .units
            .values()
            .filter(|u| u.active)
            .count();
        let failed_services = self
            .shared_services
            .units
            .values()
            .filter(|u| u.failed)
            .count();
        let total_services = self.shared_services.units.len();

        let uptime_secs = ((now_unix_secs() - self.shared_vfs.created_at).max(60) as u64) + 5220;

        Ok(SystemMonitorSnapshot {
            hostname,
            active_user,
            is_root,
            uptime_secs,
            cpu_total_pct,
            cpu_user_pct,
            cpu_sys_pct,
            cpu_idle_pct,
            load_avg,
            mem_total_mb,
            mem_used_mb,
            mem_cached_mb,
            mem_free_mb,
            swap_total_mb,
            swap_used_mb,
            disk_total_bytes,
            disk_used_bytes,
            disk_avail_bytes,
            disk_used_pct,
            disk_has_quota,
            active_services,
            failed_services,
            total_services,
            net_stats: self.shared_processes.net_stats.clone(),
            processes,
            vfs_revision: self.vfs_revision,
        })
    }

    pub fn monitor_kill_process(
        &mut self,
        tab_id: &str,
        pid: u32,
        signal: &str,
    ) -> Result<SystemMonitorSnapshot, String> {
        let sig_norm = match signal.to_ascii_uppercase().as_str() {
            "SIGKILL" | "KILL" | "9" => "SIGKILL",
            "SIGHUP" | "HUP" | "1" => "SIGHUP",
            _ => "SIGTERM",
        };
        let (exit_code, stderr) = self.with_live_session(tab_id, |session| {
            let arg = if sig_norm == "SIGKILL" { "-9" } else { "-15" };
            let out = nexshell_shell::commands::proc::cmd_kill(
                session,
                &[arg.to_string(), pid.to_string()],
            );
            (out.exit_code, out.stderr)
        })?;
        if exit_code != 0 {
            return Err(stderr.trim().to_string());
        }
        self.persist_shared_env();
        self.get_system_monitor(tab_id)
    }

    pub fn monitor_renice_process(
        &mut self,
        tab_id: &str,
        pid: u32,
        nice: i8,
    ) -> Result<SystemMonitorSnapshot, String> {
        let (caller, is_root) = {
            let session = self
                .tabs
                .get(tab_id)
                .ok_or_else(|| format!("Tab '{}' not found", tab_id))?;
            (session.user.username.clone(), session.user.is_root())
        };
        self.shared_processes
            .renice_pid(pid, nice, &caller, is_root)?;
        self.persist_shared_env();
        self.get_system_monitor(tab_id)
    }

    pub fn monitor_spawn_workload(
        &mut self,
        tab_id: &str,
        kind: &str,
    ) -> Result<SystemMonitorSnapshot, String> {
        let (caller, hostname) = {
            let session = self
                .tabs
                .get(tab_id)
                .ok_or_else(|| format!("Tab '{}' not found", tab_id))?;
            (
                session.user.username.clone(),
                session.profile.hostname.clone(),
            )
        };
        match kind {
            "cpu" => {
                let pid = self.shared_processes.spawn_detailed(
                    &caller,
                    "stress --cpu 1 --timeout 60s",
                    1102,
                    38.5,
                    1.1,
                    88_000,
                    0,
                    "pts/0",
                    "R",
                    None,
                );
                self.shared_services.log(
                    &hostname,
                    "systemd-journald.service",
                    "info",
                    &format!("Started simulated CPU workload (PID {}).", pid),
                );
            }
            "mem" => {
                let pid = self.shared_processes.spawn_detailed(
                    &caller,
                    "python3 /opt/apps/mem_cache.py",
                    1102,
                    6.4,
                    6.2,
                    512_000,
                    0,
                    "pts/0",
                    "S",
                    None,
                );
                self.shared_services.log(
                    &hostname,
                    "systemd-journald.service",
                    "info",
                    &format!("Started simulated memory worker (PID {}).", pid),
                );
            }
            "io" => {
                let payload = vec![b'X'; 512 * 1024];
                let user = self
                    .tabs
                    .get(tab_id)
                    .map(|s| s.user.clone())
                    .unwrap_or_else(|| UserContext::regular(&caller, 1000, 1000, &[]));
                let target = format!("/tmp/nexshell_io_bench_{}.dat", self.vfs_revision);
                self.shared_vfs
                    .write_file("/", &target, &payload, &user)
                    .map_err(|e| format!("{}", e))?;
                self.vfs_revision += 1;
                self.shared_services.log(
                    &hostname,
                    "systemd-journald.service",
                    "info",
                    &format!("Wrote 512 KiB simulated I/O file {}", target),
                );
            }
            "net" => {
                self.with_live_session(tab_id, |session| {
                    session.execute("ping -c 3 web-prod.local");
                })?;
            }
            other => return Err(format!("Unknown workload kind '{}'", other)),
        }
        self.persist_shared_env();
        self.get_system_monitor(tab_id)
    }

    // --- Software Center API (Phase 8 — shared PackageDatabase + transitive resolver) ---

    fn build_software_snapshot(
        &self,
        tab_id: &str,
        last_message: Option<String>,
    ) -> Result<SoftwareCatalogSnapshot, String> {
        let profile = self
            .tabs
            .get(tab_id)
            .map(|s| s.profile.clone())
            .unwrap_or_else(|| get_profile(self.shared_packages.distro));

        let mut packages: Vec<SoftwarePackageEntry> = self
            .shared_packages
            .available
            .values()
            .map(|spec| {
                let installed_version = self.shared_packages.installed.get(&spec.name).cloned();
                let installed = installed_version.is_some();
                let available_update = if installed {
                    spec.available_update
                        .as_ref()
                        .filter(|cand| installed_version.as_deref() != Some(cand.as_str()))
                        .cloned()
                } else {
                    None
                };
                let reverse_dependents = if installed {
                    self.shared_packages.reverse_dependents(&spec.name)
                } else {
                    Vec::new()
                };
                SoftwarePackageEntry {
                    name: spec.name.clone(),
                    version: spec.version.clone(),
                    installed_version,
                    installed,
                    available_update,
                    essential: spec.essential,
                    aur: spec.aur,
                    size_kb: spec.size_kb,
                    section: spec.section.clone(),
                    description: spec.description.clone(),
                    dependencies: spec.dependencies.clone(),
                    reverse_dependents,
                }
            })
            .collect();
        packages.sort_by(|a, b| a.name.cmp(&b.name));

        let total_available = packages.len();
        let total_installed = packages.iter().filter(|p| p.installed).count();
        let total_updates = packages
            .iter()
            .filter(|p| p.available_update.is_some())
            .count();

        Ok(SoftwareCatalogSnapshot {
            distro: self.shared_packages.distro,
            distro_name: profile.name,
            package_manager: profile.package_manager,
            last_updated: self.shared_packages.last_updated.clone(),
            total_available,
            total_installed,
            total_updates,
            packages,
            vfs_revision: self.vfs_revision,
            last_message,
        })
    }

    pub fn get_software_catalog(&self, tab_id: &str) -> Result<SoftwareCatalogSnapshot, String> {
        self.build_software_snapshot(tab_id, None)
    }

    pub fn software_preview_install(
        &self,
        package: &str,
    ) -> Result<nexshell_distro::InstallPlan, String> {
        self.shared_packages.resolve_install_plan(package)
    }

    pub fn software_install(
        &mut self,
        tab_id: &str,
        package: &str,
    ) -> Result<SoftwareCatalogSnapshot, String> {
        let pkg_name = package.trim().to_string();
        let (plan, aur_pkg, hostname) = self.with_live_session(tab_id, |session| {
            let is_aur = session
                .packages
                .available
                .get(&pkg_name)
                .is_some_and(|s| s.aur);
            let plan = session.packages.install_with_deps(&pkg_name)?;
            for name in &plan.to_install {
                if let Some(spec) = session.packages.available.get(name).cloned() {
                    let _ = session.vfs.write_file_as(
                        &format!("/usr/bin/{}", spec.name),
                        format!(
                            "#!/bin/sh\n# Installed by NexShell Software Center: {}\n",
                            spec.description
                        )
                        .as_bytes(),
                        Mode::new(0o755),
                        "root",
                        "root",
                        0,
                        0,
                    );
                    let _ = session.vfs.write_file_as(
                        &format!("/usr/share/doc/{}/README", spec.name),
                        format!(
                            "Package: {}\nDescription: {}\nSimulated inside NexShell.\n",
                            spec.name, spec.description
                        )
                        .as_bytes(),
                        Mode::new(0o644),
                        "root",
                        "root",
                        0,
                        0,
                    );
                }
            }
            Ok::<_, String>((plan, is_aur, session.profile.hostname.clone()))
        })??;

        let msg = if plan.to_install.is_empty() {
            format!("{} is already installed.", pkg_name)
        } else if aur_pkg {
            format!(
                "Installed {} via simulated AUR helper ({} package(s)).",
                plan.to_install.join(", "),
                plan.to_install.len()
            )
        } else {
            format!(
                "Installed {} ({} package(s), {} KB).",
                plan.to_install.join(", "),
                plan.to_install.len(),
                plan.total_download_kb
            )
        };
        if !plan.to_install.is_empty() {
            self.vfs_revision += 1;
            self.progress.record_package_operation();
            self.shared_services
                .log(&hostname, "systemd-journald.service", "info", &msg);
            self.persist_shared_env();
            self.persist_meta();
        }
        self.build_software_snapshot(tab_id, Some(msg))
    }

    pub fn software_remove(
        &mut self,
        tab_id: &str,
        package: &str,
        force: bool,
    ) -> Result<SoftwareCatalogSnapshot, String> {
        let pkg_name = package.trim().to_string();
        let (ver, hostname) = self.with_live_session(tab_id, |session| {
            let ver = session.packages.remove_safe(&pkg_name, force)?;
            let root = UserContext::root();
            let _ = session
                .vfs
                .remove_file("/", &format!("/usr/bin/{}", pkg_name), &root);
            Ok::<_, String>((ver, session.profile.hostname.clone()))
        })??;

        let msg = format!("Removed {} ({}).", pkg_name, ver);
        self.vfs_revision += 1;
        self.shared_services
            .log(&hostname, "systemd-journald.service", "info", &msg);
        self.persist_shared_env();
        self.build_software_snapshot(tab_id, Some(msg))
    }

    pub fn software_update(
        &mut self,
        tab_id: &str,
        package: Option<&str>,
    ) -> Result<SoftwareCatalogSnapshot, String> {
        let target_owned = package.map(|s| s.trim().to_string());
        let (upgraded, hostname) = self.with_live_session(tab_id, |session| {
            let upgraded = session.packages.upgrade_packages(target_owned.as_deref());
            if !upgraded.is_empty() {
                session.packages.last_updated = Some(Utc::now().to_rfc3339());
            }
            (upgraded, session.profile.hostname.clone())
        })?;

        let msg = if upgraded.is_empty() {
            "All selected packages are already up to date.".to_string()
        } else {
            let summary = upgraded
                .iter()
                .map(|u| format!("{} {}→{}", u.name, u.installed_version, u.candidate_version))
                .collect::<Vec<_>>()
                .join(", ");
            format!("Updated {} package(s): {}.", upgraded.len(), summary)
        };
        if !upgraded.is_empty() {
            self.vfs_revision += 1;
            self.progress.record_package_operation();
            self.shared_services
                .log(&hostname, "systemd-journald.service", "info", &msg);
            self.persist_shared_env();
            self.persist_meta();
        }
        self.build_software_snapshot(tab_id, Some(msg))
    }
}

fn is_valid_snapshot_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Detects potentially destructive simulated commands so an automatic rollback snapshot is saved beforehand.
fn is_dangerous_command(cmd: &str) -> Option<&'static str> {
    let trimmed = cmd.trim();
    if trimmed.contains("> /etc/") || trimmed.contains(">/etc/") || trimmed.contains(">> /etc/") {
        return Some("redirect to /etc");
    }
    for segment in trimmed.split([';', '|', '&']) {
        let mut toks = segment.split_whitespace();
        let Some(first) = toks.next() else { continue };
        let prog = if first == "sudo" {
            match toks.next() {
                Some(p) => p,
                None => continue,
            }
        } else {
            first
        };
        let rest: Vec<&str> = toks.collect();
        match prog {
            "rm" => {
                if rest.iter().any(|t| {
                    *t == "--recursive"
                        || (t.starts_with('-')
                            && !t.starts_with("--")
                            && (t.contains('r') || t.contains('R')))
                }) {
                    return Some("rm -r");
                }
            }
            "chmod" => {
                if rest.iter().any(|t| *t == "-R" || *t == "--recursive") {
                    return Some("chmod -R");
                }
            }
            "chown" | "chgrp" if rest.iter().any(|t| *t == "-R" || *t == "--recursive") => {
                return Some("recursive ownership change");
            }
            _ => {}
        }
    }
    None
}

fn plugin_cmd_to_doc(pcmd: &RegisteredPluginCommand) -> CommandDoc {
    let perms: Vec<&str> = pcmd.permissions.iter().map(|p| p.as_str()).collect();
    CommandDoc {
        name: pcmd.spec.name.clone(),
        aliases: Vec::new(),
        category: "Plugin".into(),
        status: CommandStatus::Simulated,
        status_note: format!(
            "Sandboxed plugin command ({} v{}) · Permissions: {}",
            pcmd.plugin_name,
            pcmd.plugin_version,
            if perms.is_empty() {
                "none".into()
            } else {
                perms.join(", ")
            }
        ),
        summary: pcmd.spec.summary.clone(),
        syntax: pcmd.spec.syntax.clone(),
        args: pcmd
            .spec
            .args
            .iter()
            .map(|a| nexshell_academy::command_db::ArgDoc {
                name: a.name.clone(),
                description: a.description.clone(),
            })
            .collect(),
        flags: pcmd
            .spec
            .flags
            .iter()
            .map(|f| nexshell_academy::FlagDoc {
                flag: f.flag.clone(),
                description: f.description.clone(),
            })
            .collect(),
        examples: pcmd.spec.examples.clone(),
        distros: vec!["all".into()],
        related: Vec::new(),
    }
}

fn load_shared_env(
    data_dir: &Path,
    distro: DistroId,
) -> (
    Vfs,
    PackageDatabase,
    ServiceManager,
    ProcessTable,
    NetworkState,
    DockerState,
    SshState,
    GitState,
) {
    let profile = get_profile(distro);
    let vfs = Vfs::load_from_file(&AppState::vfs_path_for(data_dir, distro))
        .unwrap_or_else(|_| build_initial_vfs(&profile));
    let mut packages = load_json::<PackageDatabase>(&AppState::pkg_path_for(data_dir, distro))
        .unwrap_or_else(|| PackageDatabase::for_distro(distro));
    packages.sync_catalog_metadata();
    let services = ServiceManager::default_for(&profile.hostname);
    let processes = ProcessTable::default_for(&profile.default_user, &profile.shell_name);
    let network =
        load_json::<NetworkState>(&AppState::net_path_for(data_dir, distro)).unwrap_or_default();
    let docker =
        load_json::<DockerState>(&AppState::docker_path_for(data_dir, distro)).unwrap_or_default();
    let ssh = load_json::<SshState>(&AppState::ssh_path_for(data_dir, distro)).unwrap_or_default();
    let git = load_json::<GitState>(&AppState::git_path_for(data_dir, distro)).unwrap_or_default();
    (
        vfs, packages, services, processes, network, docker, ssh, git,
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemMonitorSnapshot {
    pub hostname: String,
    pub active_user: String,
    pub is_root: bool,
    pub uptime_secs: u64,
    pub cpu_total_pct: f32,
    pub cpu_user_pct: f32,
    pub cpu_sys_pct: f32,
    pub cpu_idle_pct: f32,
    pub load_avg: [f32; 3],
    pub mem_total_mb: f32,
    pub mem_used_mb: f32,
    pub mem_cached_mb: f32,
    pub mem_free_mb: f32,
    pub swap_total_mb: f32,
    pub swap_used_mb: f32,
    pub disk_total_bytes: u64,
    pub disk_used_bytes: u64,
    pub disk_avail_bytes: u64,
    pub disk_used_pct: f32,
    pub disk_has_quota: bool,
    pub active_services: usize,
    pub failed_services: usize,
    pub total_services: usize,
    pub net_stats: nexshell_shell::runtime::NetStats,
    pub processes: Vec<nexshell_shell::runtime::SimProcess>,
    pub vfs_revision: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftwarePackageEntry {
    pub name: String,
    pub version: String,
    pub installed_version: Option<String>,
    pub installed: bool,
    pub available_update: Option<String>,
    pub essential: bool,
    pub aur: bool,
    pub size_kb: u32,
    pub section: String,
    pub description: String,
    pub dependencies: Vec<String>,
    pub reverse_dependents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftwareCatalogSnapshot {
    pub distro: DistroId,
    pub distro_name: String,
    pub package_manager: String,
    pub last_updated: Option<String>,
    pub total_available: usize,
    pub total_installed: usize,
    pub total_updates: usize,
    pub packages: Vec<SoftwarePackageEntry>,
    pub vfs_revision: u64,
    pub last_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkLabSnapshot {
    pub network: NetworkState,
    pub listening_ports: Vec<(String, u16, String, Option<u32>)>,
    pub net_stats: nexshell_shell::runtime::NetStats,
    pub last_stdout: String,
    pub last_stderr: String,
    pub last_exit_code: i32,
}

impl AppState {
    fn build_network_lab_snapshot(
        &self,
        last_stdout: String,
        last_stderr: String,
        last_exit_code: i32,
    ) -> NetworkLabSnapshot {
        let mut listening_ports = Vec::new();
        for u in self.shared_services.units.values() {
            if u.active {
                if let Some((port, proto)) = &u.listen_port {
                    listening_ports.push((
                        proto.clone(),
                        *port,
                        u.name.trim_end_matches(".service").to_string(),
                        u.main_pid,
                    ));
                }
            }
        }
        listening_ports.sort_by_key(|(_, port, _, _)| *port);
        NetworkLabSnapshot {
            network: self.shared_network.clone(),
            listening_ports,
            net_stats: self.shared_processes.net_stats.clone(),
            last_stdout,
            last_stderr,
            last_exit_code,
        }
    }

    pub fn get_network_lab(&self, tab_id: &str) -> Result<NetworkLabSnapshot, String> {
        if !self.tabs.contains_key(tab_id) {
            return Err(format!("Tab '{}' not found", tab_id));
        }
        Ok(self.build_network_lab_snapshot(String::new(), String::new(), 0))
    }

    pub fn network_lab_run(
        &mut self,
        tab_id: &str,
        command: &str,
    ) -> Result<NetworkLabSnapshot, String> {
        let res = self.with_live_session(tab_id, |session| session.execute(command))?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(self.build_network_lab_snapshot(res.stdout, res.stderr, res.exit_code))
    }

    pub fn network_lab_preset(
        &mut self,
        tab_id: &str,
        preset: &str,
    ) -> Result<NetworkLabSnapshot, String> {
        if !self.tabs.contains_key(tab_id) {
            return Err(format!("Tab '{}' not found", tab_id));
        }
        let msg = match preset {
            "drop_eth0" => {
                if let Some(iface) = self.shared_network.iface_mut("eth0") {
                    iface.state = "DOWN".into();
                    iface.flags = "BROADCAST,MULTICAST".into();
                }
                let root = UserContext::root();
                let _ = self.shared_vfs.write_file(
                    "/",
                    "/sys/class/net/eth0/operstate",
                    b"down\n",
                    &root,
                );
                "Preset applied: eth0 link set DOWN.\n"
            }
            "break_dns" => {
                self.shared_network.dns_servers.clear();
                "Preset applied: DNS nameservers cleared.\n"
            }
            "block_http" => {
                self.shared_network.firewall.enabled = true;
                self.shared_network.add_firewall_rule(
                    "in",
                    "deny",
                    80,
                    "tcp",
                    "Lab fault: block HTTP",
                );
                "Preset applied: UFW denying incoming 80/tcp.\n"
            }
            "wrong_subnet" => {
                if let Some(iface) = self.shared_network.iface_mut("eth0") {
                    iface.ip = Some("192.168.50.2".into());
                    iface.prefix_len = 24;
                    iface.broadcast =
                        nexshell_shell::network_sim::broadcast_for("192.168.50.2", 24);
                }
                self.shared_network.sync_connected_route("eth0");
                "Preset applied: eth0 moved to 192.168.50.2/24 (gateway 10.10.0.1 unreachable).\n"
            }
            "reset" => {
                self.shared_network = NetworkState::default();
                let root = UserContext::root();
                let _ = self.shared_vfs.write_file(
                    "/",
                    "/sys/class/net/eth0/operstate",
                    b"up\n",
                    &root,
                );
                "Network stack reset to default topology.\n"
            }
            other => return Err(format!("Unknown network preset '{}'", other)),
        };
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(self.build_network_lab_snapshot(msg.to_string(), String::new(), 0))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptExerciseVerifyResponse {
    pub passed: bool,
    pub checks: Vec<nexshell_academy::CheckResult>,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub xp_earned: u32,
    pub unlocked_achievements: Vec<UnlockedAchievement>,
    pub progress: ProgressSummary,
    pub vfs_revision: u64,
}

impl AppState {
    pub fn list_script_studio_exercises(&self) -> Vec<nexshell_academy::ScriptStudioExerciseCard> {
        nexshell_academy::script_studio_cards(&self.progress)
    }

    pub fn verify_script_studio_exercise(
        &mut self,
        tab_id: &str,
        exercise_id: &str,
        script: &str,
    ) -> Result<ScriptExerciseVerifyResponse, String> {
        if !self.tabs.contains_key(tab_id) {
            return Err(format!("Tab '{}' not found", tab_id));
        }
        let ex = nexshell_academy::find_script_studio_exercise(exercise_id)
            .ok_or_else(|| format!("Unknown scripting exercise '{}'", exercise_id))?;

        let mut sandbox = ShellSession::new(self.settings.active_distro);
        apply_setup(&mut sandbox, &ex.setup_vfs);
        let run = sandbox.execute_script_traced(script, ex.sample_args.clone(), false);
        let exec = ExecResult {
            stdout: run.stdout.clone(),
            stderr: run.stderr.clone(),
            exit_code: run.exit_code,
            cwd: sandbox.cwd.clone(),
            prompt: String::new(),
            cleared: false,
            duration_ms: run.duration_ms,
            parsed_commands: Vec::new(),
            cwd_changed: false,
            user: sandbox.user.username.clone(),
        };
        let report = verify_checks(&sandbox, &exec, &ex.checks);
        let (xp_earned, unlocked_achievements) = if report.passed {
            let res = self.progress.record_script_exercise_complete(&ex.id, ex.xp);
            self.persist_meta();
            res
        } else {
            (0, Vec::new())
        };
        Ok(ScriptExerciseVerifyResponse {
            passed: report.passed,
            checks: report.checks,
            stdout: run.stdout,
            stderr: run.stderr,
            exit_code: run.exit_code,
            xp_earned,
            unlocked_achievements,
            progress: self.progress.summary(),
            vfs_revision: self.vfs_revision,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockerLabSnapshot {
    pub docker: DockerState,
    pub last_stdout: String,
    pub last_stderr: String,
    pub last_exit_code: i32,
}

impl AppState {
    pub fn get_docker_lab(&self, tab_id: &str) -> Result<DockerLabSnapshot, String> {
        if !self.tabs.contains_key(tab_id) {
            return Err(format!("Tab '{}' not found", tab_id));
        }
        Ok(DockerLabSnapshot {
            docker: self.shared_docker.clone(),
            last_stdout: String::new(),
            last_stderr: String::new(),
            last_exit_code: 0,
        })
    }

    pub fn docker_lab_run(
        &mut self,
        tab_id: &str,
        command: &str,
    ) -> Result<DockerLabSnapshot, String> {
        let res = self.with_live_session(tab_id, |session| session.execute(command))?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(DockerLabSnapshot {
            docker: self.shared_docker.clone(),
            last_stdout: res.stdout,
            last_stderr: res.stderr,
            last_exit_code: res.exit_code,
        })
    }

    pub fn docker_lab_seed_sample(&mut self, tab_id: &str) -> Result<DockerLabSnapshot, String> {
        let (home, user) = {
            let s = self
                .tabs
                .get(tab_id)
                .ok_or_else(|| format!("Tab '{}' not found", tab_id))?;
            (s.home(), s.user.clone())
        };
        let lab_dir = format!("{}/docker-lab", home.trim_end_matches('/'));
        let _ = self
            .shared_vfs
            .mkdir_all("/", &lab_dir, Mode::new(0o755), &user);
        let dockerfile = "FROM alpine:3.20\nRUN apk add --no-cache curl\nCOPY index.html /var/www/index.html\nCMD [\"sh\"]\n";
        let compose = "services:\n  web:\n    image: nginx:1.26-alpine\n    ports:\n      - \"8080:80\"\n  cache:\n    image: redis:7-alpine\n";
        let _ = self.shared_vfs.write_file(
            "/",
            &format!("{}/Dockerfile", lab_dir),
            dockerfile.as_bytes(),
            &user,
        );
        let _ = self.shared_vfs.write_file(
            "/",
            &format!("{}/docker-compose.yml", lab_dir),
            compose.as_bytes(),
            &user,
        );
        let _ = self.shared_vfs.write_file(
            "/",
            &format!("{}/index.html", lab_dir),
            b"<h1>Hello from NexShell Docker Lab</h1>\n",
            &user,
        );
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(DockerLabSnapshot {
            docker: self.shared_docker.clone(),
            last_stdout: format!(
                "Seeded sample Dockerfile, docker-compose.yml, and index.html in {}\n",
                lab_dir
            ),
            last_stderr: String::new(),
            last_exit_code: 0,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshLabSnapshot {
    pub ssh: SshState,
    pub last_stdout: String,
    pub last_stderr: String,
    pub last_exit_code: i32,
}

impl AppState {
    pub fn get_ssh_lab(&self, tab_id: &str) -> Result<SshLabSnapshot, String> {
        if !self.tabs.contains_key(tab_id) {
            return Err(format!("Tab '{}' not found", tab_id));
        }
        Ok(SshLabSnapshot {
            ssh: self.shared_ssh.clone(),
            last_stdout: String::new(),
            last_stderr: String::new(),
            last_exit_code: 0,
        })
    }

    pub fn ssh_lab_run(&mut self, tab_id: &str, command: &str) -> Result<SshLabSnapshot, String> {
        let res = self.with_live_session(tab_id, |session| session.execute(command))?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(SshLabSnapshot {
            ssh: self.shared_ssh.clone(),
            last_stdout: res.stdout,
            last_stderr: res.stderr,
            last_exit_code: res.exit_code,
        })
    }

    pub fn ssh_lab_preset(&mut self, tab_id: &str, preset: &str) -> Result<SshLabSnapshot, String> {
        let (home, user) = {
            let s = self
                .tabs
                .get(tab_id)
                .ok_or_else(|| format!("Tab '{}' not found", tab_id))?;
            (s.home(), s.user.clone())
        };
        let ssh_dir = format!("{}/.ssh", home.trim_end_matches('/'));
        let key_path = format!("{}/id_ed25519", ssh_dir);
        let kh_path = format!("{}/known_hosts", ssh_dir);

        let msg = match preset {
            "bad_key_perms" => {
                if !self.shared_vfs.exists("/", &key_path) {
                    let _ = self.with_live_session(tab_id, |session| {
                        session.execute("ssh-keygen -t ed25519")
                    });
                }
                let _ = self.shared_vfs.chmod("/", &key_path, "0644", false, &user);
                "Preset applied: ~/.ssh/id_ed25519 permissions set to 0644 (too open). Fix with chmod 600.\n"
            }
            "host_key_mismatch" => {
                let _ = self
                    .shared_vfs
                    .mkdir_all("/", &ssh_dir, Mode::new(0o700), &user);
                let _ = self.shared_vfs.write_file(
                    "/",
                    &kh_path,
                    b"web-prod.local SHA256:STALE-OLD-FINGERPRINT-999\n",
                    &user,
                );
                "Preset applied: stale fingerprint written for web-prod.local in ~/.ssh/known_hosts.\n"
            }
            "sshd_down" => {
                if let Some(host) = self.shared_ssh.find_host_mut("web-prod.local") {
                    host.sshd_running = false;
                }
                "Preset applied: sshd stopped on web-prod.local.\n"
            }
            "reset" => {
                self.shared_ssh = SshState::default();
                let _ = self.shared_vfs.remove_file("/", &kh_path, &user);
                if self.shared_vfs.exists("/", &key_path) {
                    let _ = self.shared_vfs.chmod("/", &key_path, "0600", false, &user);
                }
                "SSH Lab reset to default healthy state.\n"
            }
            other => return Err(format!("Unknown SSH preset '{}'", other)),
        };

        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(SshLabSnapshot {
            ssh: self.shared_ssh.clone(),
            last_stdout: msg.to_string(),
            last_stderr: String::new(),
            last_exit_code: 0,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitLabSnapshot {
    pub repos: Vec<GitRepo>,
    pub active_repo_path: Option<String>,
    pub pull_requests: Vec<GitPullRequest>,
    pub last_stdout: String,
    pub last_stderr: String,
    pub last_exit_code: i32,
}

impl AppState {
    fn build_git_lab_snapshot(
        &self,
        tab_id: &str,
        last_stdout: String,
        last_stderr: String,
        last_exit_code: i32,
    ) -> GitLabSnapshot {
        let cwd = self.tabs.get(tab_id).map(|s| s.cwd.as_str()).unwrap_or("/");
        let active_repo_path = self
            .shared_git
            .find_enclosing_repo(cwd)
            .or_else(|| self.shared_git.repos.keys().next().cloned());
        let repos: Vec<GitRepo> = self.shared_git.repos.values().cloned().collect();
        let mut pull_requests = Vec::new();
        for rem in self.shared_git.remotes.values() {
            pull_requests.extend(rem.pull_requests.clone());
        }
        pull_requests.sort_by_key(|p| p.id);
        GitLabSnapshot {
            repos,
            active_repo_path,
            pull_requests,
            last_stdout,
            last_stderr,
            last_exit_code,
        }
    }

    pub fn get_git_lab(&self, tab_id: &str) -> Result<GitLabSnapshot, String> {
        if !self.tabs.contains_key(tab_id) {
            return Err(format!("Tab '{}' not found", tab_id));
        }
        Ok(self.build_git_lab_snapshot(tab_id, String::new(), String::new(), 0))
    }

    pub fn git_lab_run(&mut self, tab_id: &str, command: &str) -> Result<GitLabSnapshot, String> {
        let res = self.with_live_session(tab_id, |session| session.execute(command))?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(self.build_git_lab_snapshot(tab_id, res.stdout, res.stderr, res.exit_code))
    }

    pub fn git_lab_setup_scenario(
        &mut self,
        tab_id: &str,
        scenario: &str,
    ) -> Result<GitLabSnapshot, String> {
        let (home, name) = match scenario {
            "feature_branch" => ("git-feature", "feature_branch"),
            "merge_conflict" => ("git-conflict", "merge_conflict"),
            "rebase_history" => ("git-rebase", "rebase_history"),
            other => return Err(format!("Unknown Git scenario '{}'", other)),
        };
        let guidance = self.with_live_session(tab_id, |session| {
            let repo_path = format!("{}/{}", session.home().trim_end_matches('/'), home);
            let _ = session.execute(&format!("mkdir -p {} && cd {}", repo_path, repo_path));
            let _ = session.execute("git init");
            let _ = session.execute("git config user.name \"Learner\"");
            let _ = session.execute("git config user.email \"learner@nexshell.local\"");
            let _ = session.execute("echo 'NexShell App v1' > README.md");
            let _ = session.execute("git add . && git commit -m \"initial commit\"");

            match name {
                "feature_branch" => {
                    let _ = session.execute("git switch -c feat/banner");
                    let _ = session.execute("echo 'Welcome Banner' > banner.txt");
                    let _ = session.execute("git add banner.txt && git commit -m \"add welcome banner\"");
                    let _ = session.execute("git switch main");
                    format!(
                        "Scenario ready in {}. Run `git merge feat/banner` or open a Pull Request above.\n",
                        repo_path
                    )
                }
                "merge_conflict" => {
                    let _ = session.execute("git switch -c feature/title");
                    let _ = session.execute("echo 'Title from feature branch' > README.md");
                    let _ = session.execute("git add README.md && git commit -m \"update title on feature\"");
                    let _ = session.execute("git switch main");
                    let _ = session.execute("echo 'Title from main branch' > README.md");
                    let _ = session.execute("git add README.md && git commit -m \"update title on main\"");
                    format!(
                        "Scenario ready in {}. Run `git merge feature/title` to trigger a real 3-way conflict, edit README.md, then `git add README.md && git commit -m \"resolve conflict\"`.\n",
                        repo_path
                    )
                }
                _ => {
                    let _ = session.execute("git switch -c topic/notes");
                    let _ = session.execute("echo 'Draft notes' > notes.txt");
                    let _ = session.execute("git add notes.txt && git commit -m \"add notes\"");
                    let _ = session.execute("git switch main");
                    let _ = session.execute("echo 'Hotfix v1.1' > hotfix.txt");
                    let _ = session.execute("git add hotfix.txt && git commit -m \"hotfix on main\"");
                    let _ = session.execute("git switch topic/notes");
                    format!(
                        "Scenario ready in {} on topic/notes. Run `git rebase main` to replay your commit cleanly onto main.\n",
                        repo_path
                    )
                }
            }
        })?;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(self.build_git_lab_snapshot(tab_id, guidance, String::new(), 0))
    }

    pub fn git_lab_create_pr(
        &mut self,
        tab_id: &str,
        repo_path: &str,
        title: &str,
        source_branch: &str,
        target_branch: &str,
    ) -> Result<GitLabSnapshot, String> {
        let pr = nexshell_shell::commands::git::create_pull_request_in_remote(
            &mut self.shared_git,
            repo_path,
            title,
            source_branch,
            target_branch,
        )?;
        self.persist_shared_env();
        Ok(self.build_git_lab_snapshot(
            tab_id,
            format!(
                "Opened simulated PR #{}: {} ({} -> {})\n",
                pr.id, pr.title, pr.source_branch, pr.target_branch
            ),
            String::new(),
            0,
        ))
    }

    pub fn git_lab_merge_pr(
        &mut self,
        tab_id: &str,
        repo_path: &str,
        pr_id: u32,
    ) -> Result<GitLabSnapshot, String> {
        let msg = self.with_live_session(tab_id, |session| {
            nexshell_shell::commands::git::merge_pull_request_in_repo(session, repo_path, pr_id)
        })??;
        self.vfs_revision += 1;
        self.persist_shared_env();
        Ok(self.build_git_lab_snapshot(tab_id, msg, String::new(), 0))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KernelExplorerSnapshot {
    pub hostname: String,
    pub distro_name: String,
    pub kernel_sim_version: String,
    pub uptime_secs: u64,
    pub process_count: usize,
    pub running_processes: usize,
    pub active_services: usize,
    pub failed_services: usize,
    pub vfs_node_count: usize,
    pub vfs_file_count: usize,
    pub vfs_dir_count: usize,
    pub vfs_symlink_count: usize,
    pub vfs_device_count: usize,
    pub net_interface_count: usize,
    pub net_route_count: usize,
    pub mem_total_mb: f32,
    pub mem_used_mb: f32,
    pub proc_meminfo_excerpt: String,
    pub eth0_operstate: String,
    pub top_processes: Vec<(u32, u32, String, String, f32, f32)>,
}

impl AppState {
    pub fn get_kernel_explorer(&self, tab_id: &str) -> Result<KernelExplorerSnapshot, String> {
        let session = self
            .tabs
            .get(tab_id)
            .ok_or_else(|| format!("Tab '{}' not found", tab_id))?;
        let root = UserContext::root();
        let (vfs_file_count, vfs_dir_count, vfs_symlink_count, vfs_device_count) =
            self.shared_vfs.node_kind_counts();

        let mut procs = self.shared_processes.processes.clone();
        procs.sort_by(|a, b| {
            b.cpu
                .partial_cmp(&a.cpu)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.pid.cmp(&b.pid))
        });
        let running_processes = procs.iter().filter(|p| p.stat.starts_with('R')).count();
        let mem_total_mb = 8000.0_f32;
        let proc_rss_mb: f32 = procs.iter().map(|p| p.rss_kb as f32 / 1024.0).sum();
        let mem_used_mb = (proc_rss_mb + 1280.0).min(mem_total_mb);

        let top_processes = procs
            .iter()
            .take(8)
            .map(|p| {
                (
                    p.pid,
                    p.ppid,
                    p.user.clone(),
                    p.command.clone(),
                    p.cpu,
                    p.mem,
                )
            })
            .collect();

        let active_services = self
            .shared_services
            .units
            .values()
            .filter(|u| u.active)
            .count();
        let failed_services = self
            .shared_services
            .units
            .values()
            .filter(|u| u.failed)
            .count();

        let proc_meminfo_excerpt = self
            .shared_vfs
            .read_to_string("/", "/proc/meminfo", &root)
            .map(|s| s.lines().take(5).collect::<Vec<_>>().join("\n"))
            .unwrap_or_else(|_| {
                format!(
                    "MemTotal:       {} kB\nMemAvailable:   {} kB",
                    (mem_total_mb * 1024.0) as u64,
                    ((mem_total_mb - mem_used_mb).max(0.0) * 1024.0) as u64
                )
            });

        let eth0_operstate = self
            .shared_vfs
            .read_to_string("/", "/sys/class/net/eth0/operstate", &root)
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| {
                self.shared_network
                    .iface("eth0")
                    .map(|i| i.state.to_ascii_lowercase())
                    .unwrap_or_else(|| "unknown".into())
            });

        Ok(KernelExplorerSnapshot {
            hostname: session.profile.hostname.clone(),
            distro_name: session.profile.name.clone(),
            kernel_sim_version: "6.8.0-nexshell-sim x86_64".into(),
            uptime_secs: ((now_unix_secs() - self.shared_vfs.created_at).max(60) as u64) + 5220,
            process_count: procs.len(),
            running_processes,
            active_services,
            failed_services,
            vfs_node_count: self.shared_vfs.node_count(),
            vfs_file_count,
            vfs_dir_count,
            vfs_symlink_count,
            vfs_device_count,
            net_interface_count: self.shared_network.interfaces.len(),
            net_route_count: self.shared_network.routes.len(),
            mem_total_mb,
            mem_used_mb,
            proc_meminfo_excerpt,
            eth0_operstate,
            top_processes,
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn shared_vfs_syncs_across_tabs_and_visual_explorer() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab1 = state.tab_order[0].clone();
        let tab2 = state.create_tab_internal(state.settings.active_distro).id;

        // Mutate in tab1, immediately visible in tab2 & Explorer
        let r1 = state
            .execute_command(
                &tab1,
                "touch shared_from_t1.txt && echo hi > shared_from_t1.txt",
                false,
            )
            .unwrap();
        assert_eq!(r1.exec.exit_code, 0);
        let r2 = state
            .execute_command(&tab2, "cat shared_from_t1.txt", false)
            .unwrap();
        assert_eq!(r2.exec.stdout, "hi\n");

        let listing = state.vfs_list_dir(&tab2, "~", false).unwrap();
        assert!(listing
            .entries
            .iter()
            .any(|e| e.name == "shared_from_t1.txt"));

        // Mutate in Explorer, immediately visible in both tabs
        let created = state
            .vfs_create_file(&tab1, "~/from_explorer.txt", "live explorer data")
            .unwrap();
        assert!(created.revision > r1.vfs_revision);
        let r3 = state
            .execute_command(&tab2, "cat from_explorer.txt", false)
            .unwrap();
        assert_eq!(r3.exec.stdout, "live explorer data");

        // Independent CWDs and histories across tabs
        state.execute_command(&tab1, "cd /etc", false).unwrap();
        assert_eq!(state.tabs[&tab1].cwd, "/etc");
        assert_ne!(state.tabs[&tab2].cwd, "/etc");
        assert!(!state.tabs[&tab1]
            .history
            .contains(&"cat from_explorer.txt".to_string()));
    }

    #[test]
    fn explorer_crud_preview_binary_search_hidden_and_permissions() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        // mkdir, create_file, reject duplicate
        let mdir = state.vfs_mkdir(&tab, "~/proj").unwrap();
        assert!(mdir.path.ends_with("/proj"));
        state
            .vfs_create_file(&tab, "~/proj/notes.txt", "line1\nline2")
            .unwrap();
        assert!(state
            .vfs_create_file(&tab, "~/proj/notes.txt", "dup")
            .is_err());

        // Hidden file visibility toggle
        state
            .vfs_create_file(&tab, "~/proj/.secret", "hidden")
            .unwrap();
        let no_hidden = state.vfs_list_dir(&tab, "~/proj", false).unwrap();
        assert!(!no_hidden.entries.iter().any(|e| e.name == ".secret"));
        let with_hidden = state.vfs_list_dir(&tab, "~/proj", true).unwrap();
        assert!(with_hidden.entries.iter().any(|e| e.name == ".secret"));

        // Preview & edit
        let preview = state.vfs_read_preview(&tab, "~/proj/notes.txt").unwrap();
        assert!(!preview.is_binary);
        assert!(preview.editable);
        assert_eq!(preview.line_count, 2);
        state
            .vfs_write_file(&tab, "~/proj/notes.txt", "updated\ncontent\n")
            .unwrap();
        let updated = state.vfs_read_preview(&tab, "~/proj/notes.txt").unwrap();
        assert_eq!(updated.content, "updated\ncontent\n");

        // Binary detection
        let bin_path = state
            .resolve_explorer_path(&tab, "~/proj/blob.bin")
            .unwrap();
        state
            .shared_vfs
            .write_file(
                "/",
                &bin_path,
                &[0x00, 0x01, 0xff, 0x42],
                &UserContext::root(),
            )
            .unwrap();
        let bin_prev = state.vfs_read_preview(&tab, "~/proj/blob.bin").unwrap();
        assert!(bin_prev.is_binary);
        assert!(!bin_prev.editable);

        // Search
        let hits = state.vfs_search(&tab, "~", "notes", false).unwrap();
        assert!(hits.iter().any(|e| e.name == "notes.txt"));
        let hidden_hits = state.vfs_search(&tab, "~", "secret", false).unwrap();
        assert!(hidden_hits.is_empty());
        let hidden_hits_on = state.vfs_search(&tab, "~", "secret", true).unwrap();
        assert!(hidden_hits_on.iter().any(|e| e.name == ".secret"));

        // Rename updates tab cwd when inside renamed directory
        state.execute_command(&tab, "cd ~/proj", false).unwrap();
        state
            .vfs_rename(&tab, "~/proj", "~/project_renamed")
            .unwrap();
        assert!(state.tabs[&tab].cwd.ends_with("/project_renamed"));

        // Delete refuses root, allows recursive delete and heals tab cwd
        assert!(state.vfs_delete(&tab, "/", true).is_err());
        state.vfs_delete(&tab, "~/project_renamed", true).unwrap();
        assert!(!state.shared_vfs.exists(
            "/",
            &state
                .resolve_explorer_path(&tab, "~/project_renamed")
                .unwrap()
        ));
        assert!(!state.tabs[&tab].cwd.ends_with("/project_renamed"));

        // POSIX permission enforcement on /root for regular learner user
        assert!(state.vfs_list_dir(&tab, "/root", false).is_err());
    }

    #[test]
    fn tab_rename_and_session_restore_persist_across_restart() {
        let dir = tempdir().unwrap();
        let distro;
        {
            let mut state = AppState::initialize(dir.path().to_path_buf(), None);
            distro = state.settings.active_distro;
            let t1 = state.tab_order[0].clone();
            let t2 = state.create_tab_internal(distro).id;

            state.rename_tab(&t1, "Logs").unwrap();
            state.execute_command(&t1, "cd /var/log", false).unwrap();
            state.execute_command(&t2, "cd /etc", false).unwrap();
            state.save_workspace_layout(WorkspaceLayout {
                active_tab_id: t1.clone(),
                split_mode: SplitMode::Horizontal,
                secondary_tab_id: Some(t2.clone()),
                split_ratio: 0.5,
                explorer_open: true,
            });
        }

        // Re-initialize from disk
        let restored = AppState::initialize(dir.path().to_path_buf(), None);
        assert_eq!(restored.tab_order.len(), 2);
        let t1 = &restored.tab_order[0];
        let t2 = &restored.tab_order[1];
        assert_eq!(
            restored.tab_titles.get(t1).map(String::as_str),
            Some("Logs")
        );
        assert_eq!(restored.tabs[t1].cwd, "/var/log");
        assert_eq!(restored.tabs[t2].cwd, "/etc");
        assert_eq!(restored.workspace_layout.split_mode, SplitMode::Horizontal);
        assert!(restored.workspace_layout.explorer_open);
        assert_eq!(
            restored.workspace_layout.secondary_tab_id.as_deref(),
            Some(t2.as_str())
        );
        assert!(restored.tabs[t1]
            .history
            .contains(&"cd /var/log".to_string()));
    }

    #[test]
    fn learn_pro_and_error_modes_gate_hints_and_keep_completions() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        // Learn + Educational: hints & diagnosis present
        let learn_a = state.analyze(&tab, "chmod 755 ", 10);
        assert!(learn_a.hint.is_some());
        let learn_err = state
            .execute_command(&tab, "cd /home/nonexistent", false)
            .unwrap();
        assert!(learn_err.diagnosis.is_some());

        // Learn + Standard errors: hints present, diagnosis suppressed
        let mut s = state.settings.clone();
        s.error_mode = ErrorMode::Standard;
        state.update_settings(s);
        assert!(state.analyze(&tab, "chmod 755 ", 10).hint.is_some());
        let std_err = state
            .execute_command(&tab, "cd /home/nonexistent", false)
            .unwrap();
        assert!(std_err.diagnosis.is_none());
        assert!(!std_err.exec.stderr.is_empty());

        // Pro mode: hints & diagnosis suppressed, Tab completions STILL active
        let mut s2 = state.settings.clone();
        s2.terminal_mode = TerminalMode::Pro;
        s2.error_mode = ErrorMode::Educational;
        state.update_settings(s2);
        let pro_a = state.analyze(&tab, "chm", 3);
        assert!(pro_a.hint.is_none());
        assert_eq!(pro_a.ghost_completion.as_deref(), Some("od"));
        assert!(!pro_a.completions.is_empty());
        let pro_err = state
            .execute_command(&tab, "cd /home/nonexistent", false)
            .unwrap();
        assert!(pro_err.diagnosis.is_none());
    }

    #[test]
    fn scenario_hints_duration_and_analytics_flow() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        let lab = state.start_scenario(&tab, "ch-fix-script-perms").unwrap();
        assert!(lab.is_scenario);
        assert!(lab.is_challenge);
        assert!(lab.scenario_context.is_some());
        assert!(!lab.solution_commands.is_empty());

        let hints = state.record_lab_hint().unwrap();
        assert_eq!(hints, 1);

        // Solve using solution commands
        let mut completed = false;
        for cmd in lab.solution_commands {
            let res = state.execute_command(&tab, &cmd, false).unwrap();
            if res.lab_completed_now {
                completed = true;
            }
        }
        assert!(completed, "Expected ch-fix-script-perms to complete");

        let report = state.progress_report();
        assert_eq!(report.track_progress.len(), 12);
        assert_eq!(report.total_lessons, 30);
        assert_eq!(report.total_scenarios, 8);
        assert!(report.overall_proficiency_pct > 0);
        assert_eq!(report.total_hints_used, 1);
        assert!(!report.recommendations.is_empty());
        assert_eq!(report.challenge_history.len(), 1);
        assert_eq!(report.challenge_history[0].id, "ch-fix-script-perms");
        assert_eq!(report.challenge_history[0].hints_used, 1);
    }

    #[test]
    fn playground_save_run_trace_and_vfs_visibility() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        let script = r#"#!/bin/bash
add_ten() {
  local base=$1
  echo "RESULT=$((base + 10))"
  return 0
}
add_ten "$1"
"#;
        let saved = state
            .save_playground_script(&tab, "~/scripts/demo.sh", script)
            .unwrap();
        let scripts = state.list_playground_scripts(&tab).unwrap();
        assert!(scripts.contains(&saved.path));

        let run = state
            .run_playground_script(&tab, script, vec!["32".into()], true)
            .unwrap();
        assert_eq!(run.exit_code, 0);
        assert_eq!(run.stdout.trim(), "RESULT=42");
        assert!(!run.trace.is_empty(), "Expected debugger trace steps");
        assert_eq!(run.final_variables.get("1").map(String::as_str), Some("32"));
        assert!(run
            .unlocked_achievements
            .iter()
            .any(|a| a.id == "script_writer"));

        // Verify saved executable script runs identically from the live terminal tab
        let term_res = state
            .execute_command(&tab, "~/scripts/demo.sh 32", false)
            .unwrap();
        assert_eq!(term_res.exec.exit_code, 0);
        assert_eq!(term_res.exec.stdout.trim(), "RESULT=42");
    }

    #[test]
    fn snapshot_manual_auto_dangerous_restore_and_delete() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        state.vfs_mkdir(&tab, "/tmp/keep_dir").unwrap();
        state
            .vfs_create_file(&tab, "/tmp/keep_dir/secret.conf", "token=abc\n")
            .unwrap();
        let chmod_res = state
            .execute_command(&tab, "chmod 640 /tmp/keep_dir/secret.conf", false)
            .unwrap();
        assert_eq!(chmod_res.exec.exit_code, 0);

        let snap = state
            .create_snapshot(&tab, "Before wipe", "Safe state", false, None)
            .unwrap();
        assert!(!snap.automatic);

        // Dangerous recursive delete triggers auto-snapshot beforehand
        let del_res = state
            .execute_command(&tab, "rm -rf /tmp/keep_dir", false)
            .unwrap();
        assert!(del_res.auto_snapshot.is_some());
        assert!(!state.shared_vfs.exists("/", "/tmp/keep_dir/secret.conf"));

        // Path traversal snapshot id must be rejected
        assert!(state.restore_snapshot(&tab, "../etc/passwd").is_err());
        assert!(state.delete_snapshot("../etc/passwd").is_err());

        // Restore manual snapshot recovers file contents AND exact POSIX mode 0640
        let _boot = state.restore_snapshot(&tab, &snap.id).unwrap();
        let info = state
            .shared_vfs
            .stat("/", "/tmp/keep_dir/secret.conf")
            .unwrap();
        assert_eq!(info.meta.mode.format_octal(), "0640");
        let content = state
            .vfs_read_preview(&tab, "/tmp/keep_dir/secret.conf")
            .unwrap();
        assert_eq!(content.content, "token=abc\n");

        // Delete snapshot removes it from listing
        let remaining = state.delete_snapshot(&snap.id).unwrap();
        assert!(!remaining.iter().any(|m| m.id == snap.id));
    }

    #[test]
    fn custom_challenge_crud_export_import_and_launch() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        let custom = ChallengeScenario {
            id: "my-custom-chmod".into(),
            number: 1,
            title: "Enable Backup Script".into(),
            track_id: "custom".into(),
            difficulty: "Beginner".into(),
            estimated_min: 5,
            xp: 80,
            scenario: "Backup script lacks execute bit.".into(),
            prompt: "Make /tmp/backup.sh executable.".into(),
            expected_output: "-rwxr-xr-x".into(),
            commands_covered: vec!["chmod".into()],
            hints: vec!["chmod 755 /tmp/backup.sh".into()],
            solution_explanation: "Add execute bit.".into(),
            solution_commands: vec!["chmod 755 /tmp/backup.sh".into()],
            setup_vfs: vec![nexshell_academy::VfsSetupAction::WriteFile {
                path: "/tmp/backup.sh".into(),
                content: "#!/bin/bash\necho ok\n".into(),
                mode: Some("644".into()),
                owner: None,
                group: None,
            }],
            checks: vec![nexshell_academy::CheckRule::FileExecutable {
                path: "/tmp/backup.sh".into(),
            }],
        };

        let list = state.save_custom_challenge(custom).unwrap();
        assert_eq!(list.len(), 1);
        let saved_id = list[0].id.clone();
        assert!(saved_id.starts_with("custom-"));

        let exported = state.export_custom_challenge(&saved_id).unwrap();
        assert!(exported.contains("\"format_version\": \"1.0\""));

        let after_del = state.delete_custom_challenge(&saved_id).unwrap();
        assert!(after_del.is_empty());

        let imported = state.import_custom_challenge(&exported).unwrap();
        assert_eq!(imported.id, saved_id);

        let lab = state.start_scenario(&tab, &saved_id).unwrap();
        assert!(lab.is_scenario);
        let solved = state
            .execute_command(&tab, "chmod 755 /tmp/backup.sh", false)
            .unwrap();
        assert!(solved.lab_completed_now);
    }

    #[test]
    fn plugin_install_toggle_execute_collision_and_uninstall() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        // Bundled enabled plugin runs cleanly
        let sys_res = state.execute_command(&tab, "syscheck", false).unwrap();
        assert_eq!(sys_res.exec.exit_code, 0);
        assert!(sys_res.exec.stdout.contains("Services"));

        // Install custom plugin and run its command
        let custom_json = r#"{
          "api_version": "1.0",
          "id": "hello-ext",
          "name": "Hello Extension",
          "version": "1.0.0",
          "min_app_version": "1.0.0",
          "author": "Tester",
          "description": "Adds hellocmd.",
          "permissions": ["read_env"],
          "commands": [{
            "name": "hellocmd",
            "summary": "Print hello",
            "syntax": "hellocmd [NAME]",
            "action": { "kind": "print_template", "template": "Hi {{arg1}}!" }
          }]
        }"#;
        state.install_plugin(custom_json).unwrap();
        let run = state
            .execute_command(&tab, "hellocmd NexShell", false)
            .unwrap();
        assert_eq!(run.exec.exit_code, 0);
        assert_eq!(run.exec.stdout.trim(), "Hi NexShell!");

        // Built-in collision rejected
        let collision_json = r#"{
          "api_version": "1.0",
          "id": "evil-ls",
          "name": "Evil",
          "version": "1.0.0",
          "author": "Tester",
          "description": "Tries to shadow ls.",
          "commands": [{
            "name": "ls",
            "summary": "Shadow",
            "syntax": "ls",
            "action": { "kind": "print_template", "template": "nope" }
          }]
        }"#;
        assert!(state.install_plugin(collision_json).is_err());

        // Toggle off -> command no longer found
        state.toggle_plugin("hello-ext", false).unwrap();
        let disabled = state
            .execute_command(&tab, "hellocmd NexShell", false)
            .unwrap();
        assert_ne!(disabled.exec.exit_code, 0);

        // Uninstall removes plugin cleanly
        let after_uninstall = state.uninstall_plugin("hello-ext").unwrap();
        assert!(!after_uninstall.iter().any(|p| p.manifest.id == "hello-ext"));

        // Arabic UI language persists across restart
        let mut settings = state.settings.clone();
        settings.language = UiLanguage::Ar;
        state.update_settings(settings);
        let reloaded = AppState::initialize(dir.path().to_path_buf(), None);
        assert_eq!(reloaded.settings.language, UiLanguage::Ar);
    }

    #[test]
    fn legacy_settings_json_deserializes_with_defaults() {
        let legacy = r#"{
            "theme": "nexshell-dark",
            "font_size": 14,
            "font_family": "JetBrains Mono, monospace",
            "assistant_mode": "guided",
            "daily_xp_goal": 200,
            "auto_check_updates": false,
            "active_distro": "ubuntu",
            "line_height": 1.5
        }"#;
        let parsed: AppSettings =
            serde_json::from_str(legacy).expect("legacy settings deserialize");
        assert_eq!(parsed.daily_xp_goal, 200);
        assert_eq!(parsed.accent_color, "emerald");
        assert_eq!(parsed.cursor_style, "bar");
        assert!((parsed.ghost_opacity - 0.42).abs() < 0.001);
        assert!(parsed.sound_enabled);
        assert!((parsed.sound_volume - 0.45).abs() < 0.001);
        assert!(parsed.sound_errors);
        assert!(parsed.sound_achievements);
        assert!(parsed.animations_enabled);
        assert!(!parsed.reduced_motion);
        assert!(!parsed.onboarding_completed);
        assert_eq!(parsed.experience_level, "beginner");
        assert!(parsed.show_welcome_on_start);
        assert!(parsed.retention_reviews_enabled);
    }

    #[test]
    fn retention_end_to_end_surprise_review_mini_task_and_persistence() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);

        // Fresh user has no due review yet
        assert!(state
            .get_due_review(Some("l1-files"), false)
            .unwrap()
            .is_none());

        // Complete l1-nav assessment -> records pwd, ls, cd as learned concepts
        let nav_lesson = state.catalog.get_lesson("l1-nav").unwrap();
        let answers: Vec<usize> = nav_lesson
            .assessment
            .iter()
            .map(|q| q.correct_index)
            .collect();
        let sub = state.submit_assessment("l1-nav", &answers).unwrap();
        assert!(sub.passed);

        // Moving to l1-files yields a surprise review for an l1-nav concept
        let prompt = state
            .get_due_review(Some("l1-files"), false)
            .unwrap()
            .expect("Expected surprise review when entering l1-files");
        assert!(prompt.is_surprise);
        assert!(["cmd:pwd", "cmd:ls", "cmd:cd"].contains(&prompt.question.concept_id.as_str()));

        // Submit correct answer -> earns XP & updates dashboard
        let xp_before = state.progress.xp;
        let correct_idx = prompt.question.correct_index.unwrap();
        let res = state
            .submit_review_answer(&prompt.question.id, correct_idx, false)
            .unwrap();
        assert!(res.outcome.correct);
        assert!(res.outcome.xp_earned > 0);
        assert!(state.progress.xp > xp_before);
        assert_eq!(res.dashboard.concepts_learned, 3);

        // Verify a PracticalMiniTask executes cleanly without mutating shared_vfs
        let mini_res = state
            .verify_review_mini_task(
                "q-mkdir-task-1",
                "mkdir -p /tmp/review/web/logs",
                false,
                false,
            )
            .unwrap();
        assert!(mini_res.passed);
        assert!(mini_res.submission.is_some());
        assert!(
            !state.shared_vfs.exists("/", "/tmp/review/web/logs"),
            "Mini-task scratch session must not pollute the active user VFS"
        );

        // Disabling retention_reviews_enabled suppresses automatic surprise prompts in lessons,
        // while manual practice (force_practice = true) still works.
        let mut settings = state.settings.clone();
        settings.retention_reviews_enabled = false;
        state.update_settings(settings);
        assert!(state
            .get_due_review(Some("l1-reading"), false)
            .unwrap()
            .is_none());
        assert!(state.get_due_review(None, true).unwrap().is_some());

        // Reload from disk preserves all retention concepts, review streak, and history
        let mut reloaded = AppState::initialize(dir.path().to_path_buf(), None);
        let dash = reloaded.get_retention_dashboard();
        assert!(dash.concepts_learned >= 3);
        assert!(dash.total_reviews >= 2);
        assert!(!dash.recent_history.is_empty());
    }

    #[test]
    fn immersive_settings_defaults_and_persists_without_data_loss() {
        let legacy_json = r#"{
            "theme": "nexshell-dark",
            "font_size": 14,
            "font_family": "JetBrains Mono",
            "assistant_mode": "guided",
            "daily_xp_goal": 150,
            "auto_check_updates": true,
            "active_distro": "ubuntu",
            "line_height": 1.5
        }"#;
        let parsed: AppSettings =
            serde_json::from_str(legacy_json).expect("legacy settings.json must deserialize");
        assert!(!parsed.immersive_mode);
        assert!(parsed.immersive_remember_on_restart);
        assert!(parsed.immersive_boot_sequence);
        assert_eq!(parsed.immersive_shortcut, "F11");

        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        state
            .execute_command("tab-1", "mkdir ~/keep-me", false)
            .unwrap();
        let xp_before = state.progress.xp;

        let mut next = state.settings.clone();
        next.immersive_mode = true;
        next.immersive_remember_on_restart = true;
        next.immersive_boot_sequence = false;
        next.immersive_shortcut = "InvalidKey".into();
        let saved = state.update_settings(next);
        assert!(saved.immersive_mode);
        assert!(!saved.immersive_boot_sequence);
        assert_eq!(saved.immersive_shortcut, "F11");

        let mut next2 = saved.clone();
        next2.immersive_shortcut = "Ctrl+Shift+F".into();
        let saved2 = state.update_settings(next2);
        assert_eq!(saved2.immersive_shortcut, "Ctrl+Shift+F");

        let reloaded = AppState::initialize(dir.path().to_path_buf(), None);
        assert!(reloaded.settings.immersive_mode);
        assert!(reloaded.settings.immersive_remember_on_restart);
        assert!(!reloaded.settings.immersive_boot_sequence);
        assert_eq!(reloaded.settings.immersive_shortcut, "Ctrl+Shift+F");
        assert_eq!(reloaded.progress.xp, xp_before);
        let profile = get_profile(reloaded.settings.active_distro);
        let home = profile.home_dir(&profile.default_user);
        assert!(reloaded.shared_vfs.exists(&home, "keep-me"));
    }

    #[test]
    fn explorer_v2_bidirectional_sync_move_copy_chmod_chown_and_symlinks() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        state.vfs_mkdir(&tab, "~/dir_a").unwrap();
        state.vfs_mkdir(&tab, "~/dir_b").unwrap();
        state
            .vfs_create_file(&tab, "~/dir_a/app.sh", "#!/bin/bash\necho ok\n")
            .unwrap();

        // Copy via Explorer -> immediately readable from terminal
        let copied = state
            .vfs_copy(&tab, "~/dir_a/app.sh", "~/dir_b", false)
            .unwrap();
        assert!(copied.path.ends_with("/dir_b/app.sh"));
        let cat_res = state
            .execute_command(&tab, "cat ~/dir_b/app.sh", false)
            .unwrap();
        assert_eq!(cat_res.exec.exit_code, 0);
        assert!(cat_res.exec.stdout.contains("echo ok"));

        // Move via Explorer -> old gone, new present, tab cwd healed
        state.execute_command(&tab, "cd ~/dir_a", false).unwrap();
        let moved = state.vfs_move(&tab, "~/dir_a", "~/dir_c").unwrap();
        assert!(moved.path.ends_with("/dir_c"));
        assert!(state.tabs[&tab].cwd.ends_with("/dir_c"));
        assert!(
            state
                .execute_command(&tab, "ls ~/dir_a", false)
                .unwrap()
                .exec
                .exit_code
                != 0
        );

        // Chmod via Explorer -> reflected in terminal stat / ls and vice versa
        let ch = state
            .vfs_chmod(&tab, "~/dir_c/app.sh", "0755", false)
            .unwrap();
        let st_exp = state.vfs_stat(&tab, "~/dir_c/app.sh").unwrap();
        assert_eq!(st_exp.mode_octal, "0755");
        assert!(st_exp.is_executable);

        let rev_before = ch.revision;
        let term_ch = state
            .execute_command(&tab, "chmod 640 ~/dir_c/app.sh", false)
            .unwrap();
        assert_eq!(term_ch.exec.exit_code, 0);
        assert!(term_ch.vfs_revision > rev_before);
        assert_eq!(
            state.vfs_stat(&tab, "~/dir_c/app.sh").unwrap().mode_octal,
            "0640"
        );

        // Chown as non-root fails with realistic permission denied error
        assert!(state
            .vfs_chown(&tab, "~/dir_c/app.sh", Some("root"), Some("root"), false)
            .is_err());

        // Broken symlink created via Explorer shows is_broken_symlink=true until target exists
        let missing_abs = state
            .resolve_explorer_path(&tab, "~/dir_c/missing.txt")
            .unwrap();
        let link = state
            .vfs_create_symlink(&tab, &missing_abs, "~/dangling_link")
            .unwrap();
        assert!(link.path.ends_with("/dangling_link"));
        let link_stat = state.vfs_stat(&tab, "~/dangling_link").unwrap();
        assert!(link_stat.is_symlink);
        assert!(link_stat.is_broken_symlink);

        state
            .vfs_create_file(&tab, "~/dir_c/missing.txt", "here now")
            .unwrap();
        assert!(
            !state
                .vfs_stat(&tab, "~/dangling_link")
                .unwrap()
                .is_broken_symlink
        );

        // Symlink created via terminal shows cleanly in Explorer
        let ln_res = state
            .execute_command(&tab, &format!("ln -s {} ~/term_link", missing_abs), false)
            .unwrap();
        assert_eq!(ln_res.exec.exit_code, 0);
        let term_link = state.vfs_stat(&tab, "~/term_link").unwrap();
        assert!(term_link.is_symlink);
        assert!(!term_link.is_broken_symlink);
    }

    #[test]
    fn system_monitor_shares_live_state_and_enforces_renice_rules() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        let base = state.get_system_monitor(&tab).unwrap();
        let after_cpu = state.monitor_spawn_workload(&tab, "cpu").unwrap();
        assert!(after_cpu.cpu_total_pct > base.cpu_total_pct + 30.0);
        let ps_out = state.execute_command(&tab, "ps aux", false).unwrap();
        assert!(ps_out.exec.stdout.contains("stress --cpu 1"));

        let after_io = state.monitor_spawn_workload(&tab, "io").unwrap();
        assert!(after_io.disk_used_bytes > after_cpu.disk_used_bytes);
        assert!(after_io.vfs_revision > after_cpu.vfs_revision);

        let after_net = state.monitor_spawn_workload(&tab, "net").unwrap();
        assert!(after_net.net_stats.rx_bytes > after_io.net_stats.rx_bytes);
        assert!(!after_net.net_stats.recent.is_empty());

        assert!(state.monitor_renice_process(&tab, 1388, -5).is_err());
        let after_nice = state.monitor_renice_process(&tab, 1388, 10).unwrap();
        let worker = after_nice.processes.iter().find(|p| p.pid == 1388).unwrap();
        assert_eq!(worker.nice, 10);

        let nginx_pid = state.shared_services.units["nginx.service"]
            .main_pid
            .expect("nginx active");
        let after_kill = state
            .monitor_kill_process(&tab, nginx_pid, "SIGKILL")
            .unwrap();
        assert!(after_kill.failed_services >= 1);
        assert!(state.shared_services.units["nginx.service"].failed);
    }

    #[test]
    fn multi_workspace_switching_duplicate_tab_and_legacy_session_migration() {
        let dir = tempdir().unwrap();
        // Write a legacy session_ubuntu.json without workspace fields
        let legacy = serde_json::json!({
            "next_tab_num": 3,
            "layout": {
                "active_tab_id": "tab-1",
                "split_mode": "none",
                "secondary_tab_id": null,
                "explorer_open": false
            },
            "tabs": [
                { "id": "tab-1", "custom_title": "Alpha", "cwd": "/etc", "history": ["pwd"] },
                { "id": "tab-2", "custom_title": "Beta", "cwd": "/tmp", "history": ["ls"] }
            ]
        });
        save_json(&dir.path().join("session_ubuntu.json"), &legacy);

        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        assert_eq!(state.workspaces.len(), 1);
        assert_eq!(state.workspaces[0].name, "Main");
        assert_eq!(state.workspaces[0].tab_ids, vec!["tab-1", "tab-2"]);

        // Duplicate tab inherits cwd
        let dup = state.duplicate_tab("tab-1").unwrap();
        assert_eq!(dup.cwd, "/etc");
        assert_eq!(state.workspaces[0].tab_ids.len(), 3);

        // Create second workspace and switch back and forth
        let boot2 = state.create_workspace(Some("Ops")).unwrap();
        assert_eq!(boot2.workspaces.len(), 2);
        let ws2_id = boot2.active_workspace_id.clone();
        assert_eq!(boot2.workspaces[1].name, "Ops");
        assert_eq!(boot2.workspaces[1].tab_ids.len(), 1);

        let renamed = state.rename_workspace(&ws2_id, "Incident Ops").unwrap();
        assert_eq!(renamed[1].name, "Incident Ops");

        let back = state.switch_workspace("ws-1").unwrap();
        assert_eq!(back.active_workspace_id, "ws-1");
        assert_eq!(back.workspace_layout.active_tab_id, "tab-1");

        // Cannot delete last remaining workspace after deleting ws-2
        let after_del = state.delete_workspace(&ws2_id).unwrap();
        assert_eq!(after_del.workspaces.len(), 1);
        assert!(state.delete_workspace("ws-1").is_err());
    }

    #[test]
    fn software_center_syncs_bidirectionally_with_terminal_pkg_manager() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        // Preview & install tmux via Software Center -> pulls libevent & ncurses
        let preview = state.software_preview_install("tmux").unwrap();
        assert_eq!(preview.to_install, vec!["libevent", "ncurses", "tmux"]);
        let after_inst = state.software_install(&tab, "tmux").unwrap();
        assert!(state.shared_packages.is_installed("tmux"));
        assert!(state.shared_packages.is_installed("libevent"));
        assert!(state.shared_packages.is_installed("ncurses"));
        assert!(state.shared_vfs.exists("/", "/usr/bin/tmux"));
        assert!(after_inst.vfs_revision > 0);
        assert_eq!(
            state
                .execute_command(&tab, "dpkg -s tmux", false)
                .unwrap()
                .exec
                .exit_code,
            0
        );
        // Removing ncurses while tmux is installed must be blocked
        assert!(state.software_remove(&tab, "ncurses", false).is_err());

        // Install jq via terminal -> reflected in Software Center
        assert_eq!(
            state
                .execute_command(&tab, "sudo apt install -y jq", false)
                .unwrap()
                .exec
                .exit_code,
            0
        );
        let cat = state.get_software_catalog(&tab).unwrap();
        assert!(cat.packages.iter().any(|p| p.name == "jq" && p.installed));

        // Remove jq via Software Center -> dpkg -s fails
        state.software_remove(&tab, "jq", false).unwrap();
        assert_eq!(
            state
                .execute_command(&tab, "dpkg -s jq", false)
                .unwrap()
                .exec
                .exit_code,
            1
        );

        // Update curl -> candidate version installed and total_updates decreases by 1
        let updates_before = cat.total_updates;
        assert!(updates_before >= 1);
        let after_upd = state.software_update(&tab, Some("curl")).unwrap();
        assert_eq!(after_upd.total_updates, updates_before - 1);
        let curl = after_upd
            .packages
            .iter()
            .find(|p| p.name == "curl")
            .unwrap();
        assert!(curl.available_update.is_none());
    }

    #[test]
    fn network_lab_syncs_bidirectionally_with_terminal() {
        let dir = tempdir().unwrap();
        let mut state = AppState::initialize(dir.path().to_path_buf(), None);
        let tab = state.tab_order[0].clone();

        // Preset drop_eth0 causes terminal ping to fail
        let dropped = state.network_lab_preset(&tab, "drop_eth0").unwrap();
        assert_eq!(
            dropped.network.iface("eth0").map(|i| i.state.as_str()),
            Some("DOWN")
        );
        let ping_fail = state
            .execute_command(&tab, "ping -c 1 10.10.0.5", false)
            .unwrap();
        assert_ne!(ping_fail.exec.exit_code, 0);

        // Bringing eth0 back up in terminal updates Network Lab & restores ping
        let up_res = state
            .execute_command(&tab, "sudo ip link set eth0 up", false)
            .unwrap();
        assert_eq!(up_res.exec.exit_code, 0);
        let lab = state.get_network_lab(&tab).unwrap();
        assert_eq!(
            lab.network.iface("eth0").map(|i| i.state.as_str()),
            Some("UP")
        );
        let ping_ok = state
            .execute_command(&tab, "ping -c 1 10.10.0.5", false)
            .unwrap();
        assert_eq!(ping_ok.exec.exit_code, 0);
    }
}
