import React, { useCallback, useMemo, useRef, useState } from 'react';
import {
  Camera,
  Check,
  ChevronDown,
  Columns2,
  Copy,
  FolderTree,
  MoreHorizontal,
  Pencil,
  Plus,
  RotateCcw,
  Rows2,
  Trash2,
  Workflow,
  X,
} from 'lucide-react';
import type {
  ActiveLab,
  AssistantMode,
  CommandExecutionTrace,
  CursorStyle,
  DistroProfile,
  ErrorMode,
  SplitMode,
  TabSnapshot,
  TerminalMode,
  TerminalWorkspaceDef,
  VerificationReport,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { Button } from '../ui/Button';
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../ui/Dialog';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '../ui/DropdownMenu';
import { Tooltip } from '../ui/Tooltip';
import { CommandVisualizerPanel } from './CommandVisualizerPanel';
import { FileExplorerPanel } from './FileExplorerPanel';
import { LessonDock } from './LessonDock';
import { HistoryEntry, TerminalPane } from './TerminalPane';

interface Props {
  tabs: TabSnapshot[];
  workspaces?: TerminalWorkspaceDef[];
  activeWorkspaceId?: string;
  splitRatio?: number;
  allDistros: DistroProfile[];
  activeTabId: string;
  focusedPane: 'primary' | 'secondary';
  splitMode: SplitMode;
  secondaryTabId: string | null;
  explorerOpen: boolean;
  visualizerOpen?: boolean;
  traces?: CommandExecutionTrace[];
  reducedMotion?: boolean;
  vfsRevision: number;
  renamingTabId: string | null;
  histories: Record<string, HistoryEntry[]>;
  distro: DistroProfile;
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
  errorMode: ErrorMode;
  cursorStyle: CursorStyle;
  ghostOpacity: number;
  activeLab: ActiveLab | null;
  labCommandsRun: string[];
  verification: VerificationReport | null;
  labCompletedNow: boolean;
  prefillCommand: string | null;
  onConsumePrefill: () => void;
  onSelectTab: (id: string) => void;
  onSelectSecondaryTab: (id: string) => void;
  onFocusPane: (pane: 'primary' | 'secondary') => void;
  onCreateTab: () => void;
  onDuplicateTab?: (id: string) => void;
  onCloseTab: (id: string) => void;
  onStartRenameTab: (id: string) => void;
  onCancelRenameTab: () => void;
  onRenameTab: (id: string, title: string) => void;
  onCreateWorkspace?: () => void;
  onSwitchWorkspace?: (workspaceId: string) => void;
  onRenameWorkspace?: (workspaceId: string, name: string) => void;
  onDeleteWorkspace?: (workspaceId: string) => void;
  onSplitRatioChange?: (ratio: number) => void;
  onToggleSplit: (mode: 'vertical' | 'horizontal') => void;
  onCloseSplit: () => void;
  onToggleExplorer: () => void;
  onToggleVisualizer?: () => void;
  onVfsMutated: (rev: number) => void;
  onExecute: (tabId: string, cmd: string) => Promise<{ verification: VerificationReport | null } | void>;
  onClearTab: (tabId: string) => void;
  onQuickSnapshot: () => void;
  onResetVfs: () => void;
  onResetLab: () => void;
  onRestoreExitLab?: () => void;
  onCloseLab: () => void;
  onOpenLesson: (lessonId: string) => void;
  onOpenChallenges: () => void;
  onHintRevealed: () => void;
  onAssistantModeChange: (mode: AssistantMode) => void;
  onToggleErrorMode: () => void;
  notify: (msg: string) => void;
}

const EMPTY_HISTORY: HistoryEntry[] = [];
const EMPTY_TRACES: CommandExecutionTrace[] = [];
const EMPTY_WORKSPACES: TerminalWorkspaceDef[] = [];

function compactCwd(cwd: string, user: string): string {
  const home = `/home/${user}`;
  if (cwd === home) return '~';
  if (cwd.startsWith(`${home}/`)) return `~${cwd.slice(home.length)}`;
  return cwd;
}

export const TerminalWorkspace: React.FC<Props> = ({
  tabs,
  workspaces = EMPTY_WORKSPACES,
  activeWorkspaceId,
  splitRatio = 0.5,
  allDistros,
  activeTabId,
  focusedPane,
  splitMode,
  secondaryTabId,
  explorerOpen,
  visualizerOpen = false,
  traces = EMPTY_TRACES,
  reducedMotion = false,
  vfsRevision,
  renamingTabId,
  histories,
  distro,
  terminalMode,
  assistantMode,
  errorMode,
  cursorStyle,
  ghostOpacity,
  activeLab,
  labCommandsRun,
  verification,
  labCompletedNow,
  prefillCommand,
  onConsumePrefill,
  onSelectTab,
  onSelectSecondaryTab,
  onFocusPane,
  onCreateTab,
  onDuplicateTab,
  onCloseTab,
  onStartRenameTab,
  onCancelRenameTab,
  onRenameTab,
  onCreateWorkspace,
  onSwitchWorkspace,
  onRenameWorkspace,
  onDeleteWorkspace,
  onSplitRatioChange,
  onToggleSplit,
  onCloseSplit,
  onToggleExplorer,
  onToggleVisualizer,
  onVfsMutated,
  onExecute,
  onClearTab,
  onQuickSnapshot,
  onResetVfs,
  onResetLab,
  onRestoreExitLab,
  onCloseLab,
  onOpenLesson,
  onOpenChallenges,
  onHintRevealed,
  onAssistantModeChange,
  onToggleErrorMode,
  notify,
}) => {
  const { t } = useI18n();
  const [renameDraft, setRenameDraft] = useState('');
  const [lastRenameId, setLastRenameId] = useState<string | null>(null);
  const [resetConfirmOpen, setResetConfirmOpen] = useState(false);
  const [renamingWsId, setRenamingWsId] = useState<string | null>(null);
  const [wsRenameDraft, setWsRenameDraft] = useState('');
  const [dragRatio, setDragRatio] = useState<number | null>(null);
  const panesContainerRef = useRef<HTMLDivElement>(null);
  const tabsScrollRef = useRef<HTMLDivElement>(null);

  if (renamingTabId !== lastRenameId) {
    setLastRenameId(renamingTabId);
    if (renamingTabId) {
      const target = tabs.find((x) => x.id === renamingTabId);
      setRenameDraft(target?.custom_title ?? target?.title ?? '');
    }
  }

  const distroMap = useMemo(
    () => new Map(allDistros.map((d) => [d.id, d])),
    [allDistros],
  );

  const activeWorkspace = useMemo(
    () => workspaces.find((w) => w.id === activeWorkspaceId) || workspaces[0] || null,
    [workspaces, activeWorkspaceId],
  );
  const visibleTabs = useMemo(() => {
    if (!activeWorkspace || activeWorkspace.tab_ids.length === 0) return tabs;
    const set = new Set(activeWorkspace.tab_ids);
    const filtered = tabs.filter((tb) => set.has(tb.id));
    return filtered.length > 0 ? filtered : tabs;
  }, [tabs, activeWorkspace]);

  const activeTab = visibleTabs.find((x) => x.id === activeTabId) || visibleTabs[0];
  const secondaryTab =
    splitMode !== 'none' && secondaryTabId
      ? tabs.find((x) => x.id === secondaryTabId && x.id !== activeTab?.id) || null
      : null;
  const focusedTab =
    focusedPane === 'secondary' && secondaryTab ? secondaryTab : activeTab;

  const isSplit = Boolean(secondaryTab);
  const effectiveRatio = dragRatio ?? splitRatio;
  const homeDir = `/home/${focusedTab?.user || distro.default_user}`;

  const activeTabRealId = activeTab?.id;
  const secondaryTabRealId = secondaryTab?.id;

  const handleFocusPrimary = useCallback(() => onFocusPane('primary'), [onFocusPane]);
  const handleFocusSecondary = useCallback(() => onFocusPane('secondary'), [onFocusPane]);

  const handleExecutePrimary = useCallback(
    (cmd: string) => (activeTabRealId ? onExecute(activeTabRealId, cmd) : Promise.resolve()),
    [onExecute, activeTabRealId],
  );
  const handleExecuteSecondary = useCallback(
    (cmd: string) => (secondaryTabRealId ? onExecute(secondaryTabRealId, cmd) : Promise.resolve()),
    [onExecute, secondaryTabRealId],
  );

  const handleClearPrimary = useCallback(() => {
    if (activeTabRealId) onClearTab(activeTabRealId);
  }, [onClearTab, activeTabRealId]);
  const handleClearSecondary = useCallback(() => {
    if (secondaryTabRealId) onClearTab(secondaryTabRealId);
  }, [onClearTab, secondaryTabRealId]);

  const commitRename = (id: string) => {
    onRenameTab(id, renameDraft);
    onCancelRenameTab();
  };

  const commitWsRename = (id: string) => {
    const clean = wsRenameDraft.trim();
    if (clean && onRenameWorkspace) onRenameWorkspace(id, clean);
    setRenamingWsId(null);
  };

  const closeOtherTabs = (keepId: string) => {
    for (const tabItem of visibleTabs) {
      if (tabItem.id !== keepId) onCloseTab(tabItem.id);
    }
  };

  const handleResizerPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!panesContainerRef.current) return;
    e.preventDefault();
    const rect = panesContainerRef.current.getBoundingClientRect();
    const isHoriz = splitMode === 'horizontal';
    const calc = (clientX: number, clientY: number) => {
      const raw = isHoriz
        ? (clientY - rect.top) / Math.max(1, rect.height)
        : (clientX - rect.left) / Math.max(1, rect.width);
      return Math.max(0.25, Math.min(0.75, raw));
    };
    let latest = calc(e.clientX, e.clientY);
    setDragRatio(latest);
    const onMove = (ev: PointerEvent) => {
      latest = calc(ev.clientX, ev.clientY);
      setDragRatio(latest);
    };
    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      setDragRatio(null);
      onSplitRatioChange?.(Number(latest.toFixed(3)));
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  };

  return (
    <div className="term-workspace">
      {explorerOpen && focusedTab && (
        <FileExplorerPanel
          tabId={focusedTab.id}
          cwd={focusedTab.cwd}
          homeDir={homeDir}
          vfsRevision={vfsRevision}
          onVfsMutated={onVfsMutated}
          onCdPath={(path) => {
            const escaped = path.includes(' ') ? `'${path.replace(/'/g, "'\\''")}'` : path;
            void onExecute(focusedTab.id, `cd ${escaped}`);
          }}
          notify={notify}
        />
      )}

      <div className="term-column">
        <div className="tab-bar">
          <div className="tabs-cluster">
            {workspaces.length > 0 && onCreateWorkspace && onSwitchWorkspace && (
              <div className="ws-switcher" role="group" aria-label={t('ws.label')}>
                {workspaces.map((ws) => {
                  const isWsActive = ws.id === activeWorkspace?.id;
                  const isWsRenaming = renamingWsId === ws.id;
                  return (
                    <div
                      key={ws.id}
                      className={`ws-pill ${isWsActive ? 'is-active' : ''}`}
                      onClick={() => onSwitchWorkspace(ws.id)}
                      onDoubleClick={() => {
                        setRenamingWsId(ws.id);
                        setWsRenameDraft(ws.name);
                      }}
                      title={`${ws.name} (${ws.tab_ids.length})`}
                    >
                      {isWsRenaming ? (
                        <input
                          className="ws-rename-input"
                          autoFocus
                          value={wsRenameDraft}
                          onClick={(ev) => ev.stopPropagation()}
                          onChange={(ev) => setWsRenameDraft(ev.target.value)}
                          onKeyDown={(ev) => {
                            if (ev.key === 'Enter') commitWsRename(ws.id);
                            else if (ev.key === 'Escape') setRenamingWsId(null);
                          }}
                          onBlur={() => commitWsRename(ws.id)}
                          aria-label={t('ws.renameWorkspace')}
                        />
                      ) : (
                        <span className="ws-pill-name">{ws.name}</span>
                      )}
                      {workspaces.length > 1 && onDeleteWorkspace && !isWsRenaming && (
                        <button
                          type="button"
                          className="ws-pill-close"
                          aria-label={`${t('ws.deleteWorkspace')} ${ws.name}`}
                          onClick={(ev) => {
                            ev.stopPropagation();
                            onDeleteWorkspace(ws.id);
                          }}
                        >
                          <X size={10} />
                        </button>
                      )}
                    </div>
                  );
                })}
                <Tooltip content={t('ws.newWorkspace')}>
                  <button
                    type="button"
                    className="ws-add-btn"
                    onClick={onCreateWorkspace}
                    aria-label={t('ws.newWorkspace')}
                  >
                    <Plus size={11} />
                  </button>
                </Tooltip>
              </div>
            )}

            <div
              className="tabs-list"
              ref={tabsScrollRef}
              role="tablist"
              aria-label="Terminal sessions"
              onWheel={(e) => {
                if (tabsScrollRef.current && Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
                  tabsScrollRef.current.scrollLeft += e.deltaY;
                }
              }}
            >
              {visibleTabs.map((tabItem, idx) => {
                const isActive = tabItem.id === activeTab?.id;
                const isRenaming = renamingTabId === tabItem.id;
                const tabDistro = distroMap.get(tabItem.distro) || distro;
                const shortDir = compactCwd(tabItem.cwd, tabItem.user || tabDistro.default_user);
                const displayTitle = tabItem.custom_title || `${tabDistro.name} ${idx + 1}`;

                return (
                  <div
                    key={tabItem.id}
                    className={`term-tab ${isActive ? 'active' : ''}`}
                    style={
                      isActive
                        ? ({ '--distro-accent': tabDistro.accent_color } as React.CSSProperties)
                        : undefined
                    }
                    onClick={() => {
                      onSelectTab(tabItem.id);
                      onFocusPane('primary');
                    }}
                    onDoubleClick={() => onStartRenameTab(tabItem.id)}
                    role="tab"
                    tabIndex={isActive ? 0 : -1}
                    aria-selected={isActive}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        onSelectTab(tabItem.id);
                        onFocusPane('primary');
                      }
                    }}
                    title={`${displayTitle} (${tabItem.cwd}) — double-click or F2 to rename`}
                  >
                    <span
                      className="distro-dot"
                      style={{ background: tabDistro.accent_color }}
                      aria-hidden="true"
                    />
                    {isRenaming ? (
                      <input
                        className="tab-rename-input mono"
                        autoFocus
                        value={renameDraft}
                        onClick={(e) => e.stopPropagation()}
                        onChange={(e) => setRenameDraft(e.target.value)}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') commitRename(tabItem.id);
                          else if (e.key === 'Escape') onCancelRenameTab();
                        }}
                        onBlur={() => commitRename(tabItem.id)}
                        aria-label="Tab name"
                      />
                    ) : (
                      <span className="tab-title-wrap">
                        <span className="tab-title-text">{displayTitle}</span>
                        <span className="tab-cwd-hint" dir="ltr">
                          {shortDir}
                        </span>
                      </span>
                    )}
                    {tabs.length > 1 && (
                      <button
                        type="button"
                        className="tab-close-btn"
                        onClick={(e) => {
                          e.stopPropagation();
                          onCloseTab(tabItem.id);
                        }}
                        aria-label={`${t('term.closeTab')} ${displayTitle}`}
                      >
                        <X size={12} strokeWidth={1.8} />
                      </button>
                    )}
                  </div>
                );
              })}
            </div>

            <Tooltip content={t('term.newTab')} shortcut="Ctrl+Shift+T">
              <button
                type="button"
                className="tab-add-inline"
                onClick={onCreateTab}
                aria-label={t('term.newTab')}
              >
                <Plus size={14} strokeWidth={1.8} />
              </button>
            </Tooltip>

            {tabs.length >= 2 && (
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <button
                    type="button"
                    className="tab-add-inline"
                    style={{ width: 'auto', padding: '0 6px', gap: 3, fontSize: 11 }}
                    aria-label={t('term.tabsOverview')}
                  >
                    <span className="tabular">{tabs.length}</span>
                    <ChevronDown size={11} />
                  </button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="start" style={{ minWidth: 250 }}>
                  <DropdownMenuLabel>{t('term.tabsOverview')} ({tabs.length})</DropdownMenuLabel>
                  {tabs.map((tabItem, idx) => {
                    const tabDistro = distroMap.get(tabItem.distro) || distro;
                    const displayTitle = tabItem.custom_title || `${tabDistro.name} ${idx + 1}`;
                    const isCurrent = tabItem.id === activeTab?.id;
                    return (
                      <DropdownMenuItem
                        key={tabItem.id}
                        onSelect={() => {
                          onSelectTab(tabItem.id);
                          onFocusPane('primary');
                        }}
                      >
                        <span style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
                          <span className="distro-dot" style={{ background: tabDistro.accent_color }} />
                          <span style={{ minWidth: 0 }}>
                            <div style={{ fontWeight: 500, overflow: 'hidden', textOverflow: 'ellipsis' }}>
                              {displayTitle}
                            </div>
                            <div className="mono" style={{ fontSize: 10.5, color: 'var(--text-muted)' }} dir="ltr">
                              {compactCwd(tabItem.cwd, tabItem.user)} · {tabItem.history.length} cmds
                            </div>
                          </span>
                        </span>
                        {isCurrent && <Check size={13} style={{ color: 'var(--accent)' }} />}
                      </DropdownMenuItem>
                    );
                  })}
                  <DropdownMenuSeparator />
                  {activeTab && (
                    <DropdownMenuItem onSelect={() => onStartRenameTab(activeTab.id)}>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                        <Pencil size={12} /> {t('term.renameTab')}
                      </span>
                      <kbd className="ui-kbd">F2</kbd>
                    </DropdownMenuItem>
                  )}
                  {tabs.length > 1 && activeTab && (
                    <DropdownMenuItem danger onSelect={() => closeOtherTabs(activeTab.id)}>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                        <Trash2 size={12} /> {t('term.closeOthers')}
                      </span>
                    </DropdownMenuItem>
                  )}
                </DropdownMenuContent>
              </DropdownMenu>
            )}
          </div>

          <div className="tab-actions">
            <Tooltip content="Filesystem Explorer" shortcut="Ctrl+B">
              <Button
                variant="ghost"
                size="xs"
                iconOnly
                active={explorerOpen}
                onClick={onToggleExplorer}
                aria-label="Toggle visual filesystem explorer"
              >
                <FolderTree size={14} strokeWidth={1.65} />
              </Button>
            </Tooltip>
            {onToggleVisualizer && (
              <Tooltip content={t('vis.title')} shortcut="Ctrl+Shift+X">
                <Button
                  variant="ghost"
                  size="xs"
                  iconOnly
                  active={visualizerOpen}
                  onClick={onToggleVisualizer}
                  aria-label={t('vis.toggleLabel')}
                >
                  <Workflow size={14} strokeWidth={1.65} />
                </Button>
              </Tooltip>
            )}
            <Tooltip content="Split vertically" shortcut="Ctrl+Shift+D">
              <Button
                variant="ghost"
                size="xs"
                iconOnly
                active={splitMode === 'vertical'}
                onClick={() => onToggleSplit('vertical')}
                aria-label="Toggle vertical split pane"
              >
                <Columns2 size={14} strokeWidth={1.65} />
              </Button>
            </Tooltip>
            <Tooltip content="Split horizontally" shortcut="Ctrl+Shift+H">
              <Button
                variant="ghost"
                size="xs"
                iconOnly
                active={splitMode === 'horizontal'}
                onClick={() => onToggleSplit('horizontal')}
                aria-label="Toggle horizontal split pane"
              >
                <Rows2 size={14} strokeWidth={1.65} />
              </Button>
            </Tooltip>
            <Tooltip content="Save environment snapshot">
              <Button
                variant="ghost"
                size="xs"
                iconOnly
                onClick={onQuickSnapshot}
                aria-label={t('term.snapshot')}
              >
                <Camera size={14} strokeWidth={1.65} />
              </Button>
            </Tooltip>

            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button variant="ghost" size="xs" iconOnly aria-label={t('term.moreActions')}>
                  <MoreHorizontal size={14} strokeWidth={1.65} />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" style={{ minWidth: 210 }}>
                <DropdownMenuItem onSelect={() => focusedTab && onClearTab(focusedTab.id)}>
                  <span>{t('term.clearTerminal')}</span>
                  <kbd className="ui-kbd">Ctrl+L</kbd>
                </DropdownMenuItem>
                {onDuplicateTab && focusedTab && (
                  <DropdownMenuItem onSelect={() => onDuplicateTab(focusedTab.id)}>
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                      <Copy size={12} /> {t('term.duplicateTab')}
                    </span>
                  </DropdownMenuItem>
                )}
                <DropdownMenuItem onSelect={() => focusedTab && onStartRenameTab(focusedTab.id)}>
                  <span>{t('term.renameTab')}</span>
                  <kbd className="ui-kbd">F2</kbd>
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem danger onSelect={() => setResetConfirmOpen(true)}>
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                    <RotateCcw size={12} /> {t('term.resetFs')}
                  </span>
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>

        <div
          ref={panesContainerRef}
          className={`panes-container ${splitMode === 'horizontal' && isSplit ? 'split-horizontal' : ''}`}
        >
          {activeTab && (
            <div
              className={`pane-slot ${isSplit && focusedPane === 'primary' ? 'slot-focused' : ''}`}
              style={isSplit ? { flex: `0 0 calc(${effectiveRatio * 100}% - 3px)` } : undefined}
            >
              {isSplit && (
                <div className="pane-header">
                  <span className="mono">{activeTab.title}</span>
                  <span className="pane-cwd mono">{activeTab.cwd}</span>
                </div>
              )}
              <TerminalPane
                tab={activeTab}
                distro={distro}
                terminalMode={terminalMode}
                assistantMode={assistantMode}
                errorMode={errorMode}
                cursorStyle={cursorStyle}
                ghostOpacity={ghostOpacity}
                activeLab={focusedPane === 'primary' || !isSplit ? activeLab : null}
                labCommandsRun={labCommandsRun}
                entries={histories[activeTab.id] ?? EMPTY_HISTORY}
                isFocused={focusedPane === 'primary' || !isSplit}
                isSplit={isSplit}
                onFocus={handleFocusPrimary}
                onExecute={handleExecutePrimary}
                onClearLocal={handleClearPrimary}
                onOpenLesson={onOpenLesson}
                onToggleErrorMode={onToggleErrorMode}
                prefillCommand={focusedPane === 'primary' || !isSplit ? prefillCommand : null}
                onConsumePrefill={onConsumePrefill}
              />
            </div>
          )}
          {secondaryTab && (
            <div
              className={`pane-resizer ${dragRatio !== null ? 'is-dragging' : ''}`}
              role="separator"
              aria-orientation={splitMode === 'horizontal' ? 'horizontal' : 'vertical'}
              title={t('ws.resizeHint')}
              onPointerDown={handleResizerPointerDown}
              onDoubleClick={() => onSplitRatioChange?.(0.5)}
            />
          )}
          {secondaryTab && (
            <div
              className={`pane-slot ${focusedPane === 'secondary' ? 'slot-focused' : ''}`}
              style={{ flex: '1 1 0%' }}
            >
              <div className="pane-header">
                <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                  {tabs.length > 2 ? (
                    <select
                      className="pane-tab-select mono"
                      value={secondaryTab.id}
                      onChange={(e) => onSelectSecondaryTab(e.target.value)}
                      aria-label="Secondary pane tab"
                    >
                      {tabs
                        .filter((item) => item.id !== activeTab?.id)
                        .map((item) => (
                          <option key={item.id} value={item.id}>
                            {item.title}
                          </option>
                        ))}
                    </select>
                  ) : (
                    <span className="mono">{secondaryTab.title}</span>
                  )}
                  <span className="pane-cwd mono">{secondaryTab.cwd}</span>
                </div>
                <button
                  type="button"
                  className="tab-close-btn"
                  style={{ opacity: 1 }}
                  onClick={onCloseSplit}
                  aria-label="Close split pane"
                >
                  <X size={12} />
                </button>
              </div>
              <TerminalPane
                tab={secondaryTab}
                distro={distro}
                terminalMode={terminalMode}
                assistantMode={assistantMode}
                errorMode={errorMode}
                cursorStyle={cursorStyle}
                ghostOpacity={ghostOpacity}
                activeLab={focusedPane === 'secondary' ? activeLab : null}
                labCommandsRun={labCommandsRun}
                entries={histories[secondaryTab.id] ?? EMPTY_HISTORY}
                isFocused={focusedPane === 'secondary'}
                isSplit={true}
                onFocus={handleFocusSecondary}
                onExecute={handleExecuteSecondary}
                onClearLocal={handleClearSecondary}
                onOpenLesson={onOpenLesson}
                onToggleErrorMode={onToggleErrorMode}
                prefillCommand={focusedPane === 'secondary' ? prefillCommand : null}
                onConsumePrefill={onConsumePrefill}
              />
            </div>
          )}
        </div>
        {visualizerOpen && focusedTab && (
          <CommandVisualizerPanel
            traces={traces}
            reducedMotion={reducedMotion}
            onRunExample={(cmd) => {
              void onExecute(focusedTab.id, cmd);
            }}
            onClose={() => onToggleVisualizer?.()}
          />
        )}
      </div>

      {activeLab && (
        <LessonDock
          lab={activeLab}
          verification={verification}
          completedNow={labCompletedNow}
          assistantMode={assistantMode}
          onAssistantModeChange={onAssistantModeChange}
          onResetLab={onResetLab}
          onRestoreExitLab={onRestoreExitLab}
          onClose={onCloseLab}
          onOpenLesson={onOpenLesson}
          onOpenChallenges={onOpenChallenges}
          onHintRevealed={onHintRevealed}
        />
      )}

      <Dialog open={resetConfirmOpen} onOpenChange={setResetConfirmOpen}>
        <DialogContent size="sm">
          <DialogHeader>
            <DialogTitle>{t('term.resetFsTitle')}</DialogTitle>
            <DialogDescription>{t('term.resetFsDesc')}</DialogDescription>
          </DialogHeader>
          <DialogBody>
            <p style={{ fontSize: 12.5, color: 'var(--text-secondary)', lineHeight: 1.55 }}>
              You can restore your previous filesystem state at any time from{' '}
              <strong>Distros → Snapshots &amp; Restore</strong>.
            </p>
          </DialogBody>
          <DialogFooter>
            <Button variant="secondary" onClick={() => setResetConfirmOpen(false)}>
              {t('term.cancel')}
            </Button>
            <Button
              variant="danger"
              onClick={() => {
                setResetConfirmOpen(false);
                onResetVfs();
              }}
            >
              <RotateCcw size={13} /> {t('term.confirmReset')}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
};
