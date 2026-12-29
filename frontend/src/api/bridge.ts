import { invoke } from '@tauri-apps/api/core';
import type {
  ActiveLab,
  ActiveReviewPrompt,
  AdaptiveProfile,
  ApplyReport,
  AppSettings,
  AssessmentSubmission,
  BootstrapState,
  ChallengeScenario,
  CommandDoc,
  ExecuteResponse,
  InputAnalysis,
  InstalledPlugin,
  Lesson,
  PlaygroundRunResponse,
  ProgressReport,
  ProgressSummary,
  RetentionDashboard,
  ReviewMiniTaskResult,
  ReviewSubmissionResult,
  SkillTreeSnapshot,
  SnapshotMeta,
  SystemMonitorSnapshot,
  TabSnapshot,
  TerminalWorkspaceDef,
  UpdateCheckResponse,
  VfsDirListing,
  VfsFilePreview,
  VfsMutationResult,
  VfsNodeEntry,
  WindowFullscreenReport,
  WorkspaceLayout,
} from './types';

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

const PREVIEW_URL = (import.meta.env.VITE_PREVIEW_API as string | undefined) || 'http://127.0.0.1:4175';

export function isTauri(): boolean {
  return typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__);
}

async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (isTauri()) {
    return invoke<T>(cmd, args);
  }
  const resp = await fetch(`${PREVIEW_URL}/api/${cmd}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(args),
  });
  const data = (await resp.json()) as T & { error?: string };
  if (!resp.ok) {
    throw new Error(data.error || `Backend error (${resp.status})`);
  }
  return data;
}

export const api = {
  getBootstrapState: () => call<BootstrapState>('get_bootstrap_state'),
  createTab: () => call<TabSnapshot>('create_tab'),
  duplicateTab: (tabId: string) => call<TabSnapshot>('duplicate_tab', { tabId }),
  closeTab: (tabId: string) => call<TabSnapshot[]>('close_tab', { tabId }),
  renameTab: (tabId: string, title: string) => call<TabSnapshot>('rename_tab', { tabId, title }),
  saveWorkspaceLayout: (layout: WorkspaceLayout) =>
    call<WorkspaceLayout>('save_workspace_layout', { layout }),
  createWorkspace: (name: string | null = null) =>
    call<BootstrapState>('create_workspace', { name }),
  switchWorkspace: (workspaceId: string) =>
    call<BootstrapState>('switch_workspace', { workspaceId }),
  renameWorkspace: (workspaceId: string, name: string) =>
    call<TerminalWorkspaceDef[]>('rename_workspace', { workspaceId, name }),
  deleteWorkspace: (workspaceId: string) =>
    call<BootstrapState>('delete_workspace', { workspaceId }),
  executeCommand: (tabId: string, command: string, captureTrace = false) =>
    call<ExecuteResponse>('execute_command', { tabId, command, captureTrace }),
  analyzeInput: (tabId: string, line: string, cursor: number) =>
    call<InputAnalysis>('analyze_input', { tabId, line, cursor }),
  getCommandHover: (command: string) =>
    call<CommandDoc | null>('get_command_hover', { command }),
  listCommands: () => call<CommandDoc[]>('list_commands'),
  switchDistro: (distro: string) => call<BootstrapState>('switch_distro', { distro }),
  resetVfs: (tabId: string) => call<TabSnapshot>('reset_vfs', { tabId }),
  vfsListDir: (tabId: string, path: string, showHidden: boolean) =>
    call<VfsDirListing>('vfs_list_dir', { tabId, path, showHidden }),
  vfsStat: (tabId: string, path: string) => call<VfsNodeEntry>('vfs_stat', { tabId, path }),
  vfsReadPreview: (tabId: string, path: string) =>
    call<VfsFilePreview>('vfs_read_preview', { tabId, path }),
  vfsCreateFile: (tabId: string, path: string, content: string) =>
    call<VfsMutationResult>('vfs_create_file', { tabId, path, content }),
  vfsWriteFile: (tabId: string, path: string, content: string) =>
    call<VfsMutationResult>('vfs_write_file', { tabId, path, content }),
  vfsMkdir: (tabId: string, path: string) => call<VfsMutationResult>('vfs_mkdir', { tabId, path }),
  vfsRename: (tabId: string, oldPath: string, newPath: string) =>
    call<VfsMutationResult>('vfs_rename', { tabId, oldPath, newPath }),
  vfsDelete: (tabId: string, path: string, recursive: boolean) =>
    call<VfsMutationResult>('vfs_delete', { tabId, path, recursive }),
  vfsSearch: (tabId: string, rootPath: string, query: string, showHidden: boolean) =>
    call<VfsNodeEntry[]>('vfs_search', { tabId, rootPath, query, showHidden }),
  vfsMove: (tabId: string, srcPath: string, dstPath: string) =>
    call<VfsMutationResult>('vfs_move', { tabId, srcPath, dstPath }),
  vfsCopy: (tabId: string, srcPath: string, dstPath: string, recursive: boolean) =>
    call<VfsMutationResult>('vfs_copy', { tabId, srcPath, dstPath, recursive }),
  vfsChmod: (tabId: string, path: string, modeSpec: string, recursive: boolean) =>
    call<VfsMutationResult>('vfs_chmod', { tabId, path, modeSpec, recursive }),
  vfsChown: (
    tabId: string,
    path: string,
    owner: string | null,
    group: string | null,
    recursive: boolean,
  ) => call<VfsMutationResult>('vfs_chown', { tabId, path, owner, group, recursive }),
  vfsCreateSymlink: (tabId: string, target: string, linkPath: string) =>
    call<VfsMutationResult>('vfs_create_symlink', { tabId, target, linkPath }),
  getLessonDetail: (lessonId: string) => call<Lesson>('get_lesson_detail', { lessonId }),
  startLessonExercise: (tabId: string, lessonId: string, exerciseIndex: number) =>
    call<ActiveLab>('start_lesson_exercise', { tabId, lessonId, exerciseIndex }),
  startLessonChallenge: (tabId: string, lessonId: string) =>
    call<ActiveLab>('start_lesson_challenge', { tabId, lessonId }),
  startScenario: (tabId: string, scenarioId: string) =>
    call<ActiveLab>('start_scenario', { tabId, scenarioId }),
  listTroubleshootingScenarios: () =>
    call<import('./types').TroubleshootingScenarioCard[]>('list_troubleshooting_scenarios'),
  startTroubleshootingScenario: (tabId: string, scenarioId: string) =>
    call<ActiveLab>('start_troubleshooting_scenario', { tabId, scenarioId }),
  listIncidents: () =>
    call<import('./types').IncidentScenarioCard[]>('list_incidents'),
  startIncident: (tabId: string, incidentId: string) =>
    call<ActiveLab>('start_incident', { tabId, incidentId }),
  resetTroubleshootingScenario: (tabId: string) =>
    call<ActiveLab>('reset_troubleshooting_scenario', { tabId }),
  exitTroubleshootingScenario: (tabId: string, restoreSnapshot: boolean) =>
    call<BootstrapState | null>('exit_troubleshooting_scenario', { tabId, restoreSnapshot }),
  recordLabHint: () => call<number>('record_lab_hint'),
  clearActiveLab: () => call<void>('clear_active_lab'),
  submitAssessment: (lessonId: string, answers: number[]) =>
    call<AssessmentSubmission>('submit_assessment', { lessonId, answers }),
  getDueReview: (currentLessonId: string | null = null, forcePractice = false) =>
    call<ActiveReviewPrompt | null>('get_due_review', { currentLessonId, forcePractice }),
  submitReviewAnswer: (questionId: string, selectedIndex: number, hesitant = false) =>
    call<ReviewSubmissionResult>('submit_review_answer', { questionId, selectedIndex, hesitant }),
  verifyReviewMiniTask: (
    questionId: string,
    command: string,
    hesitant = false,
    recordFailure = false,
  ) =>
    call<ReviewMiniTaskResult>('verify_review_mini_task', {
      questionId,
      command,
      hesitant,
      recordFailure,
    }),
  postponeReview: (conceptId: string, currentLessonId: string | null = null) =>
    call<RetentionDashboard>('postpone_review', { conceptId, currentLessonId }),
  getRetentionDashboard: () => call<RetentionDashboard>('get_retention_dashboard'),
  getAdaptiveProfile: () => call<AdaptiveProfile>('get_adaptive_profile'),
  getSkillTree: () => call<SkillTreeSnapshot>('get_skill_tree'),
  getProgressReport: () => call<ProgressReport>('get_progress_report'),
  exportProgress: () => call<string>('export_progress'),
  importProgress: (rawJson: string) => call<ProgressSummary>('import_progress', { rawJson }),
  listPlaygroundScripts: (tabId: string) => call<string[]>('list_playground_scripts', { tabId }),
  savePlaygroundScript: (tabId: string, path: string, content: string) =>
    call<VfsMutationResult>('save_playground_script', { tabId, path, content }),
  runPlaygroundScript: (tabId: string, script: string, args: string[], trace: boolean) =>
    call<PlaygroundRunResponse>('run_playground_script', { tabId, script, args, trace }),
  listSnapshots: () => call<SnapshotMeta[]>('list_snapshots'),
  createSnapshot: (tabId: string, name: string, description: string) =>
    call<SnapshotMeta>('create_snapshot', { tabId, name, description }),
  restoreSnapshot: (tabId: string, snapshotId: string) =>
    call<BootstrapState>('restore_snapshot', { tabId, snapshotId }),
  deleteSnapshot: (snapshotId: string) => call<SnapshotMeta[]>('delete_snapshot', { snapshotId }),
  saveCustomChallenge: (challenge: ChallengeScenario) =>
    call<ChallengeScenario[]>('save_custom_challenge', { challenge }),
  deleteCustomChallenge: (challengeId: string) =>
    call<ChallengeScenario[]>('delete_custom_challenge', { challengeId }),
  exportCustomChallenge: (challengeId: string) =>
    call<string>('export_custom_challenge', { challengeId }),
  importCustomChallenge: (rawJson: string) =>
    call<ChallengeScenario>('import_custom_challenge', { rawJson }),
  listPlugins: () => call<InstalledPlugin[]>('list_plugins'),
  installPlugin: (rawJson: string) => call<InstalledPlugin[]>('install_plugin', { rawJson }),
  togglePlugin: (pluginId: string, enabled: boolean) =>
    call<InstalledPlugin[]>('toggle_plugin', { pluginId, enabled }),
  uninstallPlugin: (pluginId: string) => call<InstalledPlugin[]>('uninstall_plugin', { pluginId }),
  updateSettings: (settings: AppSettings) => call<AppSettings>('update_settings', { settings }),
  checkForUpdates: () => call<UpdateCheckResponse>('check_for_updates'),
  applyAvailableUpdate: () => call<ApplyReport>('apply_available_update'),
  setImmersiveFullscreen: (enabled: boolean) =>
    call<WindowFullscreenReport>('set_immersive_fullscreen', { enabled }),
  getWindowFullscreenState: () =>
    call<WindowFullscreenReport>('get_window_fullscreen_state'),
  getSystemMonitor: (tabId: string) =>
    call<SystemMonitorSnapshot>('get_system_monitor', { tabId }),
  monitorKillProcess: (tabId: string, pid: number, signal: string) =>
    call<SystemMonitorSnapshot>('monitor_kill_process', { tabId, pid, signal }),
  monitorReniceProcess: (tabId: string, pid: number, nice: number) =>
    call<SystemMonitorSnapshot>('monitor_renice_process', { tabId, pid, nice }),
  monitorSpawnWorkload: (tabId: string, kind: string) =>
    call<SystemMonitorSnapshot>('monitor_spawn_workload', { tabId, kind }),
  getSoftwareCatalog: (tabId: string) =>
    call<import('./types').SoftwareCatalogSnapshot>('get_software_catalog', { tabId }),
  softwarePreviewInstall: (pkg: string) =>
    call<import('./types').InstallPlan>('software_preview_install', { package: pkg }),
  softwareInstall: (tabId: string, pkg: string) =>
    call<import('./types').SoftwareCatalogSnapshot>('software_install', { tabId, package: pkg }),
  softwareRemove: (tabId: string, pkg: string, force = false) =>
    call<import('./types').SoftwareCatalogSnapshot>('software_remove', {
      tabId,
      package: pkg,
      force,
    }),
  softwareUpdate: (tabId: string, pkg: string | null = null) =>
    call<import('./types').SoftwareCatalogSnapshot>('software_update', { tabId, package: pkg }),
  getDailyMissions: () =>
    call<import('./types').DailyMissionsSnapshot>('get_daily_missions'),
  startDailyMission: (tabId: string, missionId: string) =>
    call<ActiveLab>('start_daily_mission', { tabId, missionId }),
  setUserTitle: (title: string | null) =>
    call<ProgressSummary>('set_user_title', { title }),
  getNetworkLab: (tabId: string) =>
    call<import('./types').NetworkLabSnapshot>('get_network_lab', { tabId }),
  networkLabRun: (tabId: string, command: string) =>
    call<import('./types').NetworkLabSnapshot>('network_lab_run', { tabId, command }),
  networkLabPreset: (tabId: string, preset: string) =>
    call<import('./types').NetworkLabSnapshot>('network_lab_preset', { tabId, preset }),
  listScriptStudioExercises: () =>
    call<import('./types').ScriptStudioExerciseCard[]>('list_script_studio_exercises'),
  verifyScriptStudioExercise: (tabId: string, exerciseId: string, script: string) =>
    call<import('./types').ScriptExerciseVerifyResponse>('verify_script_studio_exercise', {
      tabId,
      exerciseId,
      script,
    }),
  getDockerLab: (tabId: string) =>
    call<import('./types').DockerLabSnapshot>('get_docker_lab', { tabId }),
  dockerLabRun: (tabId: string, command: string) =>
    call<import('./types').DockerLabSnapshot>('docker_lab_run', { tabId, command }),
  dockerLabSeedSample: (tabId: string) =>
    call<import('./types').DockerLabSnapshot>('docker_lab_seed_sample', { tabId }),
  getSshLab: (tabId: string) =>
    call<import('./types').SshLabSnapshot>('get_ssh_lab', { tabId }),
  sshLabRun: (tabId: string, command: string) =>
    call<import('./types').SshLabSnapshot>('ssh_lab_run', { tabId, command }),
  sshLabPreset: (tabId: string, preset: string) =>
    call<import('./types').SshLabSnapshot>('ssh_lab_preset', { tabId, preset }),
  getGitLab: (tabId: string) =>
    call<import('./types').GitLabSnapshot>('get_git_lab', { tabId }),
  gitLabRun: (tabId: string, command: string) =>
    call<import('./types').GitLabSnapshot>('git_lab_run', { tabId, command }),
  gitLabSetupScenario: (tabId: string, scenario: string) =>
    call<import('./types').GitLabSnapshot>('git_lab_setup_scenario', { tabId, scenario }),
  gitLabCreatePr: (
    tabId: string,
    repoPath: string,
    title: string,
    sourceBranch: string,
    targetBranch: string,
  ) =>
    call<import('./types').GitLabSnapshot>('git_lab_create_pr', {
      tabId,
      repoPath,
      title,
      sourceBranch,
      targetBranch,
    }),
  gitLabMergePr: (tabId: string, repoPath: string, prId: number) =>
    call<import('./types').GitLabSnapshot>('git_lab_merge_pr', { tabId, repoPath, prId }),
  getKernelExplorer: (tabId: string) =>
    call<import('./types').KernelExplorerSnapshot>('get_kernel_explorer', { tabId }),
};
