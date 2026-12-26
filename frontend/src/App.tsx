import { useCallback, useEffect, useState } from 'react';
import { api } from './api/bridge';
import type {
  ActiveLab,
  AppSettings,
  AssessmentSubmission,
  AssistantMode,
  BootstrapState,
  ChallengeScenario,
  DistroId,
  InstalledPlugin,
  ProgressReport,
  SnapshotMeta,
  SplitMode,
  TabSnapshot,
  TerminalMode,
  UiLanguage,
  UpdateCheckResponse,
  VerificationReport,
} from './api/types';
import { I18nProvider } from './i18n/context';
import { Sidebar, type NavView } from './components/Sidebar';
import { TitleBar } from './components/TitleBar';
import { TerminalWorkspace } from './components/terminal/TerminalWorkspace';
import type { HistoryEntry } from './components/terminal/TerminalPane';
import { AcademyView, type AcademyMode } from './components/academy/AcademyView';
import { CommandLibrary } from './components/reference/CommandLibrary';
import { ProgressView } from './components/progress/ProgressView';
import { DistroSelector } from './components/distro/DistroSelector';
import { SettingsView } from './components/settings/SettingsView';
import { BashPlaygroundView } from './components/playground/BashPlaygroundView';
import { UpdateModal } from './components/updater/UpdateModal';

export default function App() {
  const [boot, setBoot] = useState<BootstrapState | null>(null);
  const [bootErr, setBootErr] = useState<string | null>(null);
  const [view, setView] = useState<NavView>('terminal');
  const [academyMode, setAcademyMode] = useState<AcademyMode>('tracks');
  const [tabs, setTabs] = useState<TabSnapshot[]>([]);
  const [activeTabId, setActiveTabId] = useState<string>('tab-1');
  const [focusedPane, setFocusedPane] = useState<'primary' | 'secondary'>('primary');
  const [splitMode, setSplitMode] = useState<SplitMode>('none');
  const [secondaryTabId, setSecondaryTabId] = useState<string | null>(null);
  const [explorerOpen, setExplorerOpen] = useState(false);
  const [vfsRevision, setVfsRevision] = useState(1);
  const [renamingTabId, setRenamingTabId] = useState<string | null>(null);
  const [histories, setHistories] = useState<Record<string, HistoryEntry[]>>({});
  const [entrySeq, setEntrySeq] = useState(1);

  const [customScenarios, setCustomScenarios] = useState<ChallengeScenario[]>([]);
  const [snapshots, setSnapshots] = useState<SnapshotMeta[]>([]);
  const [plugins, setPlugins] = useState<InstalledPlugin[]>([]);
  const [docsRefreshKey, setDocsRefreshKey] = useState(0);

  const [activeLab, setActiveLab] = useState<ActiveLab | null>(null);
  const [verification, setVerification] = useState<VerificationReport | null>(null);
  const [labCompletedNow, setLabCompletedNow] = useState(false);
  const [selectedLessonId, setSelectedLessonId] = useState<string | null>(null);
  const [prefillCommand, setPrefillCommand] = useState<string | null>(null);

  const [progressReport, setProgressReport] = useState<ProgressReport | null>(null);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);
  const [updateState, setUpdateState] = useState<UpdateCheckResponse | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [toasts, setToasts] = useState<{ id: number; text: string }[]>([]);

  const notify = useCallback((text: string) => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t.slice(-3), { id, text }]);
    window.setTimeout(() => {
      setToasts((t) => t.filter((x) => x.id !== id));
    }, 3600);
  }, []);

  const applyThemeTokens = (settings: AppSettings, distroAccent: string) => {
    document.body.setAttribute('data-theme', settings.theme);
    const lang = settings.language || 'en';
    document.documentElement.lang = lang;
    document.documentElement.dir = lang === 'ar' ? 'rtl' : 'ltr';
    document.documentElement.style.setProperty('--distro-accent', distroAccent);
    document.documentElement.style.setProperty('--term-font-size', `${settings.font_size}px`);
    document.documentElement.style.setProperty('--term-line-height', String(settings.line_height));
  };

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
    } finally {
      setCheckingUpdate(false);
    }
  }, []);

  useEffect(() => {
    api
      .getBootstrapState()
      .then((state) => {
        setBoot(state);
        setTabs(state.tabs);
        setCustomScenarios(state.custom_scenarios || []);
        setSnapshots(state.snapshots || []);
        setPlugins(state.plugins || []);
        const layout = state.workspace_layout;
        setActiveTabId(layout?.active_tab_id || state.tabs[0]?.id || 'tab-1');
        setSplitMode(layout?.split_mode || 'none');
        setSecondaryTabId(layout?.secondary_tab_id || null);
        setExplorerOpen(Boolean(layout?.explorer_open));
        setVfsRevision(state.vfs_revision || 1);
        setActiveLab(state.active_lab);
        applyThemeTokens(state.settings, state.active_distro.accent_color);
        void refreshProgress();
        if (state.settings.auto_check_updates) {
          void handleCheckUpdates(false);
        }
      })
      .catch((e) => setBootErr(String(e)));
  }, [refreshProgress, handleCheckUpdates]);

  // Persist workspace layout changes after bootstrap completes
  useEffect(() => {
    if (!boot) return;
    void api
      .saveWorkspaceLayout({
        active_tab_id: activeTabId,
        split_mode: splitMode,
        secondary_tab_id: secondaryTabId,
        explorer_open: explorerOpen,
      })
      .catch(() => {});
  }, [boot, activeTabId, splitMode, secondaryTabId, explorerOpen]);

  const focusedTabId =
    focusedPane === 'secondary' && splitMode !== 'none' && secondaryTabId
      ? secondaryTabId
      : activeTabId;

  const handleCreateTab = useCallback(async () => {
    const newTab = await api.createTab();
    setTabs((prev) => [...prev, newTab]);
    if (splitMode !== 'none' && !secondaryTabId) {
      setSecondaryTabId(newTab.id);
      setFocusedPane('secondary');
    } else {
      setActiveTabId(newTab.id);
      setFocusedPane('primary');
    }
  }, [splitMode, secondaryTabId]);

  const handleCloseTab = useCallback(
    async (tabId: string) => {
      try {
        const remaining = await api.closeTab(tabId);
        setTabs(remaining);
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
        notify(String(e));
      }
    },
    [activeTabId, secondaryTabId, notify],
  );

  const handleRenameTab = useCallback(
    async (tabId: string, title: string) => {
      try {
        const updated = await api.renameTab(tabId, title);
        setTabs((prev) => prev.map((t) => (t.id === tabId ? updated : t)));
      } catch (e) {
        notify(String(e));
      }
    },
    [notify],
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
        setSecondaryTabId(secondaryTabId && secondaryTabId !== activeTabId ? secondaryTabId : other.id);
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
    [refreshProgress],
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
      notify(mode === 'pro' ? 'Pro Mode enabled (minimal terminal, full autocomplete)' : 'Learn Mode enabled');
    },
    [boot, handleSaveSettings, notify],
  );

  const handleToggleErrorMode = useCallback(() => {
    if (!boot) return;
    const next = boot.settings.error_mode === 'educational' ? 'standard' : 'educational';
    void handleSaveSettings({ ...boot.settings, error_mode: next });
    notify(next === 'standard' ? 'Standard Linux errors enabled' : 'Educational error explanations enabled');
  }, [boot, handleSaveSettings, notify]);

  const handleLanguageChange = useCallback(
    (language: UiLanguage) => {
      if (!boot) return;
      void handleSaveSettings({ ...boot.settings, language });
      notify(language === 'ar' ? 'تم تبديل لغة الواجهة إلى العربية.' : 'Interface language switched to English.');
    },
    [boot, handleSaveSettings, notify],
  );

  // Global keyboard shortcuts
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inEditable =
        target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT');

      if (e.ctrlKey && !e.shiftKey && !e.altKey) {
        const map: Record<string, NavView> = {
          '1': 'terminal',
          '2': 'academy',
          '3': 'commands',
          '4': 'progress',
          '5': 'distros',
          '6': 'settings',
          '7': 'playground',
        };
        if (map[e.key]) {
          e.preventDefault();
          setView(map[e.key]);
          return;
        }
        if (e.key === 'b' || e.key === 'B') {
          e.preventDefault();
          setExplorerOpen((v) => !v);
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
          void handleCloseTab(focusedTabId);
        } else if (k === 'd') {
          e.preventDefault();
          void handleToggleSplit('vertical');
        } else if (k === 'h') {
          e.preventDefault();
          void handleToggleSplit('horizontal');
        } else if (k === 'e') {
          e.preventDefault();
          setExplorerOpen((v) => !v);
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
    activeTabId,
    focusedTabId,
    splitMode,
    secondaryTabId,
    tabs,
    view,
    renamingTabId,
    boot,
    handleCreateTab,
    handleCloseTab,
    handleToggleSplit,
    handleTerminalModeChange,
  ]);

  const handleExecute = async (tabId: string, command: string) => {
    const currentTab = tabs.find((t) => t.id === tabId);
    const prevPrompt = currentTab?.prompt || '$ ';
    const res = await api.executeCommand(tabId, command);

    if (res.exec.cleared) {
      setHistories((h) => ({ ...h, [tabId]: [] }));
    } else {
      const entry: HistoryEntry = {
        id: entrySeq,
        prompt: prevPrompt,
        command,
        stdout: res.exec.stdout,
        stderr: res.exec.stderr,
        exitCode: res.exec.exit_code,
        diagnosis: res.diagnosis,
      };
      setEntrySeq((n) => n + 1);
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

    setTabs((prev) =>
      prev.map((t) => {
        if (t.id !== tabId) return t;
        const autoTitle = `${boot?.active_distro.name || 'Linux'} — ${res.exec.cwd.split('/').filter(Boolean).pop() || '/'}`;
        return {
          ...t,
          cwd: res.exec.cwd,
          prompt: res.exec.prompt,
          user: res.exec.user,
          history: t.history[t.history.length - 1] === command ? t.history : [...t.history, command],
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
      notify(
        boot?.settings.language === 'ar'
          ? `تم إنشاء لقطة أمان تلقائية قبل \`${cmdLabel}\``
          : `Auto-snapshot created before \`${cmdLabel}\``,
      );
    }
    if (res.verification) setVerification(res.verification);
    if (res.lab_completed_now) {
      setLabCompletedNow(true);
      notify(`Lab completed! +${res.xp_gained} XP`);
    }
    for (const ach of res.unlocked_achievements) {
      notify(`Achievement unlocked: ${ach.title}`);
    }
    void refreshProgress();
    return { verification: res.verification };
  };

  const handleSwitchDistro = async (distro: DistroId) => {
    const state = await api.switchDistro(distro);
    setBoot(state);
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
    setVerification(null);
    applyThemeTokens(state.settings, state.active_distro.accent_color);
    notify(`Switched to ${state.active_distro.name} ${state.active_distro.version} (simulated)`);
    setView('terminal');
    void refreshProgress();
  };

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
    notify(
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
      notify(String(e));
    }
  };

  const handleRestoreSnapshot = async (snapshotId: string, label: string) => {
    const state = await api.restoreSnapshot(focusedTabId, snapshotId);
    setBoot(state);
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
    notify(`Custom challenge saved: ${challenge.title}`);
    return list;
  };

  const handleDeleteCustomChallenge = async (challengeId: string) => {
    const list = await api.deleteCustomChallenge(challengeId);
    setCustomScenarios(list);
    if (activeLab?.is_scenario && activeLab.item_id === challengeId) {
      setActiveLab(null);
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
    notify(`Imported custom challenge: ${imported.title}`);
    return imported;
  };

  const handleInstallPlugin = async (rawJson: string) => {
    const updated = await api.installPlugin(rawJson);
    setPlugins(updated);
    setDocsRefreshKey((k) => k + 1);
    notify('Plugin installed and activated.');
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

  const handleStartExercise = async (lessonId: string, idx: number) => {
    const lab = await api.startLessonExercise(focusedTabId, lessonId, idx);
    setActiveLab(lab);
    setVerification(null);
    setLabCompletedNow(false);
    setVfsRevision((r) => r + 1);
    setView('terminal');
  };

  const handleStartChallenge = async (lessonId: string) => {
    const lab = await api.startLessonChallenge(focusedTabId, lessonId);
    setActiveLab(lab);
    setVerification(null);
    setLabCompletedNow(false);
    setVfsRevision((r) => r + 1);
    setView('terminal');
  };

  const handleStartScenario = async (scenarioId: string) => {
    const lab = await api.startScenario(focusedTabId, scenarioId);
    setActiveLab(lab);
    setVerification(null);
    setLabCompletedNow(false);
    setVfsRevision((r) => r + 1);
    setView('terminal');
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
    if (activeLab.is_scenario) {
      await handleStartScenario(activeLab.item_id);
    } else if (activeLab.is_challenge) {
      await handleStartChallenge(activeLab.lesson_id);
    } else {
      const lesson = await api.getLessonDetail(activeLab.lesson_id);
      const idx = Math.max(0, lesson.exercises.findIndex((e) => e.id === activeLab.item_id));
      await handleStartExercise(activeLab.lesson_id, idx);
    }
    notify('Lab fixture files reset.');
  };

  const handleAssessmentSubmitted = (sub: AssessmentSubmission) => {
    setBoot((b) => (b ? { ...b, progress: sub.progress } : b));
    for (const ach of sub.unlocked_achievements) {
      notify(`Achievement unlocked: ${ach.title}`);
    }
    if (sub.passed) notify(`Lesson passed! +${sub.xp_gained} XP`);
    void refreshProgress();
  };

  if (bootErr) {
    return (
      <div style={{ padding: 40, color: 'var(--danger)' }}>
        <h2>Failed to initialize NexShell engine</h2>
        <pre style={{ marginTop: 12 }}>{bootErr}</pre>
      </div>
    );
  }

  if (!boot) {
    return (
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', height: '100%', color: 'var(--text-muted)' }}>
        Booting NexShell virtual environment...
      </div>
    );
  }

  const focusedTab = tabs.find((t) => t.id === focusedTabId) || tabs[0];
  const completedLessons = new Set(progressReport?.completed_lessons || []);
  const completedExercises = new Set(progressReport?.completed_exercises || []);
  const completedChallenges = new Set(progressReport?.completed_challenges || []);
  const passedAssessments = new Set(progressReport?.passed_assessments || []);

  return (
    <I18nProvider language={boot.settings.language || 'en'}>
      <div className="app-shell">
        <TitleBar
          activeDistro={boot.active_distro}
          cwd={focusedTab?.cwd || '/'}
          progress={boot.progress}
          terminalMode={boot.settings.terminal_mode}
          assistantMode={boot.settings.assistant_mode}
          language={boot.settings.language || 'en'}
          onTerminalModeChange={handleTerminalModeChange}
          onModeChange={handleModeChange}
          onLanguageChange={handleLanguageChange}
          onOpenDistros={() => setView('distros')}
          onOpenProgress={() => setView('progress')}
          updateState={updateState}
          onOpenUpdate={() => void handleCheckUpdates(true)}
          checkingUpdate={checkingUpdate}
        />

        <div className="app-body">
          <Sidebar active={view} onSelect={setView} />

          <main className="main-stage">
            {view === 'terminal' && (
              <TerminalWorkspace
                tabs={tabs}
                activeTabId={activeTabId}
                focusedPane={focusedPane}
                splitMode={splitMode}
                secondaryTabId={secondaryTabId}
                explorerOpen={explorerOpen}
                vfsRevision={vfsRevision}
                renamingTabId={renamingTabId}
                histories={histories}
                distro={boot.active_distro}
                terminalMode={boot.settings.terminal_mode}
                assistantMode={boot.settings.assistant_mode}
                errorMode={boot.settings.error_mode}
                activeLab={activeLab}
                verification={verification}
                labCompletedNow={labCompletedNow}
                prefillCommand={prefillCommand}
                onConsumePrefill={() => setPrefillCommand(null)}
                onSelectTab={setActiveTabId}
                onSelectSecondaryTab={setSecondaryTabId}
                onFocusPane={setFocusedPane}
                onCreateTab={() => void handleCreateTab()}
                onCloseTab={(id) => void handleCloseTab(id)}
                onStartRenameTab={setRenamingTabId}
                onCancelRenameTab={() => setRenamingTabId(null)}
                onRenameTab={(id, title) => void handleRenameTab(id, title)}
                onToggleSplit={(mode) => void handleToggleSplit(mode)}
                onCloseSplit={() => {
                  setSplitMode('none');
                  setFocusedPane('primary');
                }}
                onToggleExplorer={() => setExplorerOpen((v) => !v)}
                onVfsMutated={(rev) => setVfsRevision(rev)}
                onExecute={handleExecute}
                onClearTab={(id) => setHistories((h) => ({ ...h, [id]: [] }))}
                onQuickSnapshot={() => void handleQuickSnapshot()}
                onResetVfs={() => void handleResetVfs()}
                onResetLab={() => void handleResetLab()}
                onCloseLab={() => {
                  setActiveLab(null);
                  void api.clearActiveLab();
                }}
                onOpenLesson={(lid) => {
                  setSelectedLessonId(lid);
                  setAcademyMode('tracks');
                  setView('academy');
                }}
                onOpenChallenges={() => {
                  setAcademyMode('challenges');
                  setView('academy');
                }}
                onHintRevealed={() => void handleLabHintRevealed()}
                onToggleErrorMode={handleToggleErrorMode}
                notify={notify}
              />
            )}

            {view === 'academy' && (
              <AcademyView
                levels={boot.levels}
                tracks={boot.tracks}
                scenarios={boot.scenarios}
                customScenarios={customScenarios}
                initialLessonId={selectedLessonId}
                initialMode={academyMode}
                completedLessons={completedLessons}
                completedExercises={completedExercises}
                completedChallenges={completedChallenges}
                passedAssessments={passedAssessments}
                onStartExercise={(lid, idx) => void handleStartExercise(lid, idx)}
                onStartChallenge={(lid) => void handleStartChallenge(lid)}
                onStartScenario={(sid) => void handleStartScenario(sid)}
                onSaveCustomChallenge={handleSaveCustomChallenge}
                onDeleteCustomChallenge={handleDeleteCustomChallenge}
                onExportCustomChallenge={handleExportCustomChallenge}
                onImportCustomChallenge={handleImportCustomChallenge}
                onAssessmentSubmitted={handleAssessmentSubmitted}
                notify={notify}
              />
            )}

            {view === 'commands' && (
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
                  setAcademyMode('tracks');
                  setView('academy');
                }}
              />
            )}

            {view === 'progress' && (
              <ProgressView
                report={progressReport}
                onOpenLesson={(lid) => {
                  setSelectedLessonId(lid);
                  setAcademyMode('tracks');
                  setView('academy');
                }}
                onLaunchScenario={(sid) => void handleStartScenario(sid)}
                onTryCommand={(cmd) => {
                  setPrefillCommand(cmd);
                  setView('terminal');
                }}
                onOpenPlayground={() => setView('playground')}
              />
            )}

            {view === 'playground' && focusedTab && (
              <BashPlaygroundView
                tabId={focusedTab.id}
                homeDir={`/home/${focusedTab.user || boot.active_distro.default_user}`}
                vfsRevision={vfsRevision}
                onVfsMutated={(rev) => setVfsRevision(rev)}
                onProgressUpdated={(p, unlocked) => {
                  setBoot((b) => (b ? { ...b, progress: p } : b));
                  for (const ach of unlocked) {
                    notify(`Achievement unlocked: ${ach.title}`);
                  }
                  void refreshProgress();
                }}
                onOpenInTerminal={(cmd) => {
                  setPrefillCommand(cmd);
                  setView('terminal');
                }}
                notify={notify}
              />
            )}

            {view === 'distros' && (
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
                  setAcademyMode('tracks');
                  setView('academy');
                }}
                onStartScenario={(sid) => void handleStartScenario(sid)}
                notify={notify}
              />
            )}

            {view === 'settings' && (
              <SettingsView
                settings={boot.settings}
                appVersion={boot.app_version}
                repo={boot.repo}
                dataDir={boot.data_dir}
                plugins={plugins}
                pluginApiVersion={boot.plugin_api_version || '1.0'}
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
                notify={notify}
              />
            )}
          </main>
        </div>

        <UpdateModal
          open={updateModalOpen}
          checking={checkingUpdate}
          updateState={updateState}
          onClose={() => setUpdateModalOpen(false)}
          onRecheck={() => void handleCheckUpdates(true)}
          onApply={() => api.applyAvailableUpdate()}
        />

        <div className="toast-stack">
          {toasts.map((t) => (
            <div key={t.id} className="toast">{t.text}</div>
          ))}
        </div>
      </div>
    </I18nProvider>
  );
}
