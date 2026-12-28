import React from 'react';
import type { DistroProfile, ImmersiveShortcut, TerminalMode } from '../../api/types';
import { useI18n } from '../../i18n/context';
import type { NavView } from '../Sidebar';

interface Props {
  activeView: NavView;
  activeDistro: DistroProfile;
  cwd: string;
  openTabsCount: number;
  terminalMode: TerminalMode;
  shortcut: ImmersiveShortcut;
}

export const ImmersiveFooterBar = React.memo<Props>(
  ({ activeView, activeDistro, cwd, openTabsCount, terminalMode, shortcut }) => {
    const { t } = useI18n();

    return (
      <footer className="imm-footerbar" aria-label={t('imm.statusBarLabel')}>
        <div className="imm-fb-left">
          <span className="imm-fb-item">
            <span
              className="imm-status-dot"
              style={{ background: activeDistro.accent_color }}
              aria-hidden="true"
            />
            <span>{activeDistro.name}</span>
          </span>
          <span className="imm-fb-sep" aria-hidden="true">·</span>
          <span className="imm-fb-item mono" dir="ltr">{cwd}</span>
          <span className="imm-fb-sep" aria-hidden="true">·</span>
          <span className="imm-fb-item tabular">
            {openTabsCount} {openTabsCount === 1 ? t('imm.sessionOne') : t('imm.sessionMany')}
          </span>
          <span className="imm-fb-sep" aria-hidden="true">·</span>
          <span className="imm-fb-item">
            {terminalMode === 'pro' ? t('tb.pro') : t('tb.learn')}
          </span>
        </div>

        <div className="imm-fb-right">
          {activeView === 'home' && (
            <span className="imm-fb-hint">
              <kbd className="ui-kbd" dir="ltr">↑↓←→</kbd>
              <span>{t('imm.hintNavigate')}</span>
            </span>
          )}
          <span className="imm-fb-hint">
            <kbd className="ui-kbd" dir="ltr">Alt+Space</kbd>
            <span>{t('imm.hintMenu')}</span>
          </span>
          {activeView !== 'terminal' && (
            <span className="imm-fb-hint">
              <kbd className="ui-kbd" dir="ltr">Ctrl+1</kbd>
              <span>{t('imm.navTerminal')}</span>
            </span>
          )}
          <span className="imm-fb-hint">
            <kbd className="ui-kbd" dir="ltr">Esc</kbd>
            <span>/</span>
            <kbd className="ui-kbd" dir="ltr">{shortcut}</kbd>
            <span>{t('imm.hintExit')}</span>
          </span>
        </div>
      </footer>
    );
  },
);

ImmersiveFooterBar.displayName = 'ImmersiveFooterBar';
