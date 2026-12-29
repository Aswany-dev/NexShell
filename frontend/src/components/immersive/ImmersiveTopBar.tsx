import React, { useRef } from 'react';
import {
  BookOpen,
  FileCode2,
  Flame,
  GraduationCap,
  LayoutGrid,
  LogOut,
  Menu,
  SlidersHorizontal,
  Terminal,
  Volume2,
  VolumeX,
} from 'lucide-react';
import type {
  DistroProfile,
  ImmersiveShortcut,
  ProgressSummary,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import type { I18nKey } from '../../i18n/en';
import type { NavView } from '../Sidebar';
import { BrandMark } from '../ui/BrandMark';
import { Tooltip } from '../ui/Tooltip';
import { ImmersiveClock } from './ImmersiveClock';

interface Props {
  activeView: NavView;
  activeDistro: DistroProfile;
  openTabsCount: number;
  progress: ProgressSummary;
  soundEnabled: boolean;
  menuOpen: boolean;
  shortcut: ImmersiveShortcut;
  onSelectView: (view: NavView) => void;
  onToggleMenu: () => void;
  onToggleSound: () => void;
  onExitImmersive: () => void;
  onReturnToTerminal: () => void;
}

interface NavTabDef {
  id: NavView;
  labelKey: I18nKey;
  shortcut: string;
  icon: React.FC<{ size?: number; strokeWidth?: number }>;
  matchViews: NavView[];
}

const IMM_NAV_TABS: NavTabDef[] = [
  { id: 'home', labelKey: 'imm.navLauncher', shortcut: 'Ctrl+0', icon: LayoutGrid, matchViews: ['home'] },
  { id: 'terminal', labelKey: 'imm.navTerminal', shortcut: 'Ctrl+1', icon: Terminal, matchViews: ['terminal'] },
  { id: 'academy', labelKey: 'imm.navAcademy', shortcut: 'Ctrl+2', icon: GraduationCap, matchViews: ['academy'] },
  { id: 'playground', labelKey: 'imm.navScripts', shortcut: 'Ctrl+7', icon: FileCode2, matchViews: ['playground'] },
  { id: 'commands', labelKey: 'imm.navManual', shortcut: 'Ctrl+3', icon: BookOpen, matchViews: ['commands'] },
  {
    id: 'settings',
    labelKey: 'imm.navSystem',
    shortcut: 'Ctrl+6',
    icon: SlidersHorizontal,
    matchViews: ['settings', 'distros', 'progress', 'monitor', 'software', 'labs'],
  },
];

export const ImmersiveTopBar = React.memo<Props>(
  ({
    activeView,
    activeDistro,
    openTabsCount,
    progress,
    soundEnabled,
    menuOpen,
    shortcut,
    onSelectView,
    onToggleMenu,
    onToggleSound,
    onExitImmersive,
    onReturnToTerminal,
  }) => {
    const { t, isRtl } = useI18n();
    const tabRefs = useRef<Array<HTMLButtonElement | null>>([]);
    const dueCount = progress.retention_due_count ?? 0;

    const handleNavKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
      if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
      const idx = tabRefs.current.findIndex((el) => el === document.activeElement);
      if (idx < 0) return;
      e.preventDefault();
      const dir = e.key === 'ArrowRight' ? (isRtl ? -1 : 1) : isRtl ? 1 : -1;
      const nextIdx = (idx + dir + IMM_NAV_TABS.length) % IMM_NAV_TABS.length;
      tabRefs.current[nextIdx]?.focus();
    };

    return (
      <header className="imm-topbar" aria-label={t('imm.topBarLabel')}>
        <div className="imm-tb-left">
          <Tooltip content={t('imm.systemMenuHint')} shortcut="Alt+Space">
            <button
              type="button"
              className={`imm-os-btn ${menuOpen ? 'is-active' : ''}`}
              onClick={onToggleMenu}
              aria-expanded={menuOpen}
              aria-label={t('imm.openSystemMenu')}
            >
              <BrandMark size={20} />
              <span className="imm-os-name">NexShell OS</span>
              <Menu size={14} strokeWidth={1.8} className="imm-os-menu-icon" />
            </button>
          </Tooltip>

          <button
            type="button"
            className="imm-env-pill"
            onClick={() => onSelectView('distros')}
            title={t('imm.switchEnvHint')}
          >
            <span
              className="imm-status-dot"
              style={{ background: activeDistro.accent_color }}
              aria-hidden="true"
            />
            <span className="imm-env-name">{activeDistro.name}</span>
            <span className="imm-env-ver">{activeDistro.version}</span>
          </button>
        </div>

        <nav
          className="imm-nav-rail"
          aria-label={t('imm.primaryNavLabel')}
          onKeyDown={handleNavKeyDown}
        >
          {IMM_NAV_TABS.map((item, idx) => {
            const Icon = item.icon;
            const isActive = item.matchViews.includes(activeView);
            const showTabBadge = item.id === 'terminal' && openTabsCount > 1;
            const showDueBadge = item.id === 'academy' && dueCount > 0;
            return (
              <Tooltip key={item.id} content={t(item.labelKey)} shortcut={item.shortcut}>
                <button
                  ref={(el) => {
                    tabRefs.current[idx] = el;
                  }}
                  type="button"
                  className={`imm-nav-tab ${isActive ? 'is-active' : ''}`}
                  aria-current={isActive ? 'page' : undefined}
                  onClick={() => onSelectView(item.id)}
                >
                  <Icon size={15} strokeWidth={1.8} />
                  <span>{t(item.labelKey)}</span>
                  {showTabBadge && (
                    <span className="imm-nav-badge tabular">{openTabsCount}</span>
                  )}
                  {showDueBadge && (
                    <span className="imm-nav-badge is-warning tabular">{dueCount}</span>
                  )}
                </button>
              </Tooltip>
            );
          })}
        </nav>

        <div className="imm-tb-right">
          {activeView !== 'terminal' && activeView !== 'home' && (
            <button
              type="button"
              className="imm-return-btn"
              onClick={onReturnToTerminal}
            >
              <Terminal size={13} strokeWidth={1.9} />
              <span>{t('imm.returnTerminal')}</span>
            </button>
          )}

          <button
            type="button"
            className="imm-telemetry-pill tabular"
            onClick={() => onSelectView('progress')}
            title={t('imm.openTelemetry')}
          >
            <span className="imm-lv-tag">Lv {progress.level}</span>
            <span className="imm-xp-text">{progress.xp} XP</span>
            <span className="imm-streak-tag">
              <Flame size={12} strokeWidth={1.9} /> {progress.current_streak}d
            </span>
          </button>

          <Tooltip content={soundEnabled ? t('tb.muteSounds') : t('tb.unmuteSounds')}>
            <button
              type="button"
              className="imm-icon-btn"
              onClick={onToggleSound}
              aria-label={soundEnabled ? t('tb.muteSounds') : t('tb.unmuteSounds')}
            >
              {soundEnabled ? (
                <Volume2 size={15} strokeWidth={1.75} />
              ) : (
                <VolumeX size={15} strokeWidth={1.75} />
              )}
            </button>
          </Tooltip>

          <ImmersiveClock />

          <Tooltip content={t('imm.exitMode')} shortcut={shortcut}>
            <button
              type="button"
              className="imm-exit-btn"
              onClick={onExitImmersive}
              aria-label={t('imm.exitMode')}
            >
              <LogOut size={14} strokeWidth={1.85} />
              <span>{t('imm.exitShort')}</span>
            </button>
          </Tooltip>
        </div>
      </header>
    );
  },
);

ImmersiveTopBar.displayName = 'ImmersiveTopBar';
