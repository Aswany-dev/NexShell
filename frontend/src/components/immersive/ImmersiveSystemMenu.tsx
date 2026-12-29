import React, { useEffect, useRef } from 'react';
import {
  Activity,
  BookOpen,
  FileCode2,
  FlaskConical,
  Globe,
  GraduationCap,
  Layers,
  LayoutGrid,
  LogOut,
  Package,
  SlidersHorizontal,
  Terminal,
  Trophy,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import type {
  AssistantMode,
  DistroId,
  DistroProfile,
  ImmersiveShortcut,
  TerminalMode,
  UiLanguage,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import type { I18nKey } from '../../i18n/en';
import type { NavView } from '../Sidebar';
import { BrandMark } from '../ui/BrandMark';

interface Props {
  open: boolean;
  activeView: NavView;
  activeDistro: DistroProfile;
  allDistros: DistroProfile[];
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
  soundEnabled: boolean;
  language: UiLanguage;
  reducedMotion: boolean;
  shortcut: ImmersiveShortcut;
  onClose: () => void;
  onSelectView: (view: NavView) => void;
  onSwitchDistro: (id: DistroId) => void;
  onTerminalModeChange: (mode: TerminalMode) => void;
  onAssistantModeChange: (mode: AssistantMode) => void;
  onToggleSound: () => void;
  onLanguageChange: (lang: UiLanguage) => void;
  onToggleReducedMotion: () => void;
  onExitImmersive: () => void;
}

const MENU_VIEWS: {
  id: NavView;
  labelKey: I18nKey;
  shortcut: string;
  icon: React.FC<{ size?: number; strokeWidth?: number }>;
}[] = [
  { id: 'home', labelKey: 'imm.navLauncher', shortcut: 'Ctrl+0', icon: LayoutGrid },
  { id: 'terminal', labelKey: 'imm.navTerminal', shortcut: 'Ctrl+1', icon: Terminal },
  { id: 'academy', labelKey: 'imm.navAcademy', shortcut: 'Ctrl+2', icon: GraduationCap },
  { id: 'playground', labelKey: 'imm.navScripts', shortcut: 'Ctrl+7', icon: FileCode2 },
  { id: 'monitor', labelKey: 'nav.monitor', shortcut: 'Ctrl+8', icon: Activity },
  { id: 'software', labelKey: 'nav.software', shortcut: 'Ctrl+9', icon: Package },
  { id: 'labs', labelKey: 'nav.labs', shortcut: 'Lab', icon: FlaskConical },
  { id: 'commands', labelKey: 'imm.navManual', shortcut: 'Ctrl+3', icon: BookOpen },
  { id: 'progress', labelKey: 'imm.tileProgress', shortcut: 'Ctrl+4', icon: Trophy },
  { id: 'distros', labelKey: 'imm.tileDistros', shortcut: 'Ctrl+5', icon: Layers },
  { id: 'settings', labelKey: 'imm.navSystem', shortcut: 'Ctrl+6', icon: SlidersHorizontal },
];

export const ImmersiveSystemMenu: React.FC<Props> = ({
  open,
  activeView,
  activeDistro,
  allDistros,
  terminalMode,
  assistantMode,
  soundEnabled,
  language,
  reducedMotion,
  shortcut,
  onClose,
  onSelectView,
  onSwitchDistro,
  onTerminalModeChange,
  onAssistantModeChange,
  onToggleSound,
  onLanguageChange,
  onToggleReducedMotion,
  onExitImmersive,
}) => {
  const { t } = useI18n();
  const drawerRef = useRef<HTMLDivElement>(null);
  const firstBtnRef = useRef<HTMLButtonElement>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (open) {
      prevFocusRef.current = document.activeElement as HTMLElement | null;
      firstBtnRef.current?.focus();
    } else if (prevFocusRef.current) {
      prevFocusRef.current.focus();
      prevFocusRef.current = null;
    }
  }, [open]);

  if (!open) return null;

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onClose();
      return;
    }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const container = drawerRef.current;
      if (!container) return;
      const buttons = Array.from(
        container.querySelectorAll<HTMLButtonElement>('button:not(:disabled)'),
      );
      const idx = buttons.indexOf(document.activeElement as HTMLButtonElement);
      if (idx < 0) return;
      e.preventDefault();
      const next = (idx + (e.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length;
      buttons[next]?.focus();
    }
  };

  return (
    <div
      className="imm-menu-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label={t('imm.systemMenuTitle')}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      onKeyDown={handleKeyDown}
    >
      <aside ref={drawerRef} className="imm-menu-drawer">
        <div className="imm-menu-head">
          <div className="imm-menu-brand">
            <BrandMark size={22} />
            <div>
              <div className="imm-menu-title">NexShell OS</div>
              <div className="imm-menu-sub">{t('imm.systemMenuTitle')}</div>
            </div>
          </div>
          <button
            ref={firstBtnRef}
            type="button"
            className="imm-icon-btn"
            onClick={onClose}
            aria-label={t('term.cancel')}
          >
            <X size={16} />
          </button>
        </div>

        <div className="imm-menu-scroll">
          <div className="imm-menu-section">
            <div className="imm-menu-label">{t('imm.workspacesHeading')}</div>
            <div className="imm-menu-list">
              {MENU_VIEWS.map((item) => {
                const Icon = item.icon;
                const active = activeView === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    className={`imm-menu-item ${active ? 'is-active' : ''}`}
                    onClick={() => {
                      onSelectView(item.id);
                      onClose();
                    }}
                  >
                    <span className="imm-menu-item-left">
                      <Icon size={16} strokeWidth={1.8} />
                      <span>{t(item.labelKey)}</span>
                    </span>
                    <kbd className="ui-kbd" dir="ltr">{item.shortcut}</kbd>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="imm-menu-section">
            <div className="imm-menu-label">{t('imm.environmentsHeading')}</div>
            <div className="imm-menu-distro-grid">
              {allDistros.map((d) => {
                const active = d.id === activeDistro.id;
                return (
                  <button
                    key={d.id}
                    type="button"
                    className={`imm-menu-distro ${active ? 'is-active' : ''}`}
                    onClick={() => {
                      onSwitchDistro(d.id);
                      onClose();
                    }}
                  >
                    <span
                      className="imm-status-dot"
                      style={{ background: d.accent_color }}
                    />
                    <span>{d.name}</span>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="imm-menu-section">
            <div className="imm-menu-label">{t('imm.quickControls')}</div>
            <div className="imm-menu-controls">
              <button
                type="button"
                className="imm-control-btn"
                onClick={() =>
                  onTerminalModeChange(terminalMode === 'pro' ? 'learn' : 'pro')
                }
              >
                <span>{t('set.termMode')}</span>
                <span className="imm-control-val">
                  {terminalMode === 'pro' ? t('tb.pro') : t('tb.learn')}
                </span>
              </button>

              <button
                type="button"
                className="imm-control-btn"
                onClick={() => {
                  const order: AssistantMode[] = ['guided', 'subtle', 'off'];
                  const next = order[(order.indexOf(assistantMode) + 1) % order.length];
                  if (terminalMode === 'pro') onTerminalModeChange('learn');
                  onAssistantModeChange(next);
                }}
              >
                <span>{t('tb.assistanceLabel')}</span>
                <span className="imm-control-val">
                  {assistantMode === 'guided'
                    ? t('tb.guided')
                    : assistantMode === 'subtle'
                      ? t('tb.subtle')
                      : t('tb.off')}
                </span>
              </button>

              <button type="button" className="imm-control-btn" onClick={onToggleSound}>
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  {soundEnabled ? <Volume2 size={14} /> : <VolumeX size={14} />}
                  {t('imm.soundLabel')}
                </span>
                <span className="imm-control-val">
                  {soundEnabled ? 'ON' : 'OFF'}
                </span>
              </button>

              <button
                type="button"
                className="imm-control-btn"
                onClick={() => onLanguageChange(language === 'en' ? 'ar' : 'en')}
              >
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <Globe size={14} />
                  {t('set.language')}
                </span>
                <span className="imm-control-val">
                  {language === 'en' ? 'EN' : 'AR'}
                </span>
              </button>

              <button
                type="button"
                className="imm-control-btn"
                onClick={onToggleReducedMotion}
              >
                <span>{t('imm.reducedMotion')}</span>
                <span className="imm-control-val">
                  {reducedMotion ? 'ON' : 'OFF'}
                </span>
              </button>
            </div>
          </div>
        </div>

        <div className="imm-menu-footer">
          <button
            type="button"
            className="imm-footer-action is-primary"
            onClick={() => {
              onSelectView('terminal');
              onClose();
            }}
          >
            <Terminal size={15} />
            <span>{t('imm.returnTerminal')}</span>
          </button>

          <button
            type="button"
            className="imm-footer-action is-exit"
            onClick={() => {
              onClose();
              onExitImmersive();
            }}
          >
            <LogOut size={15} />
            <span>{t('imm.exitMode')}</span>
            <kbd className="ui-kbd" dir="ltr">{shortcut}</kbd>
          </button>
        </div>
      </aside>
    </div>
  );
};
