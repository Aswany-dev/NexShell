import React, { useState } from 'react';
import { Camera, Columns2, FolderTree, Pencil, Plus, RotateCcw, Rows2, X } from 'lucide-react';
import type {
  ActiveLab,
  AssistantMode,
  DistroProfile,
  ErrorMode,
  SplitMode,
  TabSnapshot,
  TerminalMode,
  VerificationReport,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { FileExplorerPanel } from './FileExplorerPanel';
import { LessonDock } from './LessonDock';
import { HistoryEntry, TerminalPane } from './TerminalPane';

interface Props {
  tabs: TabSnapshot[];
  activeTabId: string;
  focusedPane: 'primary' | 'secondary';
  splitMode: SplitMode;
  secondaryTabId: string | null;
  explorerOpen: boolean;
  vfsRevision: number;
  renamingTabId: string | null;
  histories: Record<string, HistoryEntry[]>;
  distro: DistroProfile;
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
  errorMode: ErrorMode;
  activeLab: ActiveLab | null;
  verification: VerificationReport | null;
  labCompletedNow: boolean;
  prefillCommand: string | null;
  onConsumePrefill: () => void;
  onSelectTab: (id: string) => void;
  onSelectSecondaryTab: (id: string) => void;
  onFocusPane: (pane: 'primary' | 'secondary') => void;
  onCreateTab: () => void;
  onCloseTab: (id: string) => void;
  onStartRenameTab: (id: string) => void;
  onCancelRenameTab: () => void;
  onRenameTab: (id: string, title: string) => void;
  onToggleSplit: (mode: 'vertical' | 'horizontal') => void;
  onCloseSplit: () => void;
  onToggleExplorer: () => void;
  onVfsMutated: (rev: number) => void;
  onExecute: (tabId: string, cmd: string) => Promise<{ verification: VerificationReport | null } | void>;
  onClearTab: (tabId: string) => void;
  onQuickSnapshot: () => void;
  onResetVfs: () => void;
  onResetLab: () => void;
  onCloseLab: () => void;
  onOpenLesson: (lessonId: string) => void;
  onOpenChallenges: () => void;
  onHintRevealed: () => void;
  onToggleErrorMode: () => void;
  notify: (msg: string) => void;
}

export const TerminalWorkspace: React.FC<Props> = ({
  tabs,
  activeTabId,
  focusedPane,
  splitMode,
  secondaryTabId,
  explorerOpen,
  vfsRevision,
  renamingTabId,
  histories,
  distro,
  terminalMode,
  assistantMode,
  errorMode,
  activeLab,
  verification,
  labCompletedNow,
  prefillCommand,
  onConsumePrefill,
  onSelectTab,
  onSelectSecondaryTab,
  onFocusPane,
  onCreateTab,
  onCloseTab,
  onStartRenameTab,
  onCancelRenameTab,
  onRenameTab,
  onToggleSplit,
  onCloseSplit,
  onToggleExplorer,
  onVfsMutated,
  onExecute,
  onClearTab,
  onQuickSnapshot,
  onResetVfs,
  onResetLab,
  onCloseLab,
  onOpenLesson,
  onOpenChallenges,
  onHintRevealed,
  onToggleErrorMode,
  notify,
}) => {
  const { t } = useI18n();
  const [renameDraft, setRenameDraft] = useState('');
  const [lastRenameId, setLastRenameId] = useState<string | null>(null);

  if (renamingTabId !== lastRenameId) {
    setLastRenameId(renamingTabId);
    if (renamingTabId) {
      const target = tabs.find((t) => t.id === renamingTabId);
      setRenameDraft(target?.custom_title ?? target?.title ?? '');
    }
  }

  const activeTab = tabs.find((t) => t.id === activeTabId) || tabs[0];
  const secondaryTab =
    splitMode !== 'none' && secondaryTabId
      ? tabs.find((t) => t.id === secondaryTabId && t.id !== activeTab?.id) || null
      : null;
  const focusedTab =
    focusedPane === 'secondary' && secondaryTab ? secondaryTab : activeTab;

  const isSplit = Boolean(secondaryTab);
  const homeDir = `/home/${focusedTab?.user || distro.default_user}`;

  const commitRename = (id: string) => {
    onRenameTab(id, renameDraft);
    onCancelRenameTab();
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
          <div className="tabs-list" role="tablist" aria-label="Terminal tabs">
            {tabs.map((tabItem) => {
              const isActive = tabItem.id === activeTab?.id;
              const isRenaming = renamingTabId === tabItem.id;
              return (
                <div
                  key={tabItem.id}
                  className={`term-tab ${isActive ? 'active' : ''}`}
                  onClick={() => {
                    onSelectTab(tabItem.id);
                    onFocusPane('primary');
                  }}
                  onDoubleClick={() => onStartRenameTab(tabItem.id)}
                  role="tab"
                  aria-selected={isActive}
                  title="Double-click or press F2 to rename tab"
                >
                  {isRenaming ? (
                    <input
                      className="tab-rename-input mono"
                      autoFocus
                      value={renameDraft}
                      onClick={(e) => e.stopPropagation()}
                      onChange={(e) => setRenameDraft(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') {
                          commitRename(tabItem.id);
                        } else if (e.key === 'Escape') {
                          onCancelRenameTab();
                        }
                      }}
                      onBlur={() => commitRename(tabItem.id)}
                    />
                  ) : (
                    <span className="mono" style={{ fontSize: 11 }}>{tabItem.title}</span>
                  )}
                  {isActive && !isRenaming && (
                    <button
                      type="button"
                      className="tab-close"
                      onClick={(e) => {
                        e.stopPropagation();
                        onStartRenameTab(tabItem.id);
                      }}
                      title="Rename tab (F2)"
                    >
                      <Pencil size={10} />
                    </button>
                  )}
                  {tabs.length > 1 && (
                    <button
                      type="button"
                      className="tab-close"
                      onClick={(e) => {
                        e.stopPropagation();
                        onCloseTab(tabItem.id);
                      }}
                      title="Close tab (Ctrl+Shift+W)"
                    >
                      <X size={12} />
                    </button>
                  )}
                </div>
              );
            })}
          </div>
          <div className="tab-actions">
            <button
              type="button"
              className="icon-btn"
              onClick={onToggleExplorer}
              title="Toggle Visual Filesystem Explorer (Ctrl+Shift+E / Ctrl+B)"
              style={explorerOpen ? { borderColor: 'var(--accent)', color: 'var(--accent)' } : undefined}
            >
              <FolderTree size={13} />
            </button>
            <button type="button" className="icon-btn" onClick={onCreateTab} title="New terminal tab (Ctrl+Shift+T)">
              <Plus size={13} />
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={() => onToggleSplit('vertical')}
              title="Toggle vertical split pane (Ctrl+Shift+D)"
              style={splitMode === 'vertical' ? { borderColor: 'var(--accent)', color: 'var(--accent)' } : undefined}
            >
              <Columns2 size={13} />
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={() => onToggleSplit('horizontal')}
              title="Toggle horizontal split pane (Ctrl+Shift+H)"
              style={splitMode === 'horizontal' ? { borderColor: 'var(--accent)', color: 'var(--accent)' } : undefined}
            >
              <Rows2 size={13} />
            </button>
            <button type="button" className="icon-btn" onClick={onQuickSnapshot} title="Save virtual environment snapshot">
              <Camera size={13} /> {t('term.snapshot')}
            </button>
            <button type="button" className="icon-btn danger" onClick={onResetVfs} title="Reset virtual filesystem to clean defaults">
              <RotateCcw size={13} /> {t('term.resetFs')}
            </button>
          </div>
        </div>

        <div className={`panes-container ${splitMode === 'horizontal' && isSplit ? 'split-horizontal' : ''}`}>
          {activeTab && (
            <div className={`pane-slot ${isSplit && focusedPane === 'primary' ? 'slot-focused' : ''}`}>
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
                entries={histories[activeTab.id] || []}
                isFocused={focusedPane === 'primary' || !isSplit}
                isSplit={isSplit}
                onFocus={() => onFocusPane('primary')}
                onExecute={(cmd) => onExecute(activeTab.id, cmd)}
                onClearLocal={() => onClearTab(activeTab.id)}
                onOpenLesson={onOpenLesson}
                onToggleErrorMode={onToggleErrorMode}
                prefillCommand={focusedPane === 'primary' || !isSplit ? prefillCommand : null}
                onConsumePrefill={onConsumePrefill}
              />
            </div>
          )}
          {secondaryTab && (
            <div className={`pane-slot ${focusedPane === 'secondary' ? 'slot-focused' : ''}`}>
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
                        .filter((t) => t.id !== activeTab?.id)
                        .map((t) => (
                          <option key={t.id} value={t.id}>
                            {t.title}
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
                  className="tab-close"
                  onClick={onCloseSplit}
                  title="Close split pane"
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
                entries={histories[secondaryTab.id] || []}
                isFocused={focusedPane === 'secondary'}
                isSplit={true}
                onFocus={() => onFocusPane('secondary')}
                onExecute={(cmd) => onExecute(secondaryTab.id, cmd)}
                onClearLocal={() => onClearTab(secondaryTab.id)}
                onOpenLesson={onOpenLesson}
                onToggleErrorMode={onToggleErrorMode}
                prefillCommand={focusedPane === 'secondary' ? prefillCommand : null}
                onConsumePrefill={onConsumePrefill}
              />
            </div>
          )}
        </div>
      </div>

      {activeLab && (
        <LessonDock
          lab={activeLab}
          verification={verification}
          completedNow={labCompletedNow}
          onResetLab={onResetLab}
          onClose={onCloseLab}
          onOpenLesson={onOpenLesson}
          onOpenChallenges={onOpenChallenges}
          onHintRevealed={onHintRevealed}
        />
      )}
    </div>
  );
};
