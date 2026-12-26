import React from 'react';
import { Plus, Columns2, X, RotateCcw } from 'lucide-react';
import type {
  ActiveLab,
  AssistantMode,
  DistroProfile,
  TabSnapshot,
  VerificationReport,
} from '../../api/types';
import { LessonDock } from './LessonDock';
import { HistoryEntry, TerminalPane } from './TerminalPane';

interface Props {
  tabs: TabSnapshot[];
  activeTabId: string;
  splitEnabled: boolean;
  secondaryTabId: string | null;
  histories: Record<string, HistoryEntry[]>;
  distro: DistroProfile;
  assistantMode: AssistantMode;
  activeLab: ActiveLab | null;
  verification: VerificationReport | null;
  labCompletedNow: boolean;
  prefillCommand: string | null;
  onConsumePrefill: () => void;
  onSelectTab: (id: string) => void;
  onCreateTab: () => void;
  onCloseTab: (id: string) => void;
  onToggleSplit: () => void;
  onExecute: (tabId: string, cmd: string) => Promise<{ verification: VerificationReport | null } | void>;
  onClearTab: (tabId: string) => void;
  onResetVfs: () => void;
  onResetLab: () => void;
  onCloseLab: () => void;
  onOpenLesson: (lessonId: string) => void;
}

export const TerminalWorkspace: React.FC<Props> = ({
  tabs,
  activeTabId,
  splitEnabled,
  secondaryTabId,
  histories,
  distro,
  assistantMode,
  activeLab,
  verification,
  labCompletedNow,
  prefillCommand,
  onConsumePrefill,
  onSelectTab,
  onCreateTab,
  onCloseTab,
  onToggleSplit,
  onExecute,
  onClearTab,
  onResetVfs,
  onResetLab,
  onCloseLab,
  onOpenLesson,
}) => {
  const activeTab = tabs.find((t) => t.id === activeTabId) || tabs[0];
  const secondaryTab =
    splitEnabled && secondaryTabId
      ? tabs.find((t) => t.id === secondaryTabId && t.id !== activeTab?.id) || null
      : null;

  return (
    <div className="term-workspace">
      <div className="term-column">
        <div className="tab-bar">
          <div className="tabs-list">
            {tabs.map((t) => (
              <div
                key={t.id}
                className={`term-tab ${t.id === activeTab?.id ? 'active' : ''}`}
                onClick={() => onSelectTab(t.id)}
                role="tab"
                aria-selected={t.id === activeTab?.id}
              >
                <span className="mono" style={{ fontSize: 11 }}>{t.title}</span>
                {tabs.length > 1 && (
                  <button
                    className="tab-close"
                    onClick={(e) => {
                      e.stopPropagation();
                      onCloseTab(t.id);
                    }}
                    title="Close tab (Ctrl+Shift+W)"
                  >
                    <X size={12} />
                  </button>
                )}
              </div>
            ))}
          </div>
          <div className="tab-actions">
            <button className="icon-btn" onClick={onCreateTab} title="New terminal tab (Ctrl+Shift+T)">
              <Plus size={13} />
            </button>
            <button
              className="icon-btn"
              onClick={onToggleSplit}
              title="Toggle split terminal pane (Ctrl+Shift+D)"
              style={splitEnabled ? { borderColor: 'var(--accent)', color: 'var(--accent)' } : undefined}
            >
              <Columns2 size={13} />
            </button>
            <button className="icon-btn danger" onClick={onResetVfs} title="Reset virtual filesystem to clean defaults">
              <RotateCcw size={13} /> Reset FS
            </button>
          </div>
        </div>

        <div className="panes-container">
          {activeTab && (
            <TerminalPane
              tab={activeTab}
              distro={distro}
              assistantMode={assistantMode}
              entries={histories[activeTab.id] || []}
              onExecute={(cmd) => onExecute(activeTab.id, cmd)}
              onClearLocal={() => onClearTab(activeTab.id)}
              prefillCommand={prefillCommand}
              onConsumePrefill={onConsumePrefill}
            />
          )}
          {secondaryTab && (
            <TerminalPane
              tab={secondaryTab}
              distro={distro}
              assistantMode={assistantMode}
              entries={histories[secondaryTab.id] || []}
              onExecute={(cmd) => onExecute(secondaryTab.id, cmd)}
              onClearLocal={() => onClearTab(secondaryTab.id)}
            />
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
        />
      )}
    </div>
  );
};
