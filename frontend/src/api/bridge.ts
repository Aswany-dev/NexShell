import { invoke } from '@tauri-apps/api/core';
import type {
  ActiveLab,
  ApplyReport,
  AppSettings,
  AssessmentSubmission,
  BootstrapState,
  CommandDoc,
  ExecuteResponse,
  InputAnalysis,
  Lesson,
  ProgressReport,
  ProgressSummary,
  TabSnapshot,
  UpdateCheckResponse,
} from './types';

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

const PREVIEW_URL = (import.meta.env.VITE_PREVIEW_API as string | undefined) || 'http://127.0.0.1:4175';

function isTauri(): boolean {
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
  closeTab: (tabId: string) => call<TabSnapshot[]>('close_tab', { tabId }),
  executeCommand: (tabId: string, command: string) =>
    call<ExecuteResponse>('execute_command', { tabId, command }),
  analyzeInput: (tabId: string, line: string, cursor: number) =>
    call<InputAnalysis>('analyze_input', { tabId, line, cursor }),
  getCommandHover: (command: string) =>
    call<CommandDoc | null>('get_command_hover', { command }),
  listCommands: () => call<CommandDoc[]>('list_commands'),
  switchDistro: (distro: string) => call<BootstrapState>('switch_distro', { distro }),
  resetVfs: (tabId: string) => call<TabSnapshot>('reset_vfs', { tabId }),
  getLessonDetail: (lessonId: string) => call<Lesson>('get_lesson_detail', { lessonId }),
  startLessonExercise: (tabId: string, lessonId: string, exerciseIndex: number) =>
    call<ActiveLab>('start_lesson_exercise', { tabId, lessonId, exerciseIndex }),
  startLessonChallenge: (tabId: string, lessonId: string) =>
    call<ActiveLab>('start_lesson_challenge', { tabId, lessonId }),
  clearActiveLab: () => call<void>('clear_active_lab'),
  submitAssessment: (lessonId: string, answers: number[]) =>
    call<AssessmentSubmission>('submit_assessment', { lessonId, answers }),
  getProgressReport: () => call<ProgressReport>('get_progress_report'),
  exportProgress: () => call<string>('export_progress'),
  importProgress: (rawJson: string) => call<ProgressSummary>('import_progress', { rawJson }),
  updateSettings: (settings: AppSettings) => call<AppSettings>('update_settings', { settings }),
  checkForUpdates: () => call<UpdateCheckResponse>('check_for_updates'),
  applyAvailableUpdate: () => call<ApplyReport>('apply_available_update'),
};
