import React from 'react';
import { motion } from 'motion/react';
import {
  Activity,
  BookOpen,
  FileCode2,
  FlaskConical,
  GraduationCap,
  Home,
  Layers,
  Package,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Terminal,
  Trophy,
} from 'lucide-react';
import { useI18n } from '../i18n/context';
import type { I18nKey } from '../i18n/en';
import { Tooltip } from './ui/Tooltip';

export type NavView =
  | 'home'
  | 'terminal'
  | 'academy'
  | 'commands'
  | 'progress'
  | 'distros'
  | 'settings'
  | 'playground'
  | 'monitor'
  | 'software'
  | 'labs';

interface Props {
  active: NavView;
  expanded: boolean;
  onToggleExpanded: () => void;
  onSelect: (view: NavView) => void;
}

interface NavItemDef {
  id: NavView;
  labelKey: I18nKey;
  shortcut: string;
  icon: React.FC<{ size?: number; strokeWidth?: number }>;
}

const PRIMARY_ITEMS: NavItemDef[] = [
  { id: 'home', labelKey: 'nav.home', shortcut: 'Ctrl+0', icon: Home },
  { id: 'terminal', labelKey: 'nav.terminal', shortcut: 'Ctrl+1', icon: Terminal },
  { id: 'academy', labelKey: 'nav.academy', shortcut: 'Ctrl+2', icon: GraduationCap },
  { id: 'playground', labelKey: 'nav.playground', shortcut: 'Ctrl+7', icon: FileCode2 },
  { id: 'monitor', labelKey: 'nav.monitor', shortcut: 'Ctrl+8', icon: Activity },
  { id: 'software', labelKey: 'nav.software', shortcut: 'Ctrl+9', icon: Package },
  { id: 'labs', labelKey: 'nav.labs', shortcut: 'Lab', icon: FlaskConical },
];

const REFERENCE_ITEMS: NavItemDef[] = [
  { id: 'commands', labelKey: 'nav.commands', shortcut: 'Ctrl+3', icon: BookOpen },
  { id: 'progress', labelKey: 'nav.progress', shortcut: 'Ctrl+4', icon: Trophy },
  { id: 'distros', labelKey: 'nav.distros', shortcut: 'Ctrl+5', icon: Layers },
];

const SETTINGS_ITEM: NavItemDef = {
  id: 'settings',
  labelKey: 'nav.settings',
  shortcut: 'Ctrl+6',
  icon: Settings,
};

export const Sidebar: React.FC<Props> = ({
  active,
  expanded,
  onToggleExpanded,
  onSelect,
}) => {
  const { t, isRtl } = useI18n();
  const tooltipSide = isRtl ? 'left' : 'right';

  const renderItem = (item: NavItemDef) => {
    const Icon = item.icon;
    const label = t(item.labelKey);
    const isActive = active === item.id;
    const btn = (
      <button
        key={item.id}
        type="button"
        className={`nav-item ${isActive ? 'active' : ''}`}
        onClick={() => onSelect(item.id)}
        aria-current={isActive ? 'page' : undefined}
        aria-label={label}
      >
        {isActive && (
          <motion.span
            layoutId="sidebar-active-bar"
            className="nav-active-bar"
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
          />
        )}
        <Icon size={17} strokeWidth={1.65} />
        {expanded && <span className="nav-label">{label}</span>}
      </button>
    );

    if (expanded) return btn;
    return (
      <Tooltip key={item.id} content={label} shortcut={item.shortcut} side={tooltipSide}>
        {btn}
      </Tooltip>
    );
  };

  const toggleBtn = (
    <button
      type="button"
      className="nav-item"
      onClick={onToggleExpanded}
      aria-label={expanded ? t('nav.collapse') : t('nav.expand')}
    >
      {expanded ? (
        <PanelLeftClose size={17} strokeWidth={1.65} />
      ) : (
        <PanelLeftOpen size={17} strokeWidth={1.65} />
      )}
      {expanded && <span className="nav-label">{t('nav.collapse')}</span>}
    </button>
  );

  return (
    <nav className={`sidebar ${expanded ? 'is-expanded' : ''}`} aria-label="Main navigation">
      <div className="sidebar-group">{PRIMARY_ITEMS.map(renderItem)}</div>
      <div className="sidebar-sep" role="separator" />
      <div className="sidebar-group">{REFERENCE_ITEMS.map(renderItem)}</div>
      <div className="sidebar-spacer" />
      <div className="sidebar-group">
        {renderItem(SETTINGS_ITEM)}
        {expanded ? (
          toggleBtn
        ) : (
          <Tooltip content={t('nav.expand')} side={tooltipSide}>
            {toggleBtn}
          </Tooltip>
        )}
      </div>
    </nav>
  );
};
