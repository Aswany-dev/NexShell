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

const ITEMS: { id: NavView; label: string; shortcut: string; icon: React.FC<{ size?: number }> }[] = [
  { id: 'terminal', label: 'Shell', shortcut: 'Ctrl+1', icon: Terminal },
  { id: 'academy', label: 'Academy', shortcut: 'Ctrl+2', icon: GraduationCap },
  { id: 'commands', label: 'Ref', shortcut: 'Ctrl+3', icon: BookOpen },
  { id: 'progress', label: 'Progress', shortcut: 'Ctrl+4', icon: Trophy },
  { id: 'distros', label: 'Distros', shortcut: 'Ctrl+5', icon: Layers },
  { id: 'settings', label: 'Settings', shortcut: 'Ctrl+6', icon: Settings },
  { id: 'playground', label: 'Scripts', shortcut: 'Ctrl+7', icon: FileCode2 },
];

export const Sidebar: React.FC<Props> = ({ active, onSelect }) => {
  return (
    <nav className="sidebar" aria-label="Main navigation">
      {ITEMS.map((item) => {
        const Icon = item.icon;
        return (
          <button
            key={item.id}
            className={`nav-item ${active === item.id ? 'active' : ''}`}
            onClick={() => onSelect(item.id)}
            title={`${item.label} (${item.shortcut})`}
          >
            <Icon size={18} />
            <span className="nav-label">{item.label}</span>
          </button>
        );
      })}
    </nav>
  );
};
