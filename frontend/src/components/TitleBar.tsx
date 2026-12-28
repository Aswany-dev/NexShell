import React from 'react';
import {
  Check,
  ChevronDown,
  Download,
  Flame,
  Folder,
  Globe,
  GraduationCap,
  Layers,
  Maximize2,
  RefreshCw,
  TerminalSquare,
  Volume2,
  VolumeX,
} from 'lucide-react';
import { useI18n } from '../i18n/context';
import type {
  AssistantMode,
  DistroId,
  DistroProfile,
  ImmersiveShortcut,
  ProgressSummary,
  TerminalMode,
  UiLanguage,
  UpdateCheckResponse,
} from '../api/types';
import { BrandMark } from './ui/BrandMark';
import { Button } from './ui/Button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from './ui/DropdownMenu';
import { Tooltip } from './ui/Tooltip';

interface Props {
  activeDistro: DistroProfile;
  allDistros: DistroProfile[];
  cwd: string;
  progress: ProgressSummary;
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
  soundEnabled: boolean;
  language: UiLanguage;
  immersiveShortcut?: ImmersiveShortcut;
  onGoHome: () => void;
  onSwitchDistro: (distro: DistroId) => void;
  onTerminalModeChange: (mode: TerminalMode) => void;
  onModeChange: (mode: AssistantMode) => void;
  onToggleSound: () => void;
  onLanguageChange: (lang: UiLanguage) => void;
  onOpenDistros: () => void;
  onOpenProgress: () => void;
  onCopyCwd: (path: string) => void;
  onEnterImmersive: () => void;
  updateState: UpdateCheckResponse | null;
  onOpenUpdate: () => void;
  checkingUpdate: boolean;
}

const ASSIST_LABELS: Record<AssistantMode, { labelKey: 'tb.guided' | 'tb.subtle' | 'tb.off'; desc: string }> = {
  guided: { labelKey: 'tb.guided', desc: 'Full live ghost-text commands' },
  subtle: { labelKey: 'tb.subtle', desc: 'Syntax & partial hints' },
  off: { labelKey: 'tb.off', desc: 'No automatic hints' },
};

export const TitleBar: React.FC<Props> = ({
  activeDistro,
  allDistros,
  cwd,
  progress,
  terminalMode,
  assistantMode,
  soundEnabled,
  language,
  immersiveShortcut = 'F11',
  onGoHome,
  onSwitchDistro,
  onTerminalModeChange,
  onModeChange,
  onToggleSound,
  onLanguageChange,
  onOpenDistros,
  onOpenProgress,
  onCopyCwd,
  onEnterImmersive,
  updateState,
  onOpenUpdate,
  checkingUpdate,
}) => {
  const { t } = useI18n();
  const hasUpdate =
    updateState &&
    (updateState.plan.status === 'incremental' ||
      updateState.plan.status === 'full_fallback_required');
  const xpPct = Math.min(
    100,
    Math.round((progress.xp_in_level / Math.max(1, progress.xp_for_next_level)) * 100),
  );
  const currentAssistLabel =
    terminalMode === 'pro' ? t('tb.pro') : t(ASSIST_LABELS[assistantMode].labelKey);

  return (
    <header className="title-bar">
      <div className="tb-left">
        <button
          type="button"
          className="brand-btn"
          onClick={onGoHome}
          aria-label="Go to NexShell Home"
        >
          <BrandMark size={20} />
          <span>NexShell</span>
        </button>

        <span className="tb-sep" aria-hidden="true" />

        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <button
              type="button"
              className="distro-trigger"
              aria-label="Switch simulated Linux distribution"
            >
              <span className="distro-dot" style={{ background: activeDistro.accent_color }} />
              <span>{activeDistro.name}</span>
              <span style={{ color: 'var(--text-muted)', fontSize: 11 }}>{activeDistro.version}</span>
              <ChevronDown size={13} strokeWidth={1.7} style={{ color: 'var(--text-muted)' }} />
            </button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" style={{ minWidth: 230 }}>
            <DropdownMenuLabel>Simulated Distributions</DropdownMenuLabel>
            {allDistros.map((d) => {
              const isCurrent = d.id === activeDistro.id;
              return (
                <DropdownMenuItem
                  key={d.id}
                  onSelect={() => {
                    if (!isCurrent) onSwitchDistro(d.id);
                  }}
                >
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                    <span className="distro-dot" style={{ background: d.accent_color }} />
                    <span>
                      {d.name}{' '}
                      <span style={{ color: 'var(--text-muted)', fontSize: 11 }}>{d.version}</span>
                    </span>
                  </span>
                  {isCurrent && <Check size={13} style={{ color: 'var(--accent)' }} />}
                </DropdownMenuItem>
              );
            })}
            <DropdownMenuSeparator />
            <DropdownMenuItem onSelect={onOpenDistros}>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                <Layers size={13} /> {t('tb.manageDistros')}
              </span>
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>

        <Tooltip content={t('tb.copyPath')}>
          <button
            type="button"
            className="cwd-crumb"
            dir="ltr"
            onClick={() => onCopyCwd(cwd)}
            aria-label={`Working directory ${cwd}`}
          >
            <Folder size={12} strokeWidth={1.65} style={{ flexShrink: 0 }} />
            <span>{cwd}</span>
          </button>
        </Tooltip>
      </div>

      <div className="tb-right">
        <Tooltip content={`${progress.level_title} · ${progress.xp_in_level}/${progress.xp_for_next_level} XP to Lv ${progress.level + 1}`}>
          <button
            type="button"
            className="xp-pill tabular"
            onClick={onOpenProgress}
            aria-label="Open learning progress and mastery"
          >
            <span className="xp-pill-lv">Lv {progress.level}</span>
            <span>{progress.xp} XP</span>
            <span className="xp-pill-streak">
              <Flame size={12} strokeWidth={1.8} /> {progress.current_streak}d
            </span>
            <span className="xp-pill-bar">
              <span className="xp-pill-fill" style={{ width: `${xpPct}%` }} />
            </span>
          </button>
        </Tooltip>

        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" size="xs" aria-label={t('tb.assistanceLabel')}>
              {terminalMode === 'pro' ? (
                <TerminalSquare size={13} strokeWidth={1.65} />
              ) : (
                <GraduationCap size={13} strokeWidth={1.65} style={{ color: 'var(--accent)' }} />
              )}
              <span>{currentAssistLabel}</span>
              <ChevronDown size={11} strokeWidth={1.7} />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" style={{ minWidth: 235 }}>
            <DropdownMenuLabel>{t('tb.assistanceLabel')}</DropdownMenuLabel>
            {(['guided', 'subtle', 'off'] as AssistantMode[]).map((m) => {
              const selected = terminalMode === 'learn' && assistantMode === m;
              return (
                <DropdownMenuItem
                  key={m}
                  onSelect={() => {
                    if (terminalMode === 'pro') onTerminalModeChange('learn');
                    onModeChange(m);
                  }}
                >
                  <div>
                    <div style={{ fontWeight: 500 }}>{t(ASSIST_LABELS[m].labelKey)}</div>
                    <div style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>
                      {ASSIST_LABELS[m].desc}
                    </div>
                  </div>
                  {selected && <Check size={13} style={{ color: 'var(--accent)' }} />}
                </DropdownMenuItem>
              );
            })}
            <DropdownMenuSeparator />
            <DropdownMenuItem
              onSelect={() =>
                onTerminalModeChange(terminalMode === 'pro' ? 'learn' : 'pro')
              }
            >
              <div>
                <div style={{ fontWeight: 500 }}>{t('tb.proToggle')}</div>
                <div style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>
                  Minimal shell · Ctrl+Shift+M
                </div>
              </div>
              {terminalMode === 'pro' && <Check size={13} style={{ color: 'var(--accent)' }} />}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>

        <Tooltip content={soundEnabled ? t('tb.muteSounds') : t('tb.unmuteSounds')}>
          <Button
            variant="ghost"
            size="xs"
            iconOnly
            onClick={onToggleSound}
            aria-label={soundEnabled ? t('tb.muteSounds') : t('tb.unmuteSounds')}
          >
            {soundEnabled ? (
              <Volume2 size={14} strokeWidth={1.65} />
            ) : (
              <VolumeX size={14} strokeWidth={1.65} style={{ color: 'var(--text-muted)' }} />
            )}
          </Button>
        </Tooltip>

        <Tooltip content={t('tb.switchLang')}>
          <Button
            variant="ghost"
            size="xs"
            onClick={() => onLanguageChange(language === 'en' ? 'ar' : 'en')}
            aria-label={t('tb.switchLang')}
          >
            <Globe size={13} strokeWidth={1.65} />
            <span>{language === 'en' ? 'عربي' : 'EN'}</span>
          </Button>
        </Tooltip>

        <Tooltip content={t('imm.enterMode')} shortcut={immersiveShortcut}>
          <Button
            variant="subtle"
            size="xs"
            onClick={onEnterImmersive}
            aria-label={t('imm.enterMode')}
            className="tb-immersive-btn"
          >
            <Maximize2 size={12} strokeWidth={1.85} />
            <span>{t('imm.enterShort')}</span>
          </Button>
        </Tooltip>

        <Tooltip content="Check for NexShell updates">
          <button
            type="button"
            className={`update-badge-btn ${hasUpdate ? 'has-update' : ''}`}
            onClick={onOpenUpdate}
            aria-label="Open updates dialog"
          >
            {checkingUpdate ? (
              <RefreshCw size={13} strokeWidth={1.65} />
            ) : (
              <Download size={13} strokeWidth={1.65} />
            )}
            {hasUpdate && <span>{t('tb.update')}</span>}
          </button>
        </Tooltip>
      </div>
    </header>
  );
};
