export type DistroId = 'ubuntu' | 'kali' | 'arch' | 'debian' | 'fedora';
export type AssistantMode = 'guided' | 'subtle' | 'off';
export type TerminalMode = 'learn' | 'pro';
export type ErrorMode = 'educational' | 'standard';
export type SplitMode = 'none' | 'vertical' | 'horizontal';
export type UiLanguage = 'en' | 'ar';
export type AccentColor = 'emerald' | 'sky' | 'amber' | 'coral' | 'teal' | 'slate';
export type CursorStyle = 'bar' | 'block' | 'underline';
export type ExperienceLevel = 'beginner' | 'some_experience' | 'developer';
export type ImmersiveShortcut = 'F11' | 'Ctrl+Shift+F' | 'Alt+Enter';

export interface WindowFullscreenReport {
  is_fullscreen: boolean;
  immersive_active: boolean;
  fallback_borderless: boolean;
  supported: boolean;
  message: string | null;
}

export interface WorkspaceLayout {
  active_tab_id: string;
  split_mode: SplitMode;
  secondary_tab_id: string | null;
  split_ratio?: number;
  explorer_open: boolean;
}

export interface TerminalWorkspaceDef {
  id: string;
  name: string;
  tab_ids: string[];
  active_tab_id: string;
  split_mode: SplitMode;
  secondary_tab_id: string | null;
  split_ratio: number;
  explorer_open: boolean;
}

export interface DistroProfile {
  id: DistroId;
  name: string;
  version: string;
  codename: string;
  tagline: string;
  default_user: string;
  hostname: string;
  shell_name: string;
  package_manager: string;
  supported_pkg_tools: string[];
  pkg_quick_ref: string[];
  accent_color: string;
  secondary_color: string;
  theme_id: string;
  prompt_style: string;
  os_release: string;
  motd: string;
  ascii_art: string;
  simulation_notice: string;
  tutorial_lesson_ids: string[];
  kernel_release: string;
  repositories?: string[];
  config_files?: string[];
  default_directories?: string[];
  available_tools?: string[];
  recommended_scenario_ids?: string[];
}

export interface AppSettings {
  theme: string;
  font_size: number;
  font_family: string;
  assistant_mode: AssistantMode;
  terminal_mode: TerminalMode;
  error_mode: ErrorMode;
  language: UiLanguage;
  daily_xp_goal: number;
  auto_check_updates: boolean;
  active_distro: DistroId;
  line_height: number;
  accent_color: AccentColor;
  cursor_style: CursorStyle;
  ghost_opacity: number;
  sound_enabled: boolean;
  sound_volume: number;
  sound_errors: boolean;
  sound_achievements: boolean;
  animations_enabled: boolean;
  reduced_motion: boolean;
  onboarding_completed: boolean;
  experience_level: ExperienceLevel;
  show_welcome_on_start: boolean;
  retention_reviews_enabled?: boolean;
  immersive_mode?: boolean;
  immersive_remember_on_restart?: boolean;
  immersive_boot_sequence?: boolean;
  immersive_shortcut?: ImmersiveShortcut;
}

export interface TabSnapshot {
  id: string;
  title: string;
  custom_title: string | null;
  cwd: string;
  prompt: string;
  user: string;
  distro: DistroId;
  history: string[];
}

export interface ProgressSummary {
  xp: number;
  level: number;
  level_title: string;
  active_title?: string;
  xp_in_level: number;
  xp_for_next_level: number;
  today_xp: number;
  daily_xp_goal: number;
  current_streak: number;
  longest_streak: number;
  completed_lessons_count: number;
  completed_exercises_count: number;
  completed_challenges_count: number;
  troubleshooting_completed?: number;
  achievements_count: number;
  total_achievements: number;
  retention_due_count?: number;
}

export interface LessonSummary {
  id: string;
  level: number;
  order: number;
  title: string;
  summary: string;
  duration_min: number;
  xp_reward: number;
  commands_covered: string[];
  exercise_count: number;
}

export interface LevelIndex {
  level: number;
  title: string;
  description: string;
  lesson_count: number;
  lesson_summaries: LessonSummary[];
}

export interface LessonExample {
  command: string;
  output: string;
  annotation: string;
}

export interface CommonMistake {
  mistake: string;
  why: string;
  fix: string;
}

export type SkillLevel = 'beginner' | 'intermediate' | 'advanced' | 'mastered';

export type VfsSetupAction =
  | { kind: 'mkdir'; path: string; mode?: string }
  | { kind: 'write_file'; path: string; content: string; mode?: string; owner?: string; group?: string }
  | { kind: 'stop_service'; service: string }
  | { kind: 'start_service'; service: string }
  | { kind: 'spawn_process'; user: string; command: string }
  | { kind: 'add_journal_log'; unit: string; priority: string; message: string };

export type CheckRule =
  | { kind: 'command_used'; value: string }
  | { kind: 'exit_code'; value: string }
  | { kind: 'stdout_contains'; value: string }
  | { kind: 'stdout_regex'; value: string }
  | { kind: 'cwd_equals'; value: string }
  | { kind: 'file_exists'; value: string }
  | { kind: 'file_not_exists'; value: string }
  | { kind: 'dir_exists'; value: string }
  | { kind: 'file_contains'; path: string; value: string }
  | { kind: 'file_contains_any'; path: string; values: string[] }
  | { kind: 'file_mode'; path: string; value: string }
  | { kind: 'file_mode_one_of'; path: string; values: string[] }
  | { kind: 'file_executable'; path: string }
  | { kind: 'file_owner'; path: string; value: string }
  | { kind: 'file_group'; path: string; value: string }
  | { kind: 'service_active'; value: string }
  | { kind: 'process_absent'; value: string }
  | { kind: 'package_installed'; value: string };

export interface SnapshotMeta {
  id: string;
  name: string;
  description: string;
  distro: DistroId;
  created_at: number;
  automatic: boolean;
  trigger_command: string | null;
  vfs_nodes: number;
  installed_packages: number;
  size_bytes: number;
}

export type PluginPermission = 'read_vfs' | 'write_vfs' | 'read_env' | 'read_runtime';

export interface PluginCommandSpec {
  name: string;
  summary: string;
  syntax: string;
  args: ArgDoc[];
  flags: FlagDoc[];
  examples: string[];
  action: Record<string, unknown>;
}

export interface PluginEducationalModule {
  title: string;
  summary: string;
  content: string;
  tips: string[];
  example_commands: string[];
}

export interface PluginManifest {
  api_version: string;
  id: string;
  name: string;
  version: string;
  min_app_version: string;
  author: string;
  description: string;
  permissions: PluginPermission[];
  commands: PluginCommandSpec[];
  modules: PluginEducationalModule[];
}

export interface InstalledPlugin {
  manifest: PluginManifest;
  enabled: boolean;
  built_in_sample: boolean;
  compatible: boolean;
  compatibility_note: string;
}

export interface LearningTrackIndex {
  id: string;
  order: number;
  title: string;
  description: string;
  difficulty: string;
  lesson_summaries: LessonSummary[];
  challenge_ids: string[];
}

export interface ChallengeScenario {
  id: string;
  number: number;
  title: string;
  track_id: string;
  difficulty: string;
  estimated_min: number;
  xp: number;
  scenario: string;
  prompt: string;
  expected_output: string;
  commands_covered: string[];
  hints: string[];
  solution_explanation: string;
  solution_commands: string[];
  setup_vfs?: VfsSetupAction[];
  checks?: CheckRule[];
}

export interface ChallengeAttempt {
  id: string;
  title: string;
  difficulty: string;
  completed_at: string;
  duration_secs: number;
  hints_used: number;
  xp_earned: number;
}

export interface LearningRecommendation {
  kind: string;
  title: string;
  reason: string;
  action_label: string;
  target_id: string;
}

export interface TrackProgressRow {
  id: string;
  order: number;
  title: string;
  difficulty: string;
  completed_lessons: number;
  total_lessons: number;
  completed_challenges: number;
  total_challenges: number;
  pct: number;
}

export interface TraceStep {
  step: number;
  depth: number;
  kind: string;
  summary: string;
  stdout: string;
  stderr: string;
  exit_code: number;
  variables: Record<string, string>;
}

export interface PlaygroundRunResponse {
  stdout: string;
  stderr: string;
  exit_code: number;
  duration_ms: number;
  trace: TraceStep[];
  final_variables: Record<string, string>;
  unlocked_achievements: UnlockedAchievement[];
  progress: ProgressSummary;
  vfs_revision: number;
}

export interface Exercise {
  id: string;
  title: string;
  prompt: string;
  expected_output: string;
  hints: string[];
  xp: number;
  solution_explanation?: string;
  solution_commands?: string[];
}

export interface AssessmentQuestion {
  id: string;
  question: string;
  options: string[];
  correct_index: number;
  explanation: string;
}

export interface Lesson {
  id: string;
  level: number;
  order: number;
  title: string;
  summary: string;
  duration_min: number;
  xp_reward: number;
  commands_covered: string[];
  explanation: string;
  why_it_exists: string;
  syntax: string[];
  examples: LessonExample[];
  hints: string[];
  expected_output: string;
  common_mistakes: CommonMistake[];
  exercises: Exercise[];
  challenge: Exercise;
  assessment: AssessmentQuestion[];
}

export interface TroubleshootingScenarioCard {
  id: string;
  number: number;
  title: string;
  category: string;
  difficulty: string;
  estimated_min: number;
  xp: number;
  symptoms: string;
  commands_covered: string[];
  hint_count: number;
  solved: boolean;
}

export interface IncidentScenarioCard {
  id: string;
  code: string;
  title: string;
  severity: string;
  category: string;
  difficulty: string;
  estimated_min: number;
  xp: number;
  alert_summary: string;
  symptoms: string;
  commands_covered: string[];
  hint_count: number;
  solved: boolean;
}

export interface TroubleshootingDebrief {
  root_cause: string;
  how_diagnosed?: string;
  why_solution_works: string;
  prevention_tip: string;
  solution_commands: string[];
}

export interface ActiveLab {
  lesson_id: string;
  lesson_title: string;
  item_id: string;
  is_challenge: boolean;
  is_scenario: boolean;
  is_troubleshooting?: boolean;
  is_daily_mission?: boolean;
  target_secs?: number | null;
  concept_brief?: string;
  category?: string;
  difficulty: string;
  scenario_context: string | null;
  title: string;
  prompt: string;
  expected_output: string;
  hints: string[];
  xp: number;
  commands_covered: string[];
  solution_explanation: string;
  solution_commands: string[];
  root_cause?: string;
  how_diagnosed?: string;
  why_solution_works?: string;
  prevention_tip?: string;
  pre_lab_snapshot_id?: string | null;
  hints_revealed: number;
}

export interface BootstrapState {
  app_version: string;
  repo: string;
  active_distro: DistroProfile;
  all_distros: DistroProfile[];
  settings: AppSettings;
  progress: ProgressSummary;
  tabs: TabSnapshot[];
  workspace_layout: WorkspaceLayout;
  workspaces?: TerminalWorkspaceDef[];
  active_workspace_id?: string;
  vfs_revision: number;
  levels: LevelIndex[];
  tracks: LearningTrackIndex[];
  scenarios: ChallengeScenario[];
  custom_scenarios: ChallengeScenario[];
  troubleshooting_scenarios?: TroubleshootingScenarioCard[];
  snapshots: SnapshotMeta[];
  plugins: InstalledPlugin[];
  plugin_api_version: string;
  active_lab: ActiveLab | null;
  data_dir: string;
}

export interface ExecResult {
  stdout: string;
  stderr: string;
  exit_code: number;
  cwd: string;
  prompt: string;
  cleared: boolean;
  duration_ms: number;
  parsed_commands: string[];
  cwd_changed: boolean;
  user: string;
}

export interface LearningResource {
  lesson_id: string;
  title: string;
}

export interface ErrorDiagnosis {
  headline: string;
  root_cause: string;
  explanation: string;
  suggestion: string;
  suggested_command: string | null;
  related_commands: string[];
  learning_resources: LearningResource[];
}

export interface CheckResult {
  label: string;
  passed: boolean;
  detail: string;
}

export interface VerificationReport {
  passed: boolean;
  checks: CheckResult[];
  feedback: string;
}

export interface UnlockedAchievement {
  id: string;
  title: string;
  description: string;
  icon: string;
  unlocked_at: string;
}

export interface VfsAccessEvent {
  kind: string;
  path: string;
  detail?: string | null;
}

export interface RedirectTrace {
  kind: string;
  target: string;
  bytes: number;
  error?: string | null;
}

export interface ProcessTraceEvent {
  action: string;
  pid: number;
  ppid: number;
  command: string;
}

export interface SimProcess {
  pid: number;
  ppid: number;
  user: string;
  cpu: number;
  mem: number;
  vsz_kb: number;
  rss_kb: number;
  tty: string;
  stat: string;
  start: string;
  time: string;
  command: string;
}

export interface PipelineStageTrace {
  stage_index: number;
  command: string;
  args: string[];
  summary: string;
  explanation: string;
  stdin_preview: string;
  stdin_bytes: number;
  stdin_lines: number;
  stdout_preview: string;
  stdout_bytes: number;
  stdout_lines: number;
  stderr_preview: string;
  stderr_bytes: number;
  exit_code: number;
  redirections: RedirectTrace[];
  file_events: VfsAccessEvent[];
  process_events: ProcessTraceEvent[];
}

export interface PipelineTrace {
  index: number;
  list_op: string;
  skipped: boolean;
  skip_reason?: string | null;
  stages: PipelineStageTrace[];
}

export interface CommandExecutionTrace {
  raw_input: string;
  pipelines: PipelineTrace[];
  total_exit_code: number;
  duration_ms: number;
  process_snapshot: SimProcess[];
}

export interface ExecuteResponse {
  exec: ExecResult;
  diagnosis: ErrorDiagnosis | null;
  verification: VerificationReport | null;
  unlocked_achievements: UnlockedAchievement[];
  progress: ProgressSummary;
  lab_completed_now: boolean;
  xp_gained: number;
  vfs_revision: number;
  auto_snapshot?: SnapshotMeta | null;
  troubleshooting_debrief?: TroubleshootingDebrief | null;
  execution_trace?: CommandExecutionTrace | null;
}

export interface HighlightedToken {
  text: string;
  kind: string;
}

export interface ArgDoc {
  name: string;
  description: string;
}

export interface FlagDoc {
  flag: string;
  description: string;
}

export interface TokenBreakdown {
  token: string;
  role: string;
  title: string;
  explanation: string;
  details: string[];
}

export interface ContextualHint {
  command: string;
  invoked_as: string;
  category: string;
  status: string;
  syntax: string;
  summary: string;
  args: ArgDoc[];
  active_flags: FlagDoc[];
  suggested_flags: FlagDoc[];
  active_arg_index: number | null;
  breakdown: TokenBreakdown[];
  examples: string[];
  next_step: string | null;
  related: string[];
  note: string | null;
}

export interface CompletionItem {
  label: string;
  insert_text: string;
  kind: string;
  detail: string;
  replaces_full_line: boolean;
}

export interface InputAnalysis {
  tokens: HighlightedToken[];
  hint: ContextualHint | null;
  ghost_completion: string | null;
  completions: CompletionItem[];
  replace_start: number;
  replace_end: number;
  active_token_index: number | null;
}

export interface VfsNodeEntry {
  name: string;
  path: string;
  kind: string;
  is_dir: boolean;
  is_symlink: boolean;
  is_hidden: boolean;
  is_executable: boolean;
  mode_rwx: string;
  mode_octal: string;
  owner: string;
  group: string;
  uid: number;
  gid: number;
  size_bytes: number;
  modified_at: number;
  symlink_target: string | null;
  is_broken_symlink?: boolean;
  child_count: number | null;
}

export interface VfsDirListing {
  path: string;
  entries: VfsNodeEntry[];
  revision: number;
}

export interface VfsFilePreview {
  meta: VfsNodeEntry;
  content: string;
  is_binary: boolean;
  truncated: boolean;
  editable: boolean;
  total_bytes: number;
  line_count: number;
}

export interface VfsMutationResult {
  path: string;
  revision: number;
}

export type CommandStatus = 'implemented' | 'partial' | 'simulated';

export interface CommandDoc {
  name: string;
  aliases: string[];
  category: string;
  status: CommandStatus;
  status_note: string;
  summary: string;
  syntax: string;
  args: ArgDoc[];
  flags: FlagDoc[];
  examples: string[];
  distros: string[];
  related: string[];
}

export interface MasteryRow {
  command: string;
  executions: number;
  successes: number;
  errors: number;
  flags_count: number;
  tier: 'novice' | 'practicing' | 'proficient' | 'mastered';
  needs_practice: boolean;
  hints_used: number;
  exercises_passed: number;
  challenges_passed: number;
  accuracy_pct: number;
  skill_level: SkillLevel;
}

export interface AchievementDef {
  id: string;
  title: string;
  description: string;
  xp_bonus: number;
  icon: string;
  category?: string;
  condition?: string;
  unlocks_title?: string | null;
}

export interface UserTitleInfo {
  title: string;
  source_achievement_id: string;
  source_achievement_title: string;
  condition: string;
  unlocked: boolean;
  selected: boolean;
}

export interface ProgressReport {
  summary: ProgressSummary;
  overall_proficiency_pct: number;
  total_lessons: number;
  total_scenarios: number;
  avg_challenge_duration_secs: number | null;
  total_hints_used: number;
  daily_log: Record<string, number>;
  completed_lessons: string[];
  completed_exercises: string[];
  completed_challenges: string[];
  passed_assessments: string[];
  challenge_history: ChallengeAttempt[];
  track_progress: TrackProgressRow[];
  recommendations: LearningRecommendation[];
  weak_commands: MasteryRow[];
  mastery: MasteryRow[];
  unlocked_achievements: UnlockedAchievement[];
  all_achievements: AchievementDef[];
  titles?: UserTitleInfo[];
  distros_visited: string[];
  retention?: RetentionDashboard;
  adaptive_profile?: AdaptiveProfile;
}

export type AdaptiveTier = 'supportive' | 'balanced' | 'stretch';

export interface StruggleSpot {
  concept_id?: string | null;
  command: string;
  category: string;
  error_count: number;
  accuracy_pct: number;
  urgency_score: number;
  plain_explanation: string;
  reinforcement_tip: string;
  lesson_id?: string | null;
  practice_command: string;
}

export interface AdaptiveRecommendation {
  kind: 'review' | 'command' | 'lesson' | 'challenge' | 'troubleshoot' | 'playground' | string;
  title: string;
  reason: string;
  action_label: string;
  target_id: string;
  priority_score: number;
  difficulty: string;
  is_reinforcement: boolean;
}

export interface AdaptiveProfile {
  tier: AdaptiveTier;
  confidence_pct: number;
  recommended_difficulty: string;
  scaffolding_level: string;
  learning_minutes: number;
  top_mistake_category?: string | null;
  mistake_breakdown: Record<string, number>;
  struggle_spots: StruggleSpot[];
  recommendations: AdaptiveRecommendation[];
  coaching_banner: string;
}

export type SkillTier = 'foundations' | 'intermediate' | 'advanced' | 'professional';
export type SkillStatus = 'locked' | 'available' | 'in_progress' | 'mastered';

export interface SkillActionItem {
  kind: 'lesson' | 'challenge' | 'troubleshoot' | string;
  id: string;
  title: string;
  completed: boolean;
}

export interface SkillCommandEvidence {
  command: string;
  practiced: boolean;
  executions: number;
}

export interface SkillNodeView {
  id: string;
  title: string;
  tier: SkillTier;
  summary: string;
  status: SkillStatus;
  progress_pct: number;
  mastered_items: number;
  total_items: number;
  prerequisites: string[];
  unmet_prerequisites: string[];
  dependents: string[];
  actions: SkillActionItem[];
  command_evidence: SkillCommandEvidence[];
}

export interface SkillEdge {
  from: string;
  to: string;
  satisfied: boolean;
}

export interface SkillTierSummary {
  tier: SkillTier;
  label: string;
  total: number;
  mastered: number;
  available: number;
  in_progress: number;
  locked: number;
}

export interface SkillTreeSnapshot {
  total_skills: number;
  mastered_skills: number;
  available_skills: number;
  in_progress_skills: number;
  locked_skills: number;
  overall_pct: number;
  tiers: SkillTierSummary[];
  nodes: SkillNodeView[];
  edges: SkillEdge[];
}

export interface SimProcess {
  pid: number;
  ppid: number;
  user: string;
  cpu: number;
  mem: number;
  vsz_kb: number;
  rss_kb: number;
  tty: string;
  stat: string;
  start: string;
  time: string;
  command: string;
  nice: number;
  service_unit?: string | null;
}

export interface NetActivityRecord {
  timestamp: string;
  tool: string;
  target: string;
  rx_bytes: number;
  tx_bytes: number;
}

export interface NetStats {
  rx_bytes: number;
  tx_bytes: number;
  rx_packets: number;
  tx_packets: number;
  recent: NetActivityRecord[];
}

export interface SystemMonitorSnapshot {
  hostname: string;
  active_user: string;
  is_root: boolean;
  uptime_secs: number;
  cpu_total_pct: number;
  cpu_user_pct: number;
  cpu_sys_pct: number;
  cpu_idle_pct: number;
  load_avg: [number, number, number];
  mem_total_mb: number;
  mem_used_mb: number;
  mem_cached_mb: number;
  mem_free_mb: number;
  swap_total_mb: number;
  swap_used_mb: number;
  disk_total_bytes: number;
  disk_used_bytes: number;
  disk_avail_bytes: number;
  disk_used_pct: number;
  disk_has_quota: boolean;
  active_services: number;
  failed_services: number;
  total_services: number;
  net_stats: NetStats;
  processes: SimProcess[];
  vfs_revision: number;
}

export interface InstallPlan {
  target: string;
  to_install: string[];
  already_installed: string[];
  missing_deps: string[];
  total_download_kb: number;
}

export interface SoftwarePackageEntry {
  name: string;
  version: string;
  installed_version: string | null;
  installed: boolean;
  available_update: string | null;
  essential: boolean;
  aur: boolean;
  size_kb: number;
  section: string;
  description: string;
  dependencies: string[];
  reverse_dependents: string[];
}

export interface SoftwareCatalogSnapshot {
  distro: DistroId;
  distro_name: string;
  package_manager: string;
  last_updated: string | null;
  total_available: number;
  total_installed: number;
  total_updates: number;
  packages: SoftwarePackageEntry[];
  vfs_revision: number;
  last_message: string | null;
}

export interface DailyMissionCard {
  id: string;
  title: string;
  difficulty: string;
  category: string;
  scenario_context: string;
  prompt: string;
  concept_brief: string;
  commands_covered: string[];
  hint_count: number;
  target_secs: number;
  xp: number;
  bonus_xp: number;
  completed_today: boolean;
  beat_speed_target: boolean;
  needs_intro_brief: boolean;
}

export interface DailyMissionsSnapshot {
  date: string;
  missions: DailyMissionCard[];
  completed_today_count: number;
  mission_streak: number;
  longest_mission_streak: number;
  total_completed: number;
}

export type ReviewQuestionType =
  | 'multiple_choice'
  | 'command_identification'
  | 'predict_output'
  | 'find_mistake'
  | 'practical_mini_task';

export type ConceptMastery = 'new' | 'learning' | 'developing' | 'proficient' | 'mastered';

export interface RetentionQuestion {
  id: string;
  concept_id: string;
  command: string;
  introduced_in_lesson: string;
  question_type: ReviewQuestionType;
  prompt: string;
  code_snippet?: string | null;
  options: string[];
  correct_index?: number | null;
  explanation: string;
  reminder: string;
  example_command: string;
  solution_command?: string | null;
  xp_reward: number;
}

export interface ActiveReviewPrompt {
  question: RetentionQuestion;
  concept_title: string;
  mastery: ConceptMastery;
  correct_reviews: number;
  incorrect_reviews: number;
  needs_practice: boolean;
  introduced_in_lesson: string;
  is_surprise: boolean;
}

export interface ReviewOutcome {
  question_id: string;
  concept_id: string;
  command: string;
  correct: boolean;
  hesitant: boolean;
  explanation: string;
  reminder: string;
  example_command: string;
  xp_earned: number;
  new_mastery: ConceptMastery;
  next_review_label: string;
  interval_days: number;
  review_streak: number;
  needs_practice: boolean;
}

export interface ConceptDashboardRow {
  concept_id: string;
  command: string;
  title: string;
  introduced_in_lesson: string;
  mastery: ConceptMastery;
  correct_reviews: number;
  incorrect_reviews: number;
  due_now: boolean;
  needs_practice: boolean;
  urgency_score?: number;
  next_review_label: string;
  last_reviewed_at: string | null;
}

export interface GlobalReviewRecord {
  timestamp: string;
  concept_id: string;
  command: string;
  question_id: string;
  question_type: ReviewQuestionType;
  correct: boolean;
  hesitant: boolean;
  xp_earned: number;
}

export interface RetentionDashboard {
  concepts_learned: number;
  total_concepts: number;
  due_count: number;
  needs_practice_count: number;
  mastered_count: number;
  total_reviews: number;
  accuracy_pct: number;
  review_streak: number;
  best_review_streak: number;
  schedule_days: number[];
  concepts: ConceptDashboardRow[];
  recent_history: GlobalReviewRecord[];
}

export interface ReviewSubmissionResult {
  outcome: ReviewOutcome;
  unlocked_achievements: UnlockedAchievement[];
  progress: ProgressSummary;
  dashboard: RetentionDashboard;
}

export interface ReviewMiniTaskResult {
  passed: boolean;
  stdout: string;
  stderr: string;
  exit_code: number;
  verification: VerificationReport;
  submission: ReviewSubmissionResult | null;
}

export interface AssessmentSubmission {
  lesson_id: string;
  score: number;
  total: number;
  passed: boolean;
  xp_gained: number;
  details: boolean[];
  unlocked_achievements: UnlockedAchievement[];
  progress: ProgressSummary;
}

export interface FileEntry {
  path: string;
  sha256: string;
  size: number;
  download_url: string;
  executable: boolean;
}

export interface ChangelogNotes {
  added: string[];
  improved: string[];
  fixed: string[];
  breaking: string[];
  security: string[];
  migration?: string | null;
}

export type UpdatePlan =
  | { status: 'up_to_date'; current_version: string }
  | {
      status: 'incremental';
      from_version: string;
      to_version: string;
      release_url: string;
      release_notes: string;
      changelog: ChangelogNotes;
      signature_status: 'verified' | 'unsigned_not_configured' | 'invalid';
      added: FileEntry[];
      modified: FileEntry[];
      deleted: string[];
      unchanged_count: number;
      download_bytes: number;
      total_release_bytes: number;
      bytes_saved: number;
    }
  | {
      status: 'full_fallback_required';
      from_version: string;
      to_version: string;
      reason: string;
      release_url: string;
      release_notes: string;
      installer?: { url: string; sha256: string; size: number; reason: string } | null;
    };

export interface UpdateCheckResponse {
  current_version: string;
  repo: string;
  plan: UpdatePlan;
  error: string | null;
}

export interface ApplyReport {
  updated_to: string;
  files_downloaded: number;
  files_removed: number;
  bytes_downloaded: number;
  backup_dir: string;
  log_path?: string;
  restart_required: boolean;
}

// Network Lab (Phase 12)
export interface NetInterface {
  index: number;
  name: string;
  flags: string;
  mtu: number;
  state: string;
  mac: string;
  ip: string | null;
  prefix_len: number;
  broadcast: string | null;
  scope: string;
}

export interface RouteEntry {
  destination: string;
  gateway: string | null;
  dev: string;
  proto: string;
  scope: string | null;
  src: string | null;
}

export interface FirewallRule {
  id: number;
  direction: string;
  action: string;
  port: number;
  proto: string;
  comment: string;
}

export interface FirewallState {
  enabled: boolean;
  default_incoming: string;
  default_outgoing: string;
  rules: FirewallRule[];
  next_rule_id: number;
}

export interface NetworkState {
  interfaces: NetInterface[];
  routes: RouteEntry[];
  dns_servers: string[];
  dns_records: Record<string, string>;
  firewall: FirewallState;
}

export interface NetworkLabSnapshot {
  network: NetworkState;
  listening_ports: Array<[string, number, string, number | null]>;
  net_stats: { rx_bytes: number; tx_bytes: number; rx_packets: number; tx_packets: number };
  last_stdout: string;
  last_stderr: string;
  last_exit_code: number;
}

// Bash Scripting Studio v2 (Phase 13)
export interface ScriptStudioExerciseCard {
  id: string;
  title: string;
  mode: 'author' | 'debug' | string;
  difficulty: string;
  prompt: string;
  hint: string;
  sample_args: string[];
  starter_code: string;
  xp: number;
  completed: boolean;
}

export interface ScriptExerciseVerifyResponse {
  passed: boolean;
  checks: { label: string; passed: boolean; detail: string }[];
  stdout: string;
  stderr: string;
  exit_code: number;
  xp_earned: number;
  unlocked_achievements: UnlockedAchievement[];
  progress: ProgressSummary;
  vfs_revision: number;
}

// Docker Playground (Phase 14)
export interface DockerImage {
  id: string;
  repository: string;
  tag: string;
  size_mb: number;
  layers: string[];
  entrypoint: string;
}

export interface DockerContainer {
  id: string;
  name: string;
  image: string;
  command: string;
  state: string;
  ports: string[];
  env: Record<string, string>;
  mounts: string[];
  network: string;
  ip_address: string;
  logs: string[];
  compose_project: string | null;
}

export interface DockerVolume {
  name: string;
  driver: string;
  mountpoint: string;
}

export interface DockerNetwork {
  name: string;
  driver: string;
  subnet: string;
}

export interface DockerState {
  images: DockerImage[];
  containers: DockerContainer[];
  volumes: DockerVolume[];
  networks: DockerNetwork[];
  next_seq: number;
}

export interface DockerLabSnapshot {
  docker: DockerState;
  last_stdout: string;
  last_stderr: string;
  last_exit_code: number;
}

// SSH & Remote System Lab (Phase 15)
export interface RemoteHost {
  hostname: string;
  ip: string;
  user: string;
  banner: string;
  fingerprint: string;
  key_only: boolean;
  sshd_running: boolean;
  authorized_keys: string[];
  files: Record<string, string>;
  services: Record<string, string>;
}

export interface SshState {
  hosts: Record<string, RemoteHost>;
  connection_log: string[];
}

export interface SshLabSnapshot {
  ssh: SshState;
  last_stdout: string;
  last_stderr: string;
  last_exit_code: number;
}

// Git Integration Lab (Phase 16)
export interface GitCommit {
  id: string;
  parents: string[];
  message: string;
  author: string;
  files: Record<string, string>;
  timestamp: number;
}

export interface GitPullRequest {
  id: number;
  title: string;
  source_branch: string;
  target_branch: string;
  status: string;
}

export interface GitRepo {
  root: string;
  head_branch: string | null;
  detached_head: string | null;
  branches: Record<string, string>;
  commits: Record<string, GitCommit>;
  index: Record<string, string>;
  staged_deletes: string[];
  remotes: Record<string, string>;
  conflicts: string[];
  merge_head: string | null;
  user_name: string;
  user_email: string;
  next_seq: number;
}

export interface GitLabSnapshot {
  repos: GitRepo[];
  active_repo_path: string | null;
  pull_requests: GitPullRequest[];
  last_stdout: string;
  last_stderr: string;
  last_exit_code: number;
}

// Kernel & System Architecture Explorer (Phase 17)
export interface KernelExplorerSnapshot {
  hostname: string;
  distro_name: string;
  kernel_sim_version: string;
  uptime_secs: number;
  process_count: number;
  running_processes: number;
  active_services: number;
  failed_services: number;
  vfs_node_count: number;
  vfs_file_count: number;
  vfs_dir_count: number;
  vfs_symlink_count: number;
  vfs_device_count: number;
  net_interface_count: number;
  net_route_count: number;
  mem_total_mb: number;
  mem_used_mb: number;
  proc_meminfo_excerpt: string;
  eth0_operstate: string;
  top_processes: Array<[number, number, string, string, number, number]>;
}
