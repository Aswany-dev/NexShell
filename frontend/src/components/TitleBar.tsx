import React from 'react';
import { Flame, RefreshCw, Download, GraduationCap, TerminalSquare, Globe } from 'lucide-react';
import { useI18n } from '../i18n/context';
import type {
  AssistantMode,
  DistroProfile,
  ProgressSummary,
  TerminalMode,
  UiLanguage,
  UpdateCheckResponse,
} from '../api/types';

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
        <button className="distro-chip" onClick={onOpenDistros} title="Switch simulated distribution profile">
          <span className="distro-dot" style={{ background: activeDistro.accent_color }} />
          <span>{activeDistro.name} {activeDistro.version}</span>
        </button>
        <span className="sim-pill" title={activeDistro.simulation_notice}>{t('tb.simulated')}</span>
        <span className="cwd-pill" dir="ltr" title={cwd}>{cwd}</span>
      </div>

      <div className="tb-right">
        <button className="xp-compact" onClick={onOpenProgress} title="View XP, streaks, and mastery">
          <span style={{ fontWeight: 700, color: 'var(--text-primary)' }}>Lv {progress.level}</span>
          <div className="xp-mini-track">
            <div className="xp-mini-fill" style={{ width: `${xpPct}%` }} />
          </div>
          <span>{progress.xp} XP</span>
          <span className="streak-chip">
            <Flame size={12} /> {progress.current_streak}d
          </span>
        </button>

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
          <div className="mode-toggle" role="group" aria-label="Assistance level">
            {(['guided', 'subtle', 'off'] as AssistantMode[]).map((m) => (
              <button
                key={m}
                className={assistantMode === m ? 'active' : ''}
                onClick={() => onModeChange(m)}
                title={`Assistance level: ${m}`}
              >
                {t(m === 'guided' ? 'tb.guided' : m === 'subtle' ? 'tb.subtle' : 'tb.off')}
              </button>
            ))}
          </div>
        )}

        <button
          className="icon-btn"
          onClick={() => onLanguageChange(language === 'en' ? 'ar' : 'en')}
          title={t('tb.switchLang')}
          aria-label={t('tb.switchLang')}
        >
          <Globe size={13} />
          <span>{language === 'en' ? 'عربي' : 'EN'}</span>
        </button>

        <button className="icon-btn" onClick={onOpenUpdate} title="Check or install GitHub incremental updates">
          {checkingUpdate ? (
            <RefreshCw size={13} />
          ) : (
            <Download size={13} />
          )}
          <span>{hasUpdate ? t('tb.update') : t('tb.updates')}</span>
          {hasUpdate && <span className="update-dot" />}
        </button>
      </div>
    </header>
  );
};
