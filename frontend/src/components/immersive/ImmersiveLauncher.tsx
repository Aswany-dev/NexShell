import React, { useRef } from 'react';
import {
  Activity,
  ArrowRight,
  BookOpen,
  Cpu,
  FileCode2,
  Flame,
  FlaskConical,
  GraduationCap,
  Layers,
  Menu,
  Package,
  SlidersHorizontal,
  Terminal,
  Trophy,
} from 'lucide-react';
import type {
  DistroId,
  DistroProfile,
  LessonSummary,
  ProgressSummary,
  TabSnapshot,
  TerminalMode,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import type { NavView } from '../Sidebar';
import { ProgressBar } from '../ui/ProgressBar';

interface Props {
  activeDistro: DistroProfile;
  allDistros: DistroProfile[];
  focusedTab: TabSnapshot | null;
  openTabsCount: number;
  progress: ProgressSummary;
  recommendedLesson: LessonSummary | null;
  totalLessons: number;
  terminalMode: TerminalMode;
  onOpenView: (view: NavView) => void;
  onContinueLesson: (lessonId: string) => void;
  onOpenChallenges: () => void;
  onSwitchDistro: (id: DistroId) => void;
  onToggleTerminalMode: () => void;
  onOpenSystemMenu: () => void;
}

interface LauncherTile {
  id: string;
  titleKey: 'imm.tileTerminal' | 'imm.tileAcademy' | 'imm.tileChallenges' | 'imm.tileScripts' | 'imm.tileManual' | 'imm.tileProgress' | 'imm.tileDistros' | 'imm.tileMonitor' | 'imm.tileSoftware' | 'imm.tileLabs' | 'imm.tileSettings';
  descKey: 'imm.tileTerminalDesc' | 'imm.tileAcademyDesc' | 'imm.tileChallengesDesc' | 'imm.tileScriptsDesc' | 'imm.tileManualDesc' | 'imm.tileProgressDesc' | 'imm.tileDistrosDesc' | 'imm.tileMonitorDesc' | 'imm.tileSoftwareDesc' | 'imm.tileLabsDesc' | 'imm.tileSettingsDesc';
  shortcut: string;
  icon: React.FC<{ size?: number; strokeWidth?: number }>;
  tone: 'accent' | 'cyan' | 'amber' | 'neutral';
  action: () => void;
  meta?: string;
}

export const ImmersiveLauncher: React.FC<Props> = ({
  activeDistro,
  allDistros,
  focusedTab,
  openTabsCount,
  progress,
  recommendedLesson,
  totalLessons,
  terminalMode,
  onOpenView,
  onContinueLesson,
  onOpenChallenges,
  onSwitchDistro,
  onToggleTerminalMode,
  onOpenSystemMenu,
}) => {
  const { t, isRtl } = useI18n();
  const tileRefs = useRef<Array<HTMLButtonElement | null>>([]);

  const lvlPct = Math.min(
    100,
    Math.round((progress.xp_in_level / Math.max(1, progress.xp_for_next_level)) * 100),
  );
  const goalPct = Math.min(
    100,
    Math.round((progress.today_xp / Math.max(1, progress.daily_xp_goal)) * 100),
  );

  const tiles: LauncherTile[] = [
    {
      id: 'terminal',
      titleKey: 'imm.tileTerminal',
      descKey: 'imm.tileTerminalDesc',
      shortcut: 'Ctrl+1',
      icon: Terminal,
      tone: 'accent',
      meta: `${openTabsCount} ${openTabsCount === 1 ? t('imm.sessionOne') : t('imm.sessionMany')}`,
      action: () => onOpenView('terminal'),
    },
    {
      id: 'academy',
      titleKey: 'imm.tileAcademy',
      descKey: 'imm.tileAcademyDesc',
      shortcut: 'Ctrl+2',
      icon: GraduationCap,
      tone: 'cyan',
      meta: `${progress.completed_lessons_count}/${totalLessons}`,
      action: () =>
        recommendedLesson ? onContinueLesson(recommendedLesson.id) : onOpenView('academy'),
    },
    {
      id: 'challenges',
      titleKey: 'imm.tileChallenges',
      descKey: 'imm.tileChallengesDesc',
      shortcut: 'Lab',
      icon: Trophy,
      tone: 'amber',
      meta: `${progress.completed_challenges_count} solved`,
      action: onOpenChallenges,
    },
    {
      id: 'playground',
      titleKey: 'imm.tileScripts',
      descKey: 'imm.tileScriptsDesc',
      shortcut: 'Ctrl+7',
      icon: FileCode2,
      tone: 'neutral',
      meta: 'Bash',
      action: () => onOpenView('playground'),
    },
    {
      id: 'commands',
      titleKey: 'imm.tileManual',
      descKey: 'imm.tileManualDesc',
      shortcut: 'Ctrl+3',
      icon: BookOpen,
      tone: 'neutral',
      meta: 'Offline',
      action: () => onOpenView('commands'),
    },
    {
      id: 'progress',
      titleKey: 'imm.tileProgress',
      descKey: 'imm.tileProgressDesc',
      shortcut: 'Ctrl+4',
      icon: Flame,
      tone: 'amber',
      meta: `Lv ${progress.level} · ${progress.xp} XP`,
      action: () => onOpenView('progress'),
    },
    {
      id: 'distros',
      titleKey: 'imm.tileDistros',
      descKey: 'imm.tileDistrosDesc',
      shortcut: 'Ctrl+5',
      icon: Layers,
      tone: 'cyan',
      meta: activeDistro.name,
      action: () => onOpenView('distros'),
    },
    {
      id: 'monitor',
      titleKey: 'imm.tileMonitor',
      descKey: 'imm.tileMonitorDesc',
      shortcut: 'Ctrl+8',
      icon: Activity,
      tone: 'accent',
      meta: 'Live Sim',
      action: () => onOpenView('monitor'),
    },
    {
      id: 'software',
      titleKey: 'imm.tileSoftware',
      descKey: 'imm.tileSoftwareDesc',
      shortcut: 'Ctrl+9',
      icon: Package,
      tone: 'cyan',
      meta: activeDistro.package_manager,
      action: () => onOpenView('software'),
    },
    {
      id: 'labs',
      titleKey: 'imm.tileLabs',
      descKey: 'imm.tileLabsDesc',
      shortcut: 'Lab',
      icon: FlaskConical,
      tone: 'accent',
      meta: 'Net · Docker',
      action: () => onOpenView('labs'),
    },
    {
      id: 'settings',
      titleKey: 'imm.tileSettings',
      descKey: 'imm.tileSettingsDesc',
      shortcut: 'Ctrl+6',
      icon: SlidersHorizontal,
      tone: 'neutral',
      meta: 'NexShell OS',
      action: () => onOpenView('settings'),
    },
  ];

  const handleGridKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const idx = tileRefs.current.findIndex((el) => el === document.activeElement);
    if (idx < 0) return;

    const cols = window.innerWidth >= 1440 ? 4 : window.innerWidth >= 900 ? 2 : 1;
    let nextIdx: number;

    if (e.key === 'ArrowRight') {
      nextIdx = (idx + (isRtl ? -1 : 1) + tiles.length) % tiles.length;
    } else if (e.key === 'ArrowLeft') {
      nextIdx = (idx + (isRtl ? 1 : -1) + tiles.length) % tiles.length;
    } else if (e.key === 'ArrowDown') {
      nextIdx = Math.min(tiles.length - 1, idx + cols);
    } else if (e.key === 'ArrowUp') {
      nextIdx = Math.max(0, idx - cols);
    } else {
      return;
    }

    e.preventDefault();
    tileRefs.current[nextIdx]?.focus();
  };

  const user = focusedTab?.user || activeDistro.default_user;
  const cwd = focusedTab?.cwd || `/home/${user}`;
  const lastCmd = focusedTab?.history.length
    ? focusedTab.history[focusedTab.history.length - 1]
    : null;

  return (
    <div className="imm-launcher">
      <div className="imm-launcher-inner">
        {/* Workstation Hero Band */}
        <section className="imm-hero" aria-label={t('imm.workstationIdentity')}>
          <div className="imm-hero-main">
            <div className="imm-hero-kicker">
              <span
                className="imm-status-dot"
                style={{ background: activeDistro.accent_color }}
              />
              <span>
                {activeDistro.name} {activeDistro.version} · {activeDistro.codename}
              </span>
              <span className="imm-hero-kernel mono" dir="ltr">
                {activeDistro.kernel_release}
              </span>
            </div>

            <h1 className="imm-hero-title">{t('imm.launcherTitle')}</h1>
            <p className="imm-hero-sub mono" dir="ltr">
              {user}@{activeDistro.hostname}:{cwd}
              {lastCmd ? `  ·  $ ${lastCmd}` : ''}
            </p>

            <div className="imm-hero-actions">
              <button
                type="button"
                className="imm-cta-primary"
                onClick={() => onOpenView('terminal')}
              >
                <Terminal size={18} strokeWidth={1.9} />
                <span>{t('imm.enterTerminal')}</span>
                <ArrowRight size={16} strokeWidth={2} />
              </button>

              <button
                type="button"
                className="imm-cta-secondary"
                onClick={() =>
                  recommendedLesson
                    ? onContinueLesson(recommendedLesson.id)
                    : onOpenView('academy')
                }
              >
                <GraduationCap size={17} strokeWidth={1.85} />
                <span>
                  {recommendedLesson ? recommendedLesson.title : t('imm.continueAcademy')}
                </span>
              </button>

              <button
                type="button"
                className="imm-cta-ghost"
                onClick={onOpenSystemMenu}
              >
                <Menu size={16} strokeWidth={1.85} />
                <span>{t('imm.openSystemMenu')}</span>
              </button>
            </div>
          </div>

          <div className="imm-hero-telemetry tabular">
            <div className="imm-stat-card">
              <div className="imm-stat-top">
                <span className="imm-stat-label">
                  {t('imm.levelLabel')} {progress.level}
                </span>
                <span className="imm-stat-val">{progress.xp} XP</span>
              </div>
              <ProgressBar value={lvlPct} height={5} />
              <div className="imm-stat-sub">{progress.active_title || progress.level_title}</div>
            </div>

            <div className="imm-stat-card">
              <div className="imm-stat-top">
                <span className="imm-stat-label">{t('imm.dailyGoal')}</span>
                <span className="imm-stat-val">
                  {progress.today_xp}/{progress.daily_xp_goal}
                </span>
              </div>
              <ProgressBar value={goalPct} tone="info" height={5} />
              <div className="imm-stat-sub">
                {progress.current_streak}d streak · {progress.completed_lessons_count}/{totalLessons} lessons
              </div>
            </div>
          </div>
        </section>

        {/* 2D Spatial App Launcher Grid */}
        <section aria-label={t('imm.appGridLabel')}>
          <div className="imm-section-head">
            <h2 className="imm-section-title">{t('imm.workspacesHeading')}</h2>
            <span className="imm-section-hint">{t('imm.arrowNavHint')}</span>
          </div>
          <div className="imm-tile-grid" onKeyDown={handleGridKeyDown}>
            {tiles.map((tile, idx) => {
              const Icon = tile.icon;
              return (
                <button
                  key={tile.id}
                  ref={(el) => {
                    tileRefs.current[idx] = el;
                  }}
                  type="button"
                  className={`imm-tile tone-${tile.tone}`}
                  onClick={tile.action}
                >
                  <div className="imm-tile-head">
                    <span className="imm-tile-icon">
                      <Icon size={20} strokeWidth={1.8} />
                    </span>
                    <kbd className="ui-kbd" dir="ltr">{tile.shortcut}</kbd>
                  </div>
                  <div className="imm-tile-body">
                    <div className="imm-tile-title">{t(tile.titleKey)}</div>
                    <div className="imm-tile-desc">{t(tile.descKey)}</div>
                  </div>
                  {tile.meta && <div className="imm-tile-meta tabular">{tile.meta}</div>}
                </button>
              );
            })}
          </div>
        </section>

        {/* Quick Environment & Mode Strip */}
        <section className="imm-env-strip" aria-label={t('imm.environmentsHeading')}>
          <div className="imm-env-strip-head">
            <span className="imm-env-strip-label">
              <Cpu size={14} strokeWidth={1.8} />
              <span>{t('imm.environmentsHeading')}</span>
            </span>
            <button
              type="button"
              className="imm-mode-pill"
              onClick={onToggleTerminalMode}
            >
              <span>
                {terminalMode === 'pro' ? t('imm.modePro') : t('imm.modeLearn')}
              </span>
            </button>
          </div>
          <div className="imm-distro-pills">
            {allDistros.map((d) => {
              const active = d.id === activeDistro.id;
              return (
                <button
                  key={d.id}
                  type="button"
                  className={`imm-distro-pill ${active ? 'is-active' : ''}`}
                  style={
                    active
                      ? ({ '--pill-accent': d.accent_color } as React.CSSProperties)
                      : undefined
                  }
                  onClick={() => {
                    if (!active) onSwitchDistro(d.id);
                    else onOpenView('terminal');
                  }}
                >
                  <span
                    className="imm-status-dot"
                    style={{ background: d.accent_color }}
                    aria-hidden="true"
                  />
                  <span>{d.name}</span>
                  <span className="imm-distro-ver">{d.version}</span>
                </button>
              );
            })}
          </div>
        </section>
      </div>
    </div>
  );
};
