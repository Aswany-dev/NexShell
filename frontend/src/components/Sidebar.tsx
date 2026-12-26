import React from 'react';
import {
  Terminal,
  GraduationCap,
  BookOpen,
  Trophy,
  Layers,
  Settings,
  FileCode2,
} from 'lucide-react';
import { useI18n } from '../i18n/context';
import type { I18nKey } from '../i18n/en';
import { Tooltip } from './ui/primitives';

export type NavView =
  | 'terminal'
  | 'academy'
  | 'commands'
  | 'progress'
  | 'distros'
  | 'settings'
  | 'playground';

interface Props {
  active: NavView;
  onSelect: (view: NavView) => void;
}

const ITEMS: { id: NavView; labelKey: I18nKey; shortcut: string; icon: React.FC<{ size?: number }> }[] = [
  { id: 'terminal', labelKey: 'nav.terminal', shortcut: 'Ctrl+1', icon: Terminal },
  { id: 'academy', labelKey: 'nav.academy', shortcut: 'Ctrl+2', icon: GraduationCap },
  { id: 'commands', labelKey: 'nav.commands', shortcut: 'Ctrl+3', icon: BookOpen },
  { id: 'progress', labelKey: 'nav.progress', shortcut: 'Ctrl+4', icon: Trophy },
  { id: 'distros', labelKey: 'nav.distros', shortcut: 'Ctrl+5', icon: Layers },
  { id: 'settings', labelKey: 'nav.settings', shortcut: 'Ctrl+6', icon: Settings },
  { id: 'playground', labelKey: 'nav.playground', shortcut: 'Ctrl+7', icon: FileCode2 },
];

export const Sidebar: React.FC<Props> = ({ active, onSelect }) => {
  const { t, isRtl } = useI18n();
  return (
    <nav className="sidebar" aria-label="Main navigation">
      {ITEMS.map((item) => {
        const Icon = item.icon;
        const label = t(item.labelKey);
        return (
          <Tooltip key={item.id} label={`${label} (${item.shortcut})`} side={isRtl ? 'left' : 'right'}>
          <button
            className={`nav-item ${active === item.id ? 'active' : ''}`}
            onClick={() => onSelect(item.id)}
            aria-label={label}
            aria-current={active === item.id ? 'page' : undefined}
          >
            <Icon size={17} />
            <span className="nav-label">{label}</span>
            <span className="nav-shortcut" aria-hidden="true">{item.shortcut}</span>
          </button>
          </Tooltip>
        );
      })}
    </nav>
  );
};
