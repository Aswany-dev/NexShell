import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { MotionConfig } from 'motion/react';
import { RotateCcw } from 'lucide-react';
import { api } from './api/bridge';
import type {
  ActiveLab,
  AppSettings,
  AssessmentSubmission,
  AssistantMode,
  BootstrapState,
  ChallengeScenario,
  CommandExecutionTrace,
  DistroId,
  ImmersiveShortcut,
  InstalledPlugin,
  ProgressReport,
  SnapshotMeta,
  SplitMode,
  TabSnapshot,
  TerminalMode,
  UiLanguage,
  UpdateCheckResponse,
} from './api/types';
import { I18nProvider } from './i18n/context';
import { Sidebar, type NavView } from './components/Sidebar';
import { TitleBar } from './components/TitleBar';
import { ImmersiveTopBar } from './components/immersive/ImmersiveTopBar';
import { ImmersiveLauncher } from './components/immersive/ImmersiveLauncher';
import { ImmersiveSystemMenu } from './components/immersive/ImmersiveSystemMenu';
import { ImmersiveFooterBar } from './components/immersive/ImmersiveFooterBar';
import { ImmersiveBootOverlay } from './components/immersive/ImmersiveBootOverlay';
import { TerminalWorkspace } from './components/terminal/TerminalWorkspace';
import type { HistoryEntry } from './components/terminal/TerminalPane';
import { AcademyView, type AcademyMode } from './components/academy/AcademyView';
import { WelcomeView } from './components/welcome/WelcomeView';
import { LevelUpBanner, type LevelUpEvent } from './components/gamification/LevelUpBanner';
import { BrandMark } from './components/ui/BrandMark';
import { Button } from './components/ui/Button';
import {
  NotificationCenter,
  type AppNotification,
  type NotificationKind,
} from './components/ui/NotificationCenter';
import { TooltipProvider } from './components/ui/Tooltip';
import {
  enterFullscreen,
  exitFullscreen,
  subscribeFullscreenChanges,
} from './utils/fullscreen';
import { buildSuccessFeedback } from './utils/guidedLearning';
import {
  configureSound,
  markAudioUnlocked,
  playSound,
} from './utils/soundEngine';

const CommandLibrary = lazy(() =>
  import('./components/reference/CommandLibrary').then((m) => ({ default: m.CommandLibrary })),
);
const ProgressView = lazy(() =>
  import('./components/progress/ProgressView').then((m) => ({ default: m.ProgressView })),
);
const DistroSelector = lazy(() =>
  import('./components/distro/DistroSelector').then((m) => ({ default: m.DistroSelector })),
);
const SettingsView = lazy(() =>
  import('./components/settings/SettingsView').then((m) => ({ default: m.SettingsView })),
);
const BashPlaygroundView = lazy(() =>
  import('./components/playground/BashPlaygroundView').then((m) => ({
    default: m.BashPlaygroundView,
  })),
);
const SystemMonitorView = lazy(() =>
  import('./components/monitor/SystemMonitorView').then((m) => ({
    default: m.SystemMonitorView,
  })),
);
const SoftwareCenterView = lazy(() =>
  import('./components/software/SoftwareCenterView').then((m) => ({
    default: m.SoftwareCenterView,
  })),
);
const LabsHubView = lazy(() =>
  import('./components/labs/LabsHubView').then((m) => ({
    default: m.LabsHubView,
  })),
);
const UpdateModal = lazy(() =>
  import('./components/updater/UpdateModal').then((m) => ({ default: m.UpdateModal })),
);

function resolveFontStack(fontFamily: string): string {
  const fallbacks = "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace";
  if (!fontFamily || fontFamily === 'monospace') {
    return `'JetBrains Mono', 'Cascadia Code', ${fallbacks}`;
  }
  return `'${fontFamily}', ${fallbacks}`;
}

export default function App() {
  const [boot, setBoot] = useState<BootstrapState | null>(null);
  const [bootErr, setBootErr] = useState<string | null>(null);
  const [view, setView] = useState<NavView>('terminal');
  const [showOnboarding, setShowOnboarding] = useState(false);
  const [sidebarExpanded, setSidebarExpanded] = useState<boolean>(() => {
    try {
      return localStorage.getItem('nexshell.sidebarExpanded') === '1';
    } catch {
      return false;
    }
  });
  const [academyMode, setAcademyMode] = useState<AcademyMode>('path');
  const [tabs, setTabs] = useState<TabSnapshot[]>([]);
  const [activeTabId, setActiveTabId] = useState<string>('tab-1');
  const [focusedPane, setFocusedPane] = useState<'primary' | 'secondary'>('primary');
  const [splitMode, setSplitMode] = useState<SplitMode>('none');
  const [splitRatio, setSplitRatio] = useState<number>(0.5);
  const [workspaces, setWorkspaces] = useState<BootstrapState['workspaces']>([]);
  const [activeWorkspaceId, setActiveWorkspaceId] = useState<string>('ws-1');
  const [secondaryTabId, setSecondaryTabId] = useState<string | null>(null);
  const [explorerOpen, setExplorerOpen] = useState(false);
  const [visualizerOpen, setVisualizerOpen] = useState(false);
  const [tracesByTab, setTracesByTab] = useState<Record<string, CommandExecutionTrace[]>>({});
  const [vfsRevision, setVfsRevision] = useState(1);
  const [renamingTabId, setRenamingTabId] = useState<string | null>(null);
  const [histories, setHistories] = useState<Record<string, HistoryEntry[]>>({});
  const [entrySeq, setEntrySeq] = useState(1);

  const [customScenarios, setCustomScenarios] = useState<ChallengeScenario[]>([]);
  const [snapshots, setSnapshots] = useState<SnapshotMeta[]>([]);
  const [plugins, setPlugins] = useState<InstalledPlugin[]>([]);
  const [docsRefreshKey, setDocsRefreshKey] = useState(0);

  const [activeLab, setActiveLab] = useState<ActiveLab | null>(null);
  const [labCommandsRun, setLabCommandsRun] = useState<string[]>([]);
  const [verification, setVerification] = useState<import('./api/types').VerificationReport | null>(
    null,
  );
  const [labCompletedNow, setLabCompletedNow] = useState(false);
  const [selectedLessonId, setSelectedLessonId] = useState<string | null>(null);
  const [prefillCommand, setPrefillCommand] = useState<string | null>(null);

  const [progressReport, setProgressReport] = useState<ProgressReport | null>(null);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);
  const [updateState, setUpdateState] = useState<UpdateCheckResponse | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [notifications, setNotifications] = useState<AppNotification[]>([]);
  const [levelUpEvent, setLevelUpEvent] = useState<LevelUpEvent | null>(null);
  const [immersiveMode, setImmersiveMode] = useState(false);
  const [showImmersiveBoot, setShowImmersiveBoot] = useState(false);
  const [immersiveMenuOpen, setImmersiveMenuOpen] = useState(false);

  const notifSeqRef = useRef(1);
  const bootRef = useRef<BootstrapState | null>(null);
  const tabsRef = useRef<TabSnapshot[]>([]);
  const entrySeqRef = useRef(1);
  const activeLabRef = useRef<ActiveLab | null>(null);
  const visualizerOpenRef = useRef(false);
  const immersiveModeRef = useRef(false);
  const immersiveMenuOpenRef = useRef(false);
  const updateModalOpenRef = useRef(false);
  const levelUpEventRef = useRef<LevelUpEvent | null>(null);
  const renamingTabIdRef = useRef<string | null>(null);

  useEffect(() => {
    bootRef.current = boot;
  }, [boot]);
  useEffect(() => {
    tabsRef.current = tabs;
  }, [tabs]);
  useEffect(() => {
    entrySeqRef.current = entrySeq;
  }, [entrySeq]);
  useEffect(() => {
    activeLabRef.current = activeLab;
  }, [activeLab]);
  useEffect(() => {
    immersiveModeRef.current = immersiveMode;
  }, [immersiveMode]);
  useEffect(() => {
    immersiveMenuOpenRef.current = immersiveMenuOpen;
  }, [immersiveMenuOpen]);
  useEffect(() => {
    updateModalOpenRef.current = updateModalOpen;
  }, [updateModalOpen]);
  useEffect(() => {
    levelUpEventRef.current = levelUpEvent;
  }, [levelUpEvent]);
  useEffect(() => {
    renamingTabIdRef.current = renamingTabId;
  }, [renamingTabId]);

  // Unlock optional local audio playback only after the first user gesture
  useEffect(() => {
    const unlock = () => {
      markAudioUnlocked();
    };
    window.addEventListener('pointerdown', unlock, { once: true });
    window.addEventListener('keydown', unlock, { once: true });
    return () => {
      window.removeEventListener('pointerdown', unlock);
      window.removeEventListener('keydown', unlock);
    };
  }, []);

  const dismissNotification = useCallback((id: number) => {
    setNotifications((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const pushNotification = useCallback(
    (kind: NotificationKind, title: string, description?: string, badge?: string) => {
      const id = notifSeqRef.current++;
      setNotifications((prev) => [...prev.slice(-3), { id, kind, title, description, badge }]);
      window.setTimeout(() => {
        setNotifications((prev) => prev.filter((item) => item.id !== id));
      }, kind === 'achievement' || kind === 'milestone' ? 5200 : 3800);
    },
    [],
  );

  const notify = useCallback(
    (text: string) => {
      pushNotification('info', text);
    },
    [pushNotification],
  );

  const applyThemeTokens = useCallback((settings: AppSettings, distroAccent: string) => {
    document.body.setAttribute('data-theme', settings.theme);
    document.body.setAttribute('data-accent', settings.accent_color || 'emerald');
    document.body.setAttribute(
      'data-reduced-motion',
      String(Boolean(settings.reduced_motion || !settings.animations_enabled)),
    );
    const lang = settings.language || 'en';
    document.documentElement.lang = lang;
    document.documentElement.dir = lang === 'ar' ? 'rtl' : 'ltr';
    document.documentElement.style.setProperty('--distro-accent', distroAccent);
    document.documentElement.style.setProperty('--term-font', resolveFontStack(settings.font_family));
    document.documentElement.style.setProperty('--term-font-size', `${settings.font_size}px`);
    document.documentElement.style.setProperty('--term-line-height', String(settings.line_height));
    document.documentElement.style.setProperty(
      '--ghost-opacity',
      String(settings.ghost_opacity ?? 0.42),
    );
    configureSound(settings);
  }, []);

  const refreshProgress = useCallback(async () => {
    const rep = await api.getProgressReport();
    setProgressReport(rep);
  }, []);

  const handleCheckUpdates = useCallback(async (openModal: boolean) => {
    if (openModal) setUpdateModalOpen(true);
    setCheckingUpdate(true);
    try {
      const res = await api.checkForUpdates();
      setUpdateState(res);
      if (res.plan.status !== 'up_to_date') {
        playSound('update-available');
      }
    } finally {
      setCheckingUpdate(false);
    }
  }, []);

  useEffect(() => {
    api
      .getBootstrapState()
      .then((state) => {
        setBoot(state);
        bootRef.current = state;
        setTabs(state.tabs);
        setCustomScenarios(state.custom_scenarios || []);
        setSnapshots(state.snapshots || []);
        setPlugins(state.plugins || []);
        const layout = state.workspace_layout;
        setWorkspaces(state.workspaces || []);
        setActiveWorkspaceId(state.active_workspace_id || state.workspaces?.[0]?.id || 'ws-1');
        setActiveTabId(layout?.active_tab_id || state.tabs[0]?.id || 'tab-1');
        setSplitMode(layout?.split_mode || 'none');
        setSplitRatio(layout?.split_ratio ?? 0.5);
        setSecondaryTabId(layout?.secondary_tab_id || null);
        setExplorerOpen(Boolean(layout?.explorer_open));
        setVfsRevision(state.vfs_revision || 1);
        setActiveLab(state.active_lab);
        setLabCommandsRun([]);
        applyThemeTokens(state.settings, state.active_distro.accent_color);

        const needsOnboarding =
          !state.settings.onboarding_completed &&
          state.progress.xp === 0 &&
          state.progress.completed_lessons_count === 0;
        setShowOnboarding(needsOnboarding);
        if (!needsOnboarding) {
          setView(state.settings.show_welcome_on_start !== false ? 'home' : 'terminal');
          if (
            state.settings.immersive_remember_on_restart !== false &&
            state.settings.immersive_mode === true
          ) {
            setImmersiveMode(true);
            immersiveModeRef.current = true;
            if (state.settings.immersive_boot_sequence !== false) {
              setShowImmersiveBoot(true);
            }
            void enterFullscreen();
          }
        }

        void refreshProgress();
        if (state.settings.auto_check_updates) {
          void handleCheckUpdates(false);
        }
      })
      .catch((e) => setBootErr(String(e)));
  }, [applyThemeTokens, refreshProgress, handleCheckUpdates]);

  // Persist workspace layout changes after bootstrap completes
  useEffect(() => {
    if (!boot) return;
    void api
      .saveWorkspaceLayout({
        active_tab_id: activeTabId,
        split_mode: splitMode,
        secondary_tab_id: secondaryTabId,
        split_ratio: splitRatio,
        explorer_open: explorerOpen,
      })
      .catch(() => {});
  }, [boot, activeTabId, splitMode, secondaryTabId, splitRatio, explorerOpen]);

  const handleToggleSidebar = useCallback(() => {
    setSidebarExpanded((prev) => {
      const next = !prev;
      try {
        localStorage.setItem('nexshell.sidebarExpanded', next ? '1' : '0');
      } catch {
        // ignore storage errors
      }
      return next;
    });
  }, []);

  const focusedTabId =
    focusedPane === 'secondary' && splitMode !== 'none' && secondaryTabId
      ? secondaryTabId
      : activeTabId;

  const applyWorkspaceSnapshot = useCallback((state: BootstrapState) => {
    setTabs(state.tabs);
    setWorkspaces(state.workspaces || []);
    setActiveWorkspaceId(state.active_workspace_id || state.workspaces?.[0]?.id || 'ws-1');
    setActiveTabId(state.workspace_layout.active_tab_id || state.tabs[0]?.id || 'tab-1');
    setSplitMode(state.workspace_layout.split_mode || 'none');
    setSecondaryTabId(state.workspace_layout.secondary_tab_id || null);
    setSplitRatio(state.workspace_layout.split_ratio ?? 0.5);
    setExplorerOpen(Boolean(state.workspace_layout.explorer_open));
    setFocusedPane('primary');
  }, []);

  const handleCreateTab = useCallback(async () => {
    const newTab = await api.createTab();
    setTabs((prev) => [...prev, newTab]);
    setWorkspaces((prev) =>
      (prev || []).map((w) =>
        w.id === activeWorkspaceId ? { ...w, tab_ids: [...w.tab_ids, newTab.id] } : w,
      ),
    );
    if (splitMode !== 'none' && !secondaryTabId) {
      setSecondaryTabId(newTab.id);
      setFocusedPane('secondary');
    } else {
      setActiveTabId(newTab.id);
      setFocusedPane('primary');
    }
  }, [splitMode, secondaryTabId, activeWorkspaceId]);

  const handleDuplicateTab = useCallback(
    async (tabId: string) => {
      try {
        const dup = await api.duplicateTab(tabId);
        setTabs((prev) => [...prev, dup]);
        setWorkspaces((prev) =>
          (prev || []).map((w) =>
            w.id === activeWorkspaceId ? { ...w, tab_ids: [...w.tab_ids, dup.id] } : w,
          ),
        );
        setActiveTabId(dup.id);
        setFocusedPane('primary');
      } catch (e) {
        pushNotification('warning', String(e));
      }
    },
    [activeWorkspaceId, pushNotification],
  );

  const handleCreateWorkspace = useCallback(async () => {
    try {
      const next = await api.createWorkspace(null);
      applyWorkspaceSnapshot(next);
    } catch (e) {
      pushNotification('warning', String(e));
    }
  }, [applyWorkspaceSnapshot, pushNotification]);

  const handleSwitchWorkspace = useCallback(
    async (workspaceId: string) => {
      if (workspaceId === activeWorkspaceId) return;
      try {
        const next = await api.switchWorkspace(workspaceId);
        applyWorkspaceSnapshot(next);
      } catch (e) {
        pushNotification('warning', String(e));
      }
    },
    [activeWorkspaceId, applyWorkspaceSnapshot, pushNotification],
  );

  const handleRenameWorkspace = useCallback(
    async (workspaceId: string, name: string) => {
      try {
        const updated = await api.renameWorkspace(workspaceId, name);
        setWorkspaces(updated);
      } catch (e) {
        pushNotification('warning', String(e));
      }
    },
    [pushNotification],
  );

  const handleDeleteWorkspace = useCallback(
    async (workspaceId: string) => {
      try {
        const next = await api.deleteWorkspace(workspaceId);
        applyWorkspaceSnapshot(next);
      } catch (e) {
        pushNotification('warning', String(e));
      }
    },
    [applyWorkspaceSnapshot, pushNotification],
  );

  const handleCloseTab = useCallback(
    async (tabId: string) => {
      try {
        const remaining = await api.closeTab(tabId);
        setTabs(remaining);
        setWorkspaces((prev) =>
          (prev || []).map((w) => ({ ...w, tab_ids: w.tab_ids.filter((id) => id !== tabId) })),
        );
        if (activeTabId === tabId) {
          setActiveTabId(remaining[0]?.id || 'tab-1');
          setFocusedPane('primary');
        }
        if (secondaryTabId === tabId) {
          setSecondaryTabId(null);
          setSplitMode('none');
          setFocusedPane('primary');
        }
      } catch (e) {
        pushNotification('warning', String(e));
      }
    },
    [activeTabId, secondaryTabId, pushNotification],
  );

  const handleRenameTab = useCallback(
    async (tabId: string, title: string) => {
      try {
        const updated = await api.renameTab(tabId, title);
        setTabs((prev) => prev.map((t) => (t.id === tabId ? updated : t)));
      } catch (e) {
        pushNotification('error', String(e));
      }
    },
    [pushNotification],
  );

  const handleToggleSplit = useCallback(
    async (mode: 'vertical' | 'horizontal') => {
      if (splitMode === mode) {
        setSplitMode('none');
        setFocusedPane('primary');
        return;
      }
      const other = tabs.find((t) => t.id !== activeTabId);
      if (other) {
        setSecondaryTabId(
          secondaryTabId && secondaryTabId !== activeTabId ? secondaryTabId : other.id,
        );
        setSplitMode(mode);
      } else {
        const nt = await api.createTab();
        setTabs((prev) => [...prev, nt]);
        setSecondaryTabId(nt.id);
        setSplitMode(mode);
      }
    },
    [splitMode, tabs, activeTabId, secondaryTabId],
  );

  const handleSaveSettings = useCallback(
    async (next: AppSettings) => {
      const saved = await api.updateSettings(next);
      setBoot((b) => {
        if (!b) return b;
        applyThemeTokens(saved, b.active_distro.accent_color);
        return { ...b, settings: saved };
      });
      void refreshProgress();
    },
    [applyThemeTokens, refreshProgress],
  );

  const handleModeChange = useCallback(
    (mode: AssistantMode) => {
      if (!boot) return;
      void handleSaveSettings({ ...boot.settings, assistant_mode: mode });
    },
    [boot, handleSaveSettings],
  );

  const handleTerminalModeChange = useCallback(
    (mode: TerminalMode) => {
      if (!boot) return;
      void handleSaveSettings({ ...boot.settings, terminal_mode: mode });
      pushNotification(
        'info',
        mode === 'pro' ? 'Pro Mode enabled' : 'Learn Mode enabled',
        mode === 'pro'
          ? 'Minimal terminal active; full autocomplete stays enabled.'
          : 'Contextual coaching and guided hints active.',
      );
    },
    [boot, handleSaveSettings, pushNotification],
  );

  const handleToggleSound = useCallback(() => {
    if (!boot) return;
    const next = !boot.settings.sound_enabled;
    void handleSaveSettings({ ...boot.settings, sound_enabled: next });
  }, [boot, handleSaveSettings]);

  const handleToggleErrorMode = useCallback(() => {
    if (!boot) return;
    const next = boot.settings.error_mode === 'educational' ? 'standard' : 'educational';
    void handleSaveSettings({ ...boot.settings, error_mode: next });
    notify(
      next === 'standard'
        ? 'Standard Linux errors enabled'
        : 'Educational error explanations enabled',
    );
  }, [boot, handleSaveSettings, notify]);

  const handleLanguageChange = useCallback(
    (language: UiLanguage) => {
      if (!boot) return;
      void handleSaveSettings({ ...boot.settings, language });
      notify(
        language === 'ar'
          ? 'تم تبديل لغة الواجهة إلى العربية.'
          : 'Interface language switched to English.',
      );
    },
    [boot, handleSaveSettings, notify],
  );

  const handleToggleReducedMotion = useCallback(() => {
    if (!bootRef.current) return;
    const next = !bootRef.current.settings.reduced_motion;
    void handleSaveSettings({ ...bootRef.current.settings, reduced_motion: next });
  }, [handleSaveSettings]);

  const persistImmersivePreference = useCallback(
    (enabled: boolean) => {
      const current = bootRef.current;
      if (!current) return;
      if (current.settings.immersive_mode === enabled) return;
      void handleSaveSettings({ ...current.settings, immersive_mode: enabled });
    },
    [handleSaveSettings],
  );

  const handleEnterImmersive = useCallback(async () => {
    setImmersiveMode(true);
    immersiveModeRef.current = true;
    const current = bootRef.current;
    if (current?.settings.immersive_boot_sequence !== false) {
      setShowImmersiveBoot(true);
    }
    const report = await enterFullscreen();
    persistImmersivePreference(true);
    const sc = current?.settings.immersive_shortcut || 'F11';
    if (report.fallback_borderless && report.message) {
      pushNotification('info', 'Immersive OS Mode (Borderless)', report.message);
    } else {
      pushNotification(
        'info',
        current?.settings.language === 'ar'
          ? `تم تفعيل الوضع الغامر — اضغط Esc أو ${sc} للخروج.`
          : `Entered Immersive OS Mode — press Esc or ${sc} to exit.`,
      );
    }
  }, [persistImmersivePreference, pushNotification]);

  const handleExitImmersive = useCallback(async () => {
    setImmersiveMenuOpen(false);
    immersiveMenuOpenRef.current = false;
    setShowImmersiveBoot(false);
    setImmersiveMode(false);
    immersiveModeRef.current = false;
    await exitFullscreen();
    persistImmersivePreference(false);
  }, [persistImmersivePreference]);

  const handleToggleImmersive = useCallback(() => {
    if (immersiveModeRef.current) {
      void handleExitImmersive();
    } else {
      void handleEnterImmersive();
    }
  }, [handleEnterImmersive, handleExitImmersive]);

  // Synchronize with OS-initiated fullscreen changes (e.g., WM shortcut or taskbar exit)
  useEffect(() => {
    return subscribeFullscreenChanges((isFs) => {
      if (!isFs && immersiveModeRef.current) {
        setImmersiveMenuOpen(false);
        immersiveMenuOpenRef.current = false;
        setImmersiveMode(false);
        immersiveModeRef.current = false;
        persistImmersivePreference(false);
      }
    });
  }, [persistImmersivePreference]);

  // Global keyboard shortcuts
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (showOnboarding) return;
      const target = e.target as HTMLElement | null;
      const inEditable =
        target &&
        (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT');

      const configuredShortcut: ImmersiveShortcut =
        boot?.settings.immersive_shortcut || 'F11';
      const matchesImmersiveShortcut =
        (configuredShortcut === 'F11' && e.key === 'F11' && !e.ctrlKey && !e.altKey && !e.shiftKey) ||
        (configuredShortcut === 'Alt+Enter' && e.altKey && e.key === 'Enter' && !e.ctrlKey && !e.shiftKey) ||
        (e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f');

      if (matchesImmersiveShortcut) {
        e.preventDefault();
        handleToggleImmersive();
        return;
      }

      if (immersiveModeRef.current && e.altKey && !e.ctrlKey && !e.shiftKey && (e.code === 'Space' || e.key === ' ')) {
        e.preventDefault();
        setImmersiveMenuOpen((open) => !open);
        return;
      }

      if (e.key === 'Escape' && immersiveModeRef.current && !e.defaultPrevented) {
        if (immersiveMenuOpenRef.current) {
          e.preventDefault();
          setImmersiveMenuOpen(false);
          return;
        }
        if (updateModalOpenRef.current || levelUpEventRef.current || renamingTabIdRef.current) {
          return;
        }
        if (
          document.querySelector('[role="dialog"], [role="menu"], [role="listbox"], .rsearch-bar')
        ) {
          return;
        }
        e.preventDefault();
        void handleExitImmersive();
        return;
      }

      if (e.ctrlKey && !e.shiftKey && !e.altKey) {
        const map: Record<string, NavView> = {
          '0': 'home',
          '1': 'terminal',
          '2': 'academy',
          '3': 'commands',
          '4': 'progress',
          '5': 'distros',
          '6': 'settings',
          '7': 'playground',
          '8': 'monitor',
          '9': 'software',
        };
        if (map[e.key]) {
          e.preventDefault();
          setView(map[e.key]);
          setImmersiveMenuOpen(false);
          return;
        }
        if (e.key === 'b' || e.key === 'B') {
          e.preventDefault();
          setExplorerOpen((v) => !v);
          return;
        }
      }

      if (e.ctrlKey && e.key === 'Tab' && tabs.length > 1) {
        e.preventDefault();
        const curIdx = tabs.findIndex((t) => t.id === activeTabId);
        const delta = e.shiftKey ? -1 : 1;
        const nextIdx = (curIdx + delta + tabs.length) % tabs.length;
        setActiveTabId(tabs[nextIdx].id);
        setFocusedPane('primary');
        return;
      }

      if (e.altKey && !e.ctrlKey && !e.shiftKey && /^[1-9]$/.test(e.key)) {
        const idx = Number(e.key) - 1;
        if (idx >= 0 && idx < tabs.length) {
          e.preventDefault();
          setActiveTabId(tabs[idx].id);
          setFocusedPane('primary');
          return;
        }
      }

      if (e.ctrlKey && e.shiftKey) {
        const k = e.key.toLowerCase();
        if (k === 't') {
          e.preventDefault();
          void handleCreateTab();
        } else if (k === 'w') {
          e.preventDefault();
          if (splitMode !== 'none' && focusedPane === 'secondary') {
            setSplitMode('none');
            setFocusedPane('primary');
          } else {
            void handleCloseTab(focusedTabId);
          }
        } else if (k === 'd') {
          e.preventDefault();
          void handleToggleSplit('vertical');
        } else if (k === 'h') {
          e.preventDefault();
          void handleToggleSplit('horizontal');
        } else if (k === 'e') {
          e.preventDefault();
          setExplorerOpen((v) => !v);
        } else if (k === 'x') {
          e.preventDefault();
          setVisualizerOpen((v) => {
            const next = !v;
            visualizerOpenRef.current = next;
            return next;
          });
        } else if (k === 'm') {
          e.preventDefault();
          if (boot) {
            handleTerminalModeChange(boot.settings.terminal_mode === 'learn' ? 'pro' : 'learn');
          }
        } else if (k === 'o') {
          e.preventDefault();
          if (splitMode !== 'none' && secondaryTabId) {
            setFocusedPane((p) => (p === 'primary' ? 'secondary' : 'primary'));
          }
        }
      } else if (e.ctrlKey && e.altKey && !e.shiftKey && /^[1-9]$/.test(e.key)) {
        const wsList = workspaces || [];
        const targetWs = wsList[Number(e.key) - 1];
        if (targetWs) {
          e.preventDefault();
          void handleSwitchWorkspace(targetWs.id);
        }
      } else if (e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight') && tabs.length > 1) {
        e.preventDefault();
        const curIdx = tabs.findIndex((t) => t.id === activeTabId);
        const nextIdx =
          e.key === 'ArrowRight'
            ? (curIdx + 1) % tabs.length
            : (curIdx - 1 + tabs.length) % tabs.length;
        setActiveTabId(tabs[nextIdx].id);
        setFocusedPane('primary');
      } else if (e.key === 'F2' && view === 'terminal' && !renamingTabId && !inEditable) {
        e.preventDefault();
        setRenamingTabId(focusedTabId);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [
    showOnboarding,
    activeTabId,
    focusedTabId,
    focusedPane,
    splitMode,
    secondaryTabId,
    tabs,
    workspaces,
    view,
    renamingTabId,
    boot,
    handleCreateTab,
    handleCloseTab,
    handleToggleSplit,
    handleSwitchWorkspace,
    handleTerminalModeChange,
    handleToggleImmersive,
    handleExitImmersive,
  ]);

  const handleProgressDelta = useCallback(
    (prevProgress: BootstrapState['progress'] | undefined, nextProgress: BootstrapState['progress'], xpGained: number) => {
      if (!prevProgress) return;
      if (nextProgress.level > prevProgress.level) {
        setLevelUpEvent({
          id: Date.now(),
          level: nextProgress.level,
          levelTitle: nextProgress.level_title,
          xpEarned: xpGained,
          totalXp: nextProgress.xp,
          unlockedHint: 'Keep exploring the Learning Path to unlock higher mastery stages.',
        });
        playSound('level-up');
      }
      if (
        prevProgress.today_xp < nextProgress.daily_xp_goal &&
        nextProgress.today_xp >= nextProgress.daily_xp_goal
      ) {
        pushNotification(
          'milestone',
          'Daily XP Goal Reached',
          `${nextProgress.today_xp}/${nextProgress.daily_xp_goal} XP earned today.`,
          `${nextProgress.current_streak}d streak`,
        );
        playSound('milestone');
      }
    },
    [pushNotification],
  );

  const handleExecute = useCallback(
    async (tabId: string, command: string) => {
      const currentTab = tabsRef.current.find((t) => t.id === tabId);
      const prevPrompt = currentTab?.prompt || '$ ';
      const prevProgress = bootRef.current?.progress;
      const currentLab = activeLabRef.current;
      const res = await api.executeCommand(tabId, command, visualizerOpenRef.current);

      if (res.execution_trace) {
        const trace = res.execution_trace;
        setTracesByTab((prev) => {
          const next = [...(prev[tabId] || []), trace];
          return { ...prev, [tabId]: next.length > 10 ? next.slice(next.length - 10) : next };
        });
      }

      if (res.exec.cleared) {
        setHistories((h) => ({ ...h, [tabId]: [] }));
      } else {
        const coachNote =
          currentLab && res.exec.exit_code === 0
            ? buildSuccessFeedback(command, res.exec.exit_code)
            : null;
        const seqId = entrySeqRef.current++;
        const entry: HistoryEntry = {
          id: seqId,
          prompt: prevPrompt,
          command,
          stdout: res.exec.stdout,
          stderr: res.exec.stderr,
          exitCode: res.exec.exit_code,
          diagnosis: res.diagnosis,
          coachNote,
        };
        setEntrySeq(entrySeqRef.current);
        setHistories((h) => {
          const next = [...(h[tabId] || []), entry];
          const MAX_SCROLLBACK_ENTRIES = 500;
          return {
            ...h,
            [tabId]:
              next.length > MAX_SCROLLBACK_ENTRIES
                ? next.slice(next.length - MAX_SCROLLBACK_ENTRIES)
                : next,
          };
        });
      }

      if (currentLab && res.exec.exit_code === 0 && command.trim()) {
        setLabCommandsRun((prev) => [...prev, command.trim()]);
      }

      setTabs((prev) =>
        prev.map((t) => {
          if (t.id !== tabId) return t;
          const autoTitle = `${bootRef.current?.active_distro.name || 'Linux'} — ${res.exec.cwd.split('/').filter(Boolean).pop() || '/'}`;
          return {
            ...t,
            cwd: res.exec.cwd,
            prompt: res.exec.prompt,
            user: res.exec.user,
            history:
              t.history[t.history.length - 1] === command ? t.history : [...t.history, command],
            title: t.custom_title || autoTitle,
          };
        }),
      );

      setVfsRevision(res.vfs_revision);
      setBoot((b) => (b ? { ...b, progress: res.progress } : b));
      if (res.auto_snapshot) {
        const snap = res.auto_snapshot;
        setSnapshots((prev) => [snap, ...prev.filter((s) => s.id !== snap.id)]);
        const cmdLabel = snap.trigger_command || command.trim().slice(0, 32);
        pushNotification(
          'info',
          bootRef.current?.settings.language === 'ar'
            ? `تم إنشاء لقطة أمان تلقائية قبل \`${cmdLabel}\``
            : `Auto-snapshot created before \`${cmdLabel}\``,
        );
      }
      if (res.verification) setVerification(res.verification);

      if (res.troubleshooting_debrief) {
        const d = res.troubleshooting_debrief;
        setActiveLab((prev) =>
          prev && prev.is_troubleshooting
            ? {
                ...prev,
                root_cause: d.root_cause,
                how_diagnosed: d.how_diagnosed,
                why_solution_works: d.why_solution_works,
                prevention_tip: d.prevention_tip,
                solution_commands: d.solution_commands,
              }
            : prev,
        );
        if (currentLab?.item_id) {
          setBoot((b) =>
            b
              ? {
                  ...b,
                  troubleshooting_scenarios: (b.troubleshooting_scenarios || []).map((sc) =>
                    sc.id === currentLab.item_id ? { ...sc, solved: true } : sc,
                  ),
                }
              : b,
          );
        }
      }

      handleProgressDelta(prevProgress, res.progress, res.xp_gained);

      if (res.unlocked_achievements.length > 0) {
        for (const ach of res.unlocked_achievements) {
          pushNotification('achievement', ach.title, ach.description, 'Achievement');
        }
        playSound('achievement');
      }

      if (res.lab_completed_now) {
        setLabCompletedNow(true);
        const isTs = Boolean(currentLab?.is_troubleshooting);
        const isChallenge = Boolean(currentLab?.is_challenge || currentLab?.is_scenario);
        pushNotification(
          'success',
          isTs ? 'System Repaired!' : isChallenge ? 'Challenge Complete' : 'Exercise Complete',
          currentLab?.title,
          res.xp_gained > 0 ? `+${res.xp_gained} XP` : undefined,
        );
        playSound(isChallenge ? 'challenge-complete' : 'lesson-complete');
      } else if (res.exec.exit_code !== 0) {
        playSound('error');
      } else if (res.xp_gained > 0) {
        playSound('xp-reward');
      } else if (!res.exec.cleared) {
        playSound('cmd-success');
      }

      void refreshProgress();
      return { verification: res.verification };
    },
    [pushNotification, handleProgressDelta, refreshProgress],
  );

  const handleSwitchDistro = useCallback(
    async (distro: DistroId, redirectToTerminal = true) => {
      const state = await api.switchDistro(distro);
      setBoot(state);
      bootRef.current = state;
      setTabs(state.tabs);
      setCustomScenarios(state.custom_scenarios || []);
      setSnapshots(state.snapshots || []);
      setPlugins(state.plugins || []);
      setDocsRefreshKey((k) => k + 1);
      const layout = state.workspace_layout;
      setActiveTabId(layout?.active_tab_id || state.tabs[0]?.id || 'tab-1');
      setSplitMode(layout?.split_mode || 'none');
      setSecondaryTabId(layout?.secondary_tab_id || null);
      setExplorerOpen(Boolean(layout?.explorer_open));
      setFocusedPane('primary');
      setVfsRevision(state.vfs_revision || 1);
      setHistories({});
      setActiveLab(null);
      setLabCommandsRun([]);
      setVerification(null);
      applyThemeTokens(state.settings, state.active_distro.accent_color);
      if (redirectToTerminal) {
        notify(`Switched to ${state.active_distro.name} ${state.active_distro.version} (simulated)`);
        setView('terminal');
      }
      void refreshProgress();
      return state;
    },
    [applyThemeTokens, notify, refreshProgress],
  );

  const handleCompleteOnboarding = useCallback(
    async (patch: {
      distro: DistroId;
      experience_level: AppSettings['experience_level'];
      assistant_mode: AssistantMode;
      theme: string;
      accent_color: AppSettings['accent_color'];
      sound_enabled: boolean;
      startLesson: boolean;
    }) => {
      if (!bootRef.current) return;
      let latest = bootRef.current;
      if (patch.distro !== latest.active_distro.id) {
        latest = await handleSwitchDistro(patch.distro, false);
      }
      const nextSettings: AppSettings = {
        ...latest.settings,
        active_distro: patch.distro,
        experience_level: patch.experience_level,
        assistant_mode: patch.assistant_mode,
        theme: patch.theme,
        accent_color: patch.accent_color,
        sound_enabled: patch.sound_enabled,
        onboarding_completed: true,
      };
      await handleSaveSettings(nextSettings);
      setShowOnboarding(false);
      if (patch.startLesson) {
        setSelectedLessonId('l1-intro');
        setAcademyMode('path');
        setView('academy');
      } else {
        setView('terminal');
      }
    },
    [handleSaveSettings, handleSwitchDistro],
  );

  const handleResetVfs = async () => {
    const snap = await api.resetVfs(focusedTabId);
    setTabs((prev) => prev.map((t) => (t.id === focusedTabId ? snap : t)));
    setHistories((h) => ({ ...h, [focusedTabId]: [] }));
    setVfsRevision((r) => r + 1);
    api.listSnapshots().then(setSnapshots).catch(() => {});
    notify(
      boot?.settings.language === 'ar'
        ? 'تمت إعادة ضبط نظام الملفات الافتراضي إلى الحالة النظيفة.'
        : 'Virtual filesystem reset to clean initial state.',
    );
  };

  const handleCreateSnapshot = async (name: string, description: string) => {
    const created = await api.createSnapshot(focusedTabId, name, description);
    setSnapshots((prev) => [created, ...prev.filter((s) => s.id !== created.id)]);
    pushNotification(
      'success',
      boot?.settings.language === 'ar'
        ? `تم حفظ اللقطة: ${created.name}`
        : `Snapshot saved: ${created.name}`,
    );
  };

  const handleQuickSnapshot = async () => {
    try {
      const label = `Quick ${new Date().toLocaleTimeString()}`;
      await handleCreateSnapshot(label, 'Saved from terminal toolbar');
    } catch (e) {
      pushNotification('error', String(e));
    }
  };

  const handleRestoreSnapshot = async (snapshotId: string, label: string) => {
    const state = await api.restoreSnapshot(focusedTabId, snapshotId);
    setBoot(state);
    bootRef.current = state;
    setTabs(state.tabs);
    setSnapshots(state.snapshots || []);
    setCustomScenarios(state.custom_scenarios || []);
    setPlugins(state.plugins || []);
    setVfsRevision(state.vfs_revision || 1);
    setVerification(null);
    setLabCompletedNow(false);
    applyThemeTokens(state.settings, state.active_distro.accent_color);
    notify(
      boot?.settings.language === 'ar'
        ? `تمت استعادة اللقطة: ${label}`
        : `Restored snapshot: ${label}`,
    );
    setView('terminal');
  };

  const handleDeleteSnapshot = async (snapshotId: string) => {
    const updated = await api.deleteSnapshot(snapshotId);
    setSnapshots(updated);
    notify('Snapshot deleted.');
  };

  const handleSaveCustomChallenge = async (challenge: ChallengeScenario) => {
    const list = await api.saveCustomChallenge(challenge);
    setCustomScenarios(list);
    pushNotification('success', `Custom challenge saved: ${challenge.title}`);
    return list;
  };

  const handleDeleteCustomChallenge = async (challengeId: string) => {
    const list = await api.deleteCustomChallenge(challengeId);
    setCustomScenarios(list);
    if (activeLab?.is_scenario && activeLab.item_id === challengeId) {
      setActiveLab(null);
      setLabCommandsRun([]);
      void api.clearActiveLab();
    }
    notify('Custom challenge deleted.');
  };

  const handleExportCustomChallenge = async (challengeId: string) => {
    const raw = await api.exportCustomChallenge(challengeId);
    const blob = new Blob([raw], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${challengeId}.nexshell-challenge.json`;
    a.click();
    URL.revokeObjectURL(url);
    notify(`Exported ${challengeId}.nexshell-challenge.json`);
  };

  const handleImportCustomChallenge = async (rawJson: string) => {
    const imported = await api.importCustomChallenge(rawJson);
    setCustomScenarios((prev) => {
      const exists = prev.some((c) => c.id === imported.id);
      return exists ? prev.map((c) => (c.id === imported.id ? imported : c)) : [...prev, imported];
    });
    pushNotification('success', `Imported custom challenge: ${imported.title}`);
    return imported;
  };

  const handleInstallPlugin = async (rawJson: string) => {
    const updated = await api.installPlugin(rawJson);
    setPlugins(updated);
    setDocsRefreshKey((k) => k + 1);
    pushNotification('success', 'Plugin installed and activated.');
    return updated;
  };

  const handleTogglePlugin = async (pluginId: string, enabled: boolean) => {
    const updated = await api.togglePlugin(pluginId, enabled);
    setPlugins(updated);
    setDocsRefreshKey((k) => k + 1);
    notify(`Plugin ${enabled ? 'enabled' : 'disabled'}.`);
    return updated;
  };

  const handleUninstallPlugin = async (pluginId: string) => {
    const updated = await api.uninstallPlugin(pluginId);
    setPlugins(updated);
    setDocsRefreshKey((k) => k + 1);
    notify('Plugin uninstalled.');
    return updated;
  };

  const handleStartExercise = async (lessonId: string, idx: number, stayInStudio = false) => {
    const lab = await api.startLessonExercise(focusedTabId, lessonId, idx);
    setActiveLab(lab);
    setLabCommandsRun([]);
    setVerification(null);
    setLabCompletedNow(false);
    setVfsRevision((r) => r + 1);
    if (!stayInStudio) setView('terminal');
  };

  const handleStartChallenge = async (lessonId: string, stayInStudio = false) => {
    const lab = await api.startLessonChallenge(focusedTabId, lessonId);
    setActiveLab(lab);
    setLabCommandsRun([]);
    setVerification(null);
    setLabCompletedNow(false);
    setVfsRevision((r) => r + 1);
    if (!stayInStudio) setView('terminal');
  };

  const handleStartScenario = async (scenarioId: string) => {
    const lab = await api.startScenario(focusedTabId, scenarioId);
    setActiveLab(lab);
    setLabCommandsRun([]);
    setVerification(null);
    setLabCompletedNow(false);
    setVfsRevision((r) => r + 1);
    setView('terminal');
  };

  const handleStartTroubleshooting = async (scenarioId: string) => {
    const lab = await api.startTroubleshootingScenario(focusedTabId, scenarioId);
    setActiveLab(lab);
    setLabCommandsRun([]);
    setVerification(null);
    setLabCompletedNow(false);
    setVfsRevision((r) => r + 1);
    setView('terminal');
  };

  const handleStartIncident = async (incidentId: string) => {
    const lab = await api.startIncident(focusedTabId, incidentId);
    setActiveLab(lab);
    setLabCommandsRun([]);
    setVerification(null);
    setLabCompletedNow(false);
    setVfsRevision((r) => r + 1);
    setView('terminal');
  };

  const handleStartDailyMission = async (missionId: string) => {
    const lab = await api.startDailyMission(focusedTabId, missionId);
    setActiveLab(lab);
    setLabCommandsRun([]);
    setVerification(null);
    setLabCompletedNow(false);
    setVfsRevision((r) => r + 1);
    setView('terminal');
  };

  const handleRestoreExitLab = async () => {
    const isTs = Boolean(activeLab?.is_troubleshooting);
    if (isTs) {
      const restored = await api.exitTroubleshootingScenario(focusedTabId, true);
      if (restored) {
        setBoot(restored);
        setTabs(restored.tabs);
        setSnapshots(restored.snapshots);
        setVfsRevision(restored.vfs_revision);
      }
      notify('Pre-lab environment restored.');
    } else {
      void api.clearActiveLab();
    }
    setActiveLab(null);
    setLabCommandsRun([]);
    setVerification(null);
    setLabCompletedNow(false);
  };

  const handleLabHintRevealed = async () => {
    try {
      await api.recordLabHint();
      void refreshProgress();
    } catch {
      // Ignore if lab was closed concurrently
    }
  };

  const handleResetLab = async () => {
    if (!activeLab) return;
    if (activeLab.is_troubleshooting) {
      const lab = await api.resetTroubleshootingScenario(focusedTabId);
      setActiveLab(lab);
      setLabCommandsRun([]);
      setVerification(null);
      setLabCompletedNow(false);
      setVfsRevision((r) => r + 1);
    } else if (activeLab.is_scenario) {
      await handleStartScenario(activeLab.item_id);
    } else if (activeLab.is_challenge) {
      await handleStartChallenge(activeLab.lesson_id, view === 'academy');
    } else {
      const lesson = await api.getLessonDetail(activeLab.lesson_id);
      const idx = Math.max(0, lesson.exercises.findIndex((e) => e.id === activeLab.item_id));
      await handleStartExercise(activeLab.lesson_id, idx, view === 'academy');
    }
    notify('Lab fixture files reset.');
  };

  const handleAssessmentSubmitted = (sub: AssessmentSubmission) => {
    const prevProgress = bootRef.current?.progress;
    setBoot((b) => (b ? { ...b, progress: sub.progress } : b));
    handleProgressDelta(prevProgress, sub.progress, sub.xp_gained);

    if (sub.unlocked_achievements.length > 0) {
      for (const ach of sub.unlocked_achievements) {
        pushNotification('achievement', ach.title, ach.description, 'Achievement');
      }
      playSound('achievement');
    }

    if (sub.passed) {
      pushNotification(
        'success',
        'Lesson Passed',
        `Score: ${sub.score}/${sub.total}`,
        sub.xp_gained > 0 ? `+${sub.xp_gained} XP` : undefined,
      );
      playSound('lesson-complete');
    } else {
      playSound('error');
    }
    void refreshProgress();
  };

  const completedLessons = useMemo(
    () => new Set(progressReport?.completed_lessons || []),
    [progressReport],
  );
  const completedExercises = useMemo(
    () => new Set(progressReport?.completed_exercises || []),
    [progressReport],
  );
  const completedChallenges = useMemo(
    () => new Set(progressReport?.completed_challenges || []),
    [progressReport],
  );
  const passedAssessments = useMemo(
    () => new Set(progressReport?.passed_assessments || []),
    [progressReport],
  );

  const recommendedLesson = useMemo(() => {
    if (!boot) return null;
    for (const lvl of boot.levels) {
      for (const lesson of lvl.lesson_summaries) {
        if (!completedLessons.has(lesson.id)) return lesson;
      }
    }
    for (const tr of boot.tracks) {
      for (const lesson of tr.lesson_summaries) {
        if (!completedLessons.has(lesson.id)) return lesson;
      }
    }
    return boot.levels[0]?.lesson_summaries[0] ?? boot.tracks[0]?.lesson_summaries[0] ?? null;
  }, [boot, completedLessons]);

  const totalLessonsCount = useMemo(() => {
    if (progressReport?.total_lessons) return progressReport.total_lessons;
    if (!boot) return 0;
    const ids = new Set<string>();
    for (const lvl of boot.levels) {
      for (const lesson of lvl.lesson_summaries) ids.add(lesson.id);
    }
    for (const tr of boot.tracks) {
      for (const lesson of tr.lesson_summaries) ids.add(lesson.id);
    }
    return ids.size;
  }, [boot, progressReport]);

  if (bootErr) {
    return (
      <div className="boot-screen">
        <BrandMark size={44} />
        <div className="boot-title" style={{ color: 'var(--danger)' }}>
          Failed to initialize NexShell engine
        </div>
        <pre
          className="boot-sub mono"
          dir="ltr"
          style={{
            whiteSpace: 'pre-wrap',
            background: 'var(--bg-surface)',
            border: '1px solid var(--border-subtle)',
            padding: '10px 14px',
            borderRadius: 'var(--r-md)',
          }}
        >
          {bootErr}
        </pre>
        <Button variant="primary" size="sm" onClick={() => window.location.reload()}>
          <RotateCcw size={13} /> Retry Launch
        </Button>
      </div>
    );
  }

  if (!boot) {
    return (
      <div className="boot-screen">
        <BrandMark size={48} />
        <div className="boot-title">NexShell</div>
        <div className="boot-sub">Initializing isolated Linux environment...</div>
      </div>
    );
  }

  const focusedTab = tabs.find((t) => t.id === focusedTabId) || tabs[0];
  const reduceMotionMode =
    boot.settings.reduced_motion || !boot.settings.animations_enabled ? 'always' : 'user';

  const suspenseFallback = (
    <div className="boot-screen" style={{ minHeight: 240 }}>
      <BrandMark size={28} />
      <span className="boot-sub">Loading workspace...</span>
    </div>
  );

  return (
    <I18nProvider language={boot.settings.language || 'en'}>
      <MotionConfig reducedMotion={reduceMotionMode}>
        <TooltipProvider delayDuration={300}>
          {showOnboarding ? (
            <div className="app-shell">
              <WelcomeView
                mode="onboarding"
                distros={boot.all_distros}
                settings={boot.settings}
                onComplete={handleCompleteOnboarding}
              />
              <NotificationCenter items={notifications} onDismiss={dismissNotification} />
            </div>
          ) : (
            <div className={`app-shell ${immersiveMode ? 'is-immersive' : ''}`}>
              {immersiveMode ? (
                <ImmersiveTopBar
                  activeView={view}
                  activeDistro={boot.active_distro}
                  openTabsCount={tabs.length}
                  progress={boot.progress}
                  soundEnabled={boot.settings.sound_enabled}
                  menuOpen={immersiveMenuOpen}
                  shortcut={boot.settings.immersive_shortcut || 'F11'}
                  onSelectView={setView}
                  onToggleMenu={() => setImmersiveMenuOpen((open) => !open)}
                  onToggleSound={handleToggleSound}
                  onExitImmersive={() => void handleExitImmersive()}
                  onReturnToTerminal={() => setView('terminal')}
                />
              ) : (
                <TitleBar
                  activeDistro={boot.active_distro}
                  allDistros={boot.all_distros}
                  cwd={focusedTab?.cwd || '/'}
                  progress={boot.progress}
                  terminalMode={boot.settings.terminal_mode}
                  assistantMode={boot.settings.assistant_mode}
                  soundEnabled={boot.settings.sound_enabled}
                  language={boot.settings.language || 'en'}
                  immersiveShortcut={boot.settings.immersive_shortcut || 'F11'}
                  onGoHome={() => setView('home')}
                  onSwitchDistro={(id) => void handleSwitchDistro(id)}
                  onTerminalModeChange={handleTerminalModeChange}
                  onModeChange={handleModeChange}
                  onToggleSound={handleToggleSound}
                  onLanguageChange={handleLanguageChange}
                  onOpenDistros={() => setView('distros')}
                  onOpenProgress={() => setView('progress')}
                  onCopyCwd={(path) => {
                    navigator.clipboard?.writeText(path).catch(() => {});
                    notify(`Copied path: ${path}`);
                  }}
                  onEnterImmersive={() => void handleEnterImmersive()}
                  updateState={updateState}
                  onOpenUpdate={() => void handleCheckUpdates(true)}
                  checkingUpdate={checkingUpdate}
                />
              )}

              <div className="app-body">
                {!immersiveMode && (
                  <Sidebar
                    active={view}
                    expanded={sidebarExpanded}
                    onToggleExpanded={handleToggleSidebar}
                    onSelect={setView}
                  />
                )}

                <main className="main-stage">
                  <div key={view} className="stage-motion-wrap stage-fade-in">
                    {view === 'home' &&
                      (immersiveMode ? (
                        <ImmersiveLauncher
                          activeDistro={boot.active_distro}
                          allDistros={boot.all_distros}
                          focusedTab={focusedTab || null}
                          openTabsCount={tabs.length}
                          progress={boot.progress}
                          recommendedLesson={recommendedLesson}
                          totalLessons={totalLessonsCount}
                          terminalMode={boot.settings.terminal_mode}
                          onOpenView={setView}
                          onContinueLesson={(lid) => {
                            setSelectedLessonId(lid);
                            setAcademyMode('path');
                            setView('academy');
                          }}
                          onOpenChallenges={() => {
                            setAcademyMode('challenges');
                            setView('academy');
                          }}
                          onSwitchDistro={(id) => void handleSwitchDistro(id)}
                          onToggleTerminalMode={() =>
                            handleTerminalModeChange(
                              boot.settings.terminal_mode === 'learn' ? 'pro' : 'learn',
                            )
                          }
                          onOpenSystemMenu={() => setImmersiveMenuOpen(true)}
                        />
                      ) : (
                        <WelcomeView
                          mode="home"
                          activeDistro={boot.active_distro}
                          progress={boot.progress}
                          lastTab={focusedTab || null}
                          openTabsCount={tabs.length}
                          recommendedLesson={recommendedLesson}
                          recentAchievements={progressReport?.unlocked_achievements.slice(0, 4) || []}
                          totalLessons={totalLessonsCount}
                          onContinueLesson={(lid) => {
                            setSelectedLessonId(lid);
                            setAcademyMode('path');
                            setView('academy');
                          }}
                          onResumeTerminal={() => setView('terminal')}
                          onOpenChallenges={() => {
                            setAcademyMode('challenges');
                            setView('academy');
                          }}
                          onOpenPlayground={() => setView('playground')}
                          onOpenDocs={() => setView('commands')}
                          onStartDailyMission={(mid) => void handleStartDailyMission(mid)}
                          onEnterImmersive={() => void handleEnterImmersive()}
                        />
                      ))}

                    {view === 'terminal' && (
                      <TerminalWorkspace
                        tabs={tabs}
                        workspaces={workspaces}
                        activeWorkspaceId={activeWorkspaceId}
                        splitRatio={splitRatio}
                        allDistros={boot.all_distros}
                        activeTabId={activeTabId}
                        focusedPane={focusedPane}
                        splitMode={splitMode}
                        secondaryTabId={secondaryTabId}
                        explorerOpen={explorerOpen}
                        visualizerOpen={visualizerOpen}
                        traces={tracesByTab[focusedTabId]}
                        reducedMotion={boot.settings.reduced_motion}
                        vfsRevision={vfsRevision}
                        renamingTabId={renamingTabId}
                        histories={histories}
                        distro={boot.active_distro}
                        terminalMode={boot.settings.terminal_mode}
                        assistantMode={boot.settings.assistant_mode}
                        errorMode={boot.settings.error_mode}
                        cursorStyle={boot.settings.cursor_style || 'bar'}
                        ghostOpacity={boot.settings.ghost_opacity ?? 0.42}
                        activeLab={activeLab}
                        labCommandsRun={labCommandsRun}
                        verification={verification}
                        labCompletedNow={labCompletedNow}
                        prefillCommand={prefillCommand}
                        onConsumePrefill={() => setPrefillCommand(null)}
                        onSelectTab={setActiveTabId}
                        onSelectSecondaryTab={setSecondaryTabId}
                        onFocusPane={setFocusedPane}
                        onCreateTab={() => void handleCreateTab()}
                        onDuplicateTab={(id) => void handleDuplicateTab(id)}
                        onCloseTab={(id) => void handleCloseTab(id)}
                        onStartRenameTab={setRenamingTabId}
                        onCancelRenameTab={() => setRenamingTabId(null)}
                        onRenameTab={(id, title) => void handleRenameTab(id, title)}
                        onCreateWorkspace={() => void handleCreateWorkspace()}
                        onSwitchWorkspace={(wid) => void handleSwitchWorkspace(wid)}
                        onRenameWorkspace={(wid, name) => void handleRenameWorkspace(wid, name)}
                        onDeleteWorkspace={(wid) => void handleDeleteWorkspace(wid)}
                        onSplitRatioChange={setSplitRatio}
                        onToggleSplit={(mode) => void handleToggleSplit(mode)}
                        onCloseSplit={() => {
                          setSplitMode('none');
                          setFocusedPane('primary');
                        }}
                        onToggleExplorer={() => setExplorerOpen((v) => !v)}
                        onToggleVisualizer={() =>
                          setVisualizerOpen((v) => {
                            const next = !v;
                            visualizerOpenRef.current = next;
                            return next;
                          })
                        }
                        onVfsMutated={(rev) => setVfsRevision(rev)}
                        onExecute={handleExecute}
                        onClearTab={(id) => setHistories((h) => ({ ...h, [id]: [] }))}
                        onQuickSnapshot={() => void handleQuickSnapshot()}
                        onResetVfs={() => void handleResetVfs()}
                        onResetLab={() => void handleResetLab()}
                        onRestoreExitLab={() => void handleRestoreExitLab()}
                        onCloseLab={() => {
                          if (activeLab?.is_troubleshooting) {
                            void api.exitTroubleshootingScenario(focusedTabId, false);
                          } else {
                            void api.clearActiveLab();
                          }
                          setActiveLab(null);
                          setLabCommandsRun([]);
                          setVerification(null);
                          setLabCompletedNow(false);
                        }}
                        onOpenLesson={(lid) => {
                          setSelectedLessonId(lid);
                          setAcademyMode('path');
                          setView('academy');
                        }}
                        onOpenChallenges={() => {
                          setAcademyMode('challenges');
                          setView('academy');
                        }}
                        onHintRevealed={() => void handleLabHintRevealed()}
                        onAssistantModeChange={handleModeChange}
                        onToggleErrorMode={handleToggleErrorMode}
                        notify={notify}
                      />
                    )}

                    {view === 'academy' && focusedTab && (
                      <AcademyView
                        levels={boot.levels}
                        tracks={boot.tracks}
                        scenarios={boot.scenarios}
                        customScenarios={customScenarios}
                        troubleshootingScenarios={boot.troubleshooting_scenarios ?? []}
                        initialLessonId={selectedLessonId}
                        initialMode={academyMode}
                        progress={boot.progress}
                        focusedTab={focusedTab}
                        distro={boot.active_distro}
                        terminalMode={boot.settings.terminal_mode}
                        assistantMode={boot.settings.assistant_mode}
                        errorMode={boot.settings.error_mode}
                        cursorStyle={boot.settings.cursor_style || 'bar'}
                        ghostOpacity={boot.settings.ghost_opacity ?? 0.42}
                        histories={histories}
                        activeLab={activeLab}
                        labCommandsRun={labCommandsRun}
                        verification={verification}
                        labCompletedNow={labCompletedNow}
                        completedLessons={completedLessons}
                        completedExercises={completedExercises}
                        completedChallenges={completedChallenges}
                        passedAssessments={passedAssessments}
                        retentionReviewsEnabled={boot.settings.retention_reviews_enabled !== false}
                        onStartExercise={(lid, idx, stayInStudio) =>
                          handleStartExercise(lid, idx, stayInStudio)
                        }
                        onStartChallenge={(lid, stayInStudio) =>
                          handleStartChallenge(lid, stayInStudio)
                        }
                        onStartScenario={(sid) => void handleStartScenario(sid)}
                        onStartTroubleshooting={(sid) => void handleStartTroubleshooting(sid)}
                        onStartIncident={(iid) => void handleStartIncident(iid)}
                        onStartDailyMission={(mid) => void handleStartDailyMission(mid)}
                        onExecute={handleExecute}
                        onClearTab={(id) => setHistories((h) => ({ ...h, [id]: [] }))}
                        onToggleErrorMode={handleToggleErrorMode}
                        onAssistantModeChange={handleModeChange}
                        onSaveCustomChallenge={handleSaveCustomChallenge}
                        onDeleteCustomChallenge={handleDeleteCustomChallenge}
                        onExportCustomChallenge={handleExportCustomChallenge}
                        onImportCustomChallenge={handleImportCustomChallenge}
                        onAssessmentSubmitted={handleAssessmentSubmitted}
                        onRetentionProgress={(p, unlocked) => {
                          const prev = bootRef.current?.progress;
                          setBoot((b) => (b ? { ...b, progress: p } : b));
                          handleProgressDelta(prev, p, 0);
                          if (unlocked.length > 0) {
                            for (const ach of unlocked) {
                              pushNotification('achievement', ach.title, ach.description, 'Achievement');
                            }
                            playSound('achievement');
                          }
                          void refreshProgress();
                        }}
                        onConsumeInitialLesson={() => setSelectedLessonId(null)}
                        notify={notify}
                      />
                    )}

                    {view === 'commands' && (
                      <Suspense fallback={suspenseFallback}>
                        <CommandLibrary
                          mastery={progressReport?.mastery || []}
                          tracks={boot.tracks}
                          plugins={plugins}
                          refreshKey={docsRefreshKey}
                          onTryCommand={(cmd) => {
                            setPrefillCommand(cmd);
                            setView('terminal');
                          }}
                          onOpenLesson={(lid) => {
                            setSelectedLessonId(lid);
                            setAcademyMode('path');
                            setView('academy');
                          }}
                        />
                      </Suspense>
                    )}

                    {view === 'progress' && (
                      <Suspense fallback={suspenseFallback}>
                        <ProgressView
                          report={progressReport}
                          onOpenLesson={(lid) => {
                            setSelectedLessonId(lid);
                            setAcademyMode('path');
                            setView('academy');
                          }}
                          onLaunchScenario={(sid) => void handleStartScenario(sid)}
                          onTryCommand={(cmd) => {
                            setPrefillCommand(cmd);
                            setView('terminal');
                          }}
                          onOpenPlayground={() => setView('playground')}
                          onOpenRetentionReview={() => {
                            setSelectedLessonId(null);
                            setAcademyMode('review');
                            setView('academy');
                          }}
                          onOpenTroubleshooting={(sid) => void handleStartTroubleshooting(sid)}
                          onSelectTitle={(title) => {
                            void api
                              .setUserTitle(title)
                              .then((summary) => {
                                setBoot((b) => (b ? { ...b, progress: summary } : b));
                                void refreshProgress();
                                notify(`Title set to: ${summary.active_title || summary.level_title}`);
                              })
                              .catch((err) => notify(String(err)));
                          }}
                        />
                      </Suspense>
                    )}

                    {view === 'playground' && focusedTab && (
                      <Suspense fallback={suspenseFallback}>
                        <BashPlaygroundView
                          tabId={focusedTab.id}
                          homeDir={`/home/${focusedTab.user || boot.active_distro.default_user}`}
                          vfsRevision={vfsRevision}
                          onVfsMutated={(rev) => setVfsRevision(rev)}
                          onProgressUpdated={(p, unlocked) => {
                            const prev = bootRef.current?.progress;
                            setBoot((b) => (b ? { ...b, progress: p } : b));
                            handleProgressDelta(prev, p, 0);
                            if (unlocked.length > 0) {
                              for (const ach of unlocked) {
                                pushNotification('achievement', ach.title, ach.description, 'Achievement');
                              }
                              playSound('achievement');
                            }
                            void refreshProgress();
                          }}
                          onOpenInTerminal={(cmd) => {
                            setPrefillCommand(cmd);
                            setView('terminal');
                          }}
                          notify={notify}
                        />
                      </Suspense>
                    )}

                    {view === 'monitor' && focusedTab && (
                      <Suspense fallback={suspenseFallback}>
                        <SystemMonitorView
                          tabId={focusedTab.id}
                          vfsRevision={vfsRevision}
                          onVfsMutated={(rev) => setVfsRevision(rev)}
                          onTryCommand={(cmd) => {
                            setPrefillCommand(cmd);
                            setView('terminal');
                          }}
                          notify={notify}
                        />
                      </Suspense>
                    )}

                    {view === 'software' && focusedTab && (
                      <Suspense fallback={suspenseFallback}>
                        <SoftwareCenterView
                          tabId={focusedTab.id}
                          distroId={boot.active_distro.id}
                          vfsRevision={vfsRevision}
                          onVfsMutated={(rev) => setVfsRevision(rev)}
                          onRunInTerminal={(cmd) => {
                            setPrefillCommand(cmd);
                            setView('terminal');
                          }}
                          notify={notify}
                        />
                      </Suspense>
                    )}

                    {view === 'labs' && focusedTab && (
                      <Suspense fallback={suspenseFallback}>
                        <LabsHubView
                          tabId={focusedTab.id}
                          distroId={boot.active_distro.id}
                          vfsRevision={vfsRevision}
                          onVfsMutated={(rev) => setVfsRevision(rev)}
                          onRunInTerminal={(cmd) => {
                            setPrefillCommand(cmd);
                            setView('terminal');
                          }}
                          notify={notify}
                        />
                      </Suspense>
                    )}

                    {view === 'distros' && (
                      <Suspense fallback={suspenseFallback}>
                        <DistroSelector
                          distros={boot.all_distros}
                          activeId={boot.active_distro.id}
                          snapshots={snapshots}
                          onSwitch={(id) => void handleSwitchDistro(id)}
                          onResetVfs={() => void handleResetVfs()}
                          onCreateSnapshot={handleCreateSnapshot}
                          onRestoreSnapshot={handleRestoreSnapshot}
                          onDeleteSnapshot={handleDeleteSnapshot}
                          onOpenLesson={(lid) => {
                            setSelectedLessonId(lid);
                            setAcademyMode('path');
                            setView('academy');
                          }}
                          onStartScenario={(sid) => void handleStartScenario(sid)}
                          notify={notify}
                        />
                      </Suspense>
                    )}

                    {view === 'settings' && (
                      <Suspense fallback={suspenseFallback}>
                        <SettingsView
                          settings={boot.settings}
                          appVersion={boot.app_version}
                          repo={boot.repo}
                          dataDir={boot.data_dir}
                          plugins={plugins}
                          pluginApiVersion={boot.plugin_api_version || '1.0'}
                          immersiveMode={immersiveMode}
                          onToggleImmersive={handleToggleImmersive}
                          onSaveSettings={(s) => void handleSaveSettings(s)}
                          onResetVfs={() => void handleResetVfs()}
                          onCheckUpdates={() => void handleCheckUpdates(true)}
                          onProgressImported={() => void refreshProgress()}
                          onInstallPlugin={handleInstallPlugin}
                          onTogglePlugin={handleTogglePlugin}
                          onUninstallPlugin={handleUninstallPlugin}
                          onTryCommand={(cmd) => {
                            setPrefillCommand(cmd);
                            setView('terminal');
                          }}
                          onReplayOnboarding={() => setShowOnboarding(true)}
                          notify={notify}
                        />
                      </Suspense>
                    )}
                  </div>
                </main>
              </div>

              {immersiveMode && (
                <ImmersiveFooterBar
                  activeView={view}
                  activeDistro={boot.active_distro}
                  cwd={focusedTab?.cwd || '/'}
                  openTabsCount={tabs.length}
                  terminalMode={boot.settings.terminal_mode}
                  shortcut={boot.settings.immersive_shortcut || 'F11'}
                />
              )}

              {immersiveMode && (
                <ImmersiveSystemMenu
                  open={immersiveMenuOpen}
                  activeView={view}
                  activeDistro={boot.active_distro}
                  allDistros={boot.all_distros}
                  terminalMode={boot.settings.terminal_mode}
                  assistantMode={boot.settings.assistant_mode}
                  soundEnabled={boot.settings.sound_enabled}
                  language={boot.settings.language || 'en'}
                  reducedMotion={Boolean(boot.settings.reduced_motion)}
                  shortcut={boot.settings.immersive_shortcut || 'F11'}
                  onClose={() => setImmersiveMenuOpen(false)}
                  onSelectView={setView}
                  onSwitchDistro={(id) => void handleSwitchDistro(id)}
                  onTerminalModeChange={handleTerminalModeChange}
                  onAssistantModeChange={handleModeChange}
                  onToggleSound={handleToggleSound}
                  onLanguageChange={handleLanguageChange}
                  onToggleReducedMotion={handleToggleReducedMotion}
                  onExitImmersive={() => void handleExitImmersive()}
                />
              )}

              {immersiveMode && showImmersiveBoot && (
                <ImmersiveBootOverlay
                  activeDistro={boot.active_distro}
                  openTabsCount={tabs.length}
                  workspacesCount={Math.max(1, workspaces?.length ?? 0)}
                  vfsRevision={vfsRevision}
                  progress={boot.progress}
                  reducedMotion={Boolean(boot.settings.reduced_motion)}
                  onComplete={() => setShowImmersiveBoot(false)}
                />
              )}

              <LevelUpBanner
                event={levelUpEvent}
                onDismiss={() => setLevelUpEvent(null)}
                onOpenProgress={() => setView('progress')}
              />

              <Suspense fallback={null}>
                {updateModalOpen && (
                  <UpdateModal
                    open={updateModalOpen}
                    checking={checkingUpdate}
                    updateState={updateState}
                    onClose={() => setUpdateModalOpen(false)}
                    onRecheck={() => void handleCheckUpdates(true)}
                    onApply={() => api.applyAvailableUpdate()}
                  />
                )}
              </Suspense>

              <NotificationCenter items={notifications} onDismiss={dismissNotification} />
            </div>
          )}
        </TooltipProvider>
      </MotionConfig>
    </I18nProvider>
  );
}
