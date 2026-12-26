import React from 'react';
import { Flame, RefreshCw, Download, GraduationCap, TerminalSquare, Globe, ChevronDown, Check } from 'lucide-react';
import { useI18n } from '../i18n/context';
import type {
  AssistantMode,
  DistroProfile,
  ProgressSummary,
  TerminalMode,
  UiLanguage,
  UpdateCheckResponse,
} from '../api/types';
import {
  Button,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
  Popover,
  PopoverClose,
  PopoverContent,
  PopoverTrigger,
  Tooltip,
} from './ui/primitives';

interface Props {
  activeDistro: DistroProfile;
  cwd: string;
  progress: ProgressSummary;
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
  language: UiLanguage;
  onTerminalModeChange: (mode: TerminalMode) => void;
  onModeChange: (mode: AssistantMode) => void;
  onLanguageChange: (lang: UiLanguage) => void;
  onOpenDistros: () => void;
  onOpenProgress: () => void;
  updateState: UpdateCheckResponse | null;
  onOpenUpdate: () => void;
  checkingUpdate: boolean;
}

/* Persisted values stay guided/subtle/off; only the labels changed
   (Guided / Assisted / Independent) per the approved PR 1 decisions. */
const ASSISTANCE: {
  value: AssistantMode;
  labelKey: 'tb.guided' | 'tb.subtle' | 'tb.off';
  hintKey: 'tb.guidedHint' | 'tb.assistedHint' | 'tb.independentHint';
}[] = [
  { value: 'guided', labelKey: 'tb.guided', hintKey: 'tb.guidedHint' },
  { value: 'subtle', labelKey: 'tb.subtle', hintKey: 'tb.assistedHint' },
  { value: 'off', labelKey: 'tb.off', hintKey: 'tb.independentHint' },
];

export const TitleBar: React.FC<Props> = ({
  activeDistro,
  cwd,
  progress,
  terminalMode,
  assistantMode,
  language,
  onTerminalModeChange,
  onModeChange,
  onLanguageChange,
  onOpenDistros,
  onOpenProgress,
  updateState,
  onOpenUpdate,
  checkingUpdate,
}) => {
  const { t } = useI18n();
  const hasUpdate =
    updateState &&
    (updateState.plan.status === 'incremental' ||
      updateState.plan.status === 'full_fallback_required');
  const xpPct = Math.min(100, Math.round((progress.xp_in_level / progress.xp_for_next_level) * 100));
  const assistance = ASSISTANCE.find((a) => a.value === assistantMode) ?? ASSISTANCE[0];

  return (
    <header className="title-bar">
      <div className="tb-left">
        <div className="brand">
          <svg viewBox="0 0 256 256" aria-hidden="true">
            <polygon points="128,14 226,70 226,186 128,242 30,186 30,70" fill="#0f172a" stroke="#10b981" strokeWidth="14" strokeLinejoin="round" />
            <polyline points="82,98 122,128 82,158" fill="none" stroke="#34d399" strokeWidth="18" strokeLinecap="round" strokeLinejoin="round" />
            <line x1="136" y1="158" x2="176" y2="158" stroke="#22d3ee" strokeWidth="18" strokeLinecap="round" />
          </svg>
          <span>NexShell</span>
        </div>
        <Tooltip label="Switch simulated distribution profile">
          <button className="distro-chip" onClick={onOpenDistros}>
            <span className="distro-dot" style={{ background: activeDistro.accent_color }} />
            <span>{activeDistro.name} {activeDistro.version}</span>
          </button>
        </Tooltip>
        <span className="sim-pill" title={activeDistro.simulation_notice}>{t('tb.simulated')}</span>
        <span className="cwd-pill" dir="ltr" title={cwd}>{cwd}</span>
      </div>

      <div className="tb-right">
        <Popover>
          <PopoverTrigger asChild>
            <button className="xp-compact" aria-label="Learning progress summary">
              <span style={{ fontWeight: 700, color: 'var(--text-primary)' }}>Lv {progress.level}</span>
              <div className="xp-mini-track">
                <div className="xp-mini-fill" style={{ width: `${xpPct}%` }} />
              </div>
              <span>{progress.xp} XP</span>
              <span className="streak-chip">
                <Flame size={12} /> {progress.current_streak}d
              </span>
            </button>
          </PopoverTrigger>
          <PopoverContent align="end" aria-label="Learning progress summary">
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6, minWidth: 210 }}>
              <div style={{ fontWeight: 700, fontSize: 'var(--text-subtitle)' }}>
                Level {progress.level} · {progress.level_title}
              </div>
              <div style={{ fontSize: 'var(--text-secondary-size)', color: 'var(--text-secondary)' }}>
                {progress.xp_in_level} / {progress.xp_for_next_level} XP to next level
              </div>
              <div style={{ fontSize: 'var(--text-secondary-size)', color: 'var(--text-secondary)' }}>
                Today: {progress.today_xp} / {progress.daily_xp_goal} XP · Streak: {progress.current_streak} day(s)
              </div>
              <PopoverClose>
                <Button variant="primary" onClick={onOpenProgress} style={{ alignSelf: 'flex-start', marginTop: 4 }}>
                  View progress
                </Button>
              </PopoverClose>
            </div>
          </PopoverContent>
        </Popover>

        <div className="mode-toggle" role="group" aria-label="Experience mode (Ctrl+Shift+M)">
          <button
            className={terminalMode === 'learn' ? 'active' : ''}
            onClick={() => onTerminalModeChange('learn')}
            title="Learn Mode: contextual hints, breakdowns, and smart errors (Ctrl+Shift+M)"
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
              <GraduationCap size={11} /> {t('tb.learn')}
            </span>
          </button>
          <button
            className={terminalMode === 'pro' ? 'active pro' : ''}
            onClick={() => onTerminalModeChange('pro')}
            title="Pro Mode: minimal authentic terminal, standard errors, full autocomplete (Ctrl+Shift+M)"
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
              <TerminalSquare size={11} /> {t('tb.pro')}
            </span>
          </button>
        </div>

        {terminalMode === 'learn' && (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button aria-label={`${t('tb.assistanceLevel')}: ${t(assistance.labelKey)}`}>
                {t(assistance.labelKey)} <ChevronDown size={12} />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuLabel>{t('tb.assistanceLevel')}</DropdownMenuLabel>
              {ASSISTANCE.map((a) => (
                <DropdownMenuItem key={a.value} onSelect={() => onModeChange(a.value)}>
                  <span style={{ width: 14, display: 'inline-flex' }}>
                    {a.value === assistantMode && <Check size={13} />}
                  </span>
                  <span>
                    <span style={{ fontWeight: 600, color: 'var(--text-primary)' }}>{t(a.labelKey)}</span>
                    <span style={{ display: 'block', fontSize: 'var(--text-caption)', color: 'var(--text-muted)' }}>
                      {t(a.hintKey)}
                    </span>
                  </span>
                </DropdownMenuItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        )}

        <Tooltip label={t('tb.switchLang')}>
          <Button
            onClick={() => onLanguageChange(language === 'en' ? 'ar' : 'en')}
            aria-label={t('tb.switchLang')}
          >
            <Globe size={13} />
            <span>{language === 'en' ? 'عربي' : 'EN'}</span>
          </Button>
        </Tooltip>

        <Tooltip label="Check or install GitHub incremental updates">
          <Button onClick={onOpenUpdate}>
            {checkingUpdate ? <RefreshCw size={13} /> : <Download size={13} />}
            <span>{hasUpdate ? t('tb.update') : t('tb.updates')}</span>
            {hasUpdate && <span className="update-dot" />}
          </Button>
        </Tooltip>
      </div>
    </header>
  );
};
