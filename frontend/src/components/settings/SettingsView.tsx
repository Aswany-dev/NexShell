import React, { useState } from 'react';
import {
  Check,
  Database,
  Download,
  GraduationCap,
  Maximize2,
  Palette,
  Play,
  RefreshCw,
  RotateCcw,
  SlidersHorizontal,
  Sparkles,
  Terminal,
  Upload,
  Volume2,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  AccentColor,
  AppSettings,
  AssistantMode,
  CursorStyle,
  ErrorMode,
  ImmersiveShortcut,
  InstalledPlugin,
  TerminalMode,
  UiLanguage,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { previewSound, SOUND_CATALOG } from '../../utils/soundEngine';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../ui/Dialog';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Slider } from '../ui/Slider';
import { Switch } from '../ui/Switch';
import { PluginManagerPanel } from './PluginManagerPanel';

type SettingsSection =
  | 'appearance'
  | 'terminal'
  | 'learning'
  | 'audio'
  | 'motion'
  | 'data';

const SHORTCUTS: [string, string][] = [
  ['F11 / Ctrl+Shift+F', 'Enter or exit Immersive Fullscreen OS Mode'],
  ['Alt+Space', 'Open Immersive OS System Menu'],
  ['Esc', 'Close active popup/menu or exit Immersive Mode'],
  ['Ctrl+0', 'Open Welcome Back Home dashboard'],
  ['Ctrl+1 .. Ctrl+7', 'Switch sidebar view (Shell, Academy, Docs, Progress, Distros, Settings, Scripts)'],
  ['Tab / ArrowRight', 'Accept ghost-text command chunk / full suggestion (never auto-executes)'],
  ['Ctrl+Space', 'Open context-aware autocomplete popup'],
  ['Ctrl+Shift+T', 'New terminal tab'],
  ['Ctrl+Shift+W', 'Close focused terminal tab'],
  ['Ctrl+Tab / Ctrl+Shift+Tab', 'Cycle open terminal tabs'],
  ['Alt+1 .. Alt+9', 'Jump directly to terminal tab N'],
  ['Alt+Left / Alt+Right', 'Step to previous / next terminal tab'],
  ['F2', 'Rename focused terminal tab'],
  ['Ctrl+Shift+D', 'Toggle vertical split pane (side-by-side)'],
  ['Ctrl+Shift+H', 'Toggle horizontal split pane (top/bottom)'],
  ['Ctrl+Shift+O', 'Switch focus between split panes'],
  ['Ctrl+Shift+E / Ctrl+B', 'Toggle live Visual Filesystem Explorer'],
  ['Ctrl+Shift+M', 'Toggle Learn Mode / Pro Mode'],
  ['Ctrl+R', 'Reverse command history search'],
  ['Ctrl+L', 'Clear focused terminal viewport'],
];

const THEMES = [
  { id: 'nexshell-dark', label: 'Obsidian Dark', swatch: ['#0b0d11', '#10b981', '#38bdf8'] },
  { id: 'nexshell-light', label: 'Daylight Light', swatch: ['#f6f7f9', '#059669', '#0284c7'] },
  { id: 'ubuntu-yaru', label: 'Ubuntu Yaru', swatch: ['#1c1018', '#e95420', '#f4a261'] },
  { id: 'kali-tactical', label: 'Kali Tactical', swatch: ['#080c14', '#2777ff', '#00d4ff'] },
  { id: 'arch-nord', label: 'Arch Nord', swatch: ['#242933', '#88c0d0', '#a3be8c'] },
  { id: 'gruvbox-dark', label: 'Gruvbox Dark', swatch: ['#1d2021', '#b8bb26', '#fabd2f'] },
  { id: 'catppuccin-mocha', label: 'Catppuccin Mocha', swatch: ['#11111b', '#a6e3a1', '#cba6f7'] },
];

const ACCENTS: { id: AccentColor; label: string; color: string }[] = [
  { id: 'emerald', label: 'Emerald', color: '#10b981' },
  { id: 'sky', label: 'Sky', color: '#0ea5e9' },
  { id: 'amber', label: 'Amber', color: '#f59e0b' },
  { id: 'coral', label: 'Coral', color: '#f97316' },
  { id: 'teal', label: 'Teal', color: '#14b8a6' },
  { id: 'slate', label: 'Slate', color: '#94a3b8' },
];

const FONT_OPTIONS = [
  { value: 'JetBrains Mono', label: 'JetBrains Mono' },
  { value: 'Cascadia Code', label: 'Cascadia Code' },
  { value: 'Fira Code', label: 'Fira Code' },
  { value: 'IBM Plex Mono', label: 'IBM Plex Mono' },
  { value: 'monospace', label: 'System Monospace' },
];

interface Props {
  settings: AppSettings;
  appVersion: string;
  repo: string;
  dataDir: string;
  plugins: InstalledPlugin[];
  pluginApiVersion: string;
  immersiveMode?: boolean;
  onToggleImmersive?: () => void;
  onSaveSettings: (s: AppSettings) => void;
  onResetVfs: () => void;
  onCheckUpdates: () => void;
  onProgressImported: () => void;
  onInstallPlugin: (rawJson: string) => Promise<InstalledPlugin[]>;
  onTogglePlugin: (pluginId: string, enabled: boolean) => Promise<InstalledPlugin[]>;
  onUninstallPlugin: (pluginId: string) => Promise<InstalledPlugin[]>;
  onTryCommand: (cmd: string) => void;
  onReplayOnboarding: () => void;
  notify: (msg: string) => void;
}

const MiniTerminalPreview: React.FC<{
  cursorStyle: CursorStyle;
  ghostOpacity: number;
  fontSize: number;
  lineHeight: number;
  fontFamily: string;
  compact?: boolean;
}> = ({ cursorStyle, ghostOpacity, fontSize, lineHeight, fontFamily, compact = false }) => {
  const fontStack =
    fontFamily === 'monospace'
      ? "'JetBrains Mono', 'Cascadia Code', ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"
      : `'${fontFamily}', ui-monospace, SFMono-Regular, Menlo, Consolas, monospace`;

  return (
    <div
      className="mini-term-preview"
      dir="ltr"
      style={{
        fontFamily: fontStack,
        fontSize: `${fontSize}px`,
        lineHeight,
      }}
      aria-label="Live terminal preview"
    >
      {!compact && (
        <div style={{ marginBottom: 4 }}>
          <span style={{ color: 'var(--ansi-green)', fontWeight: 600 }}>student@nexshell</span>
          <span style={{ color: 'var(--text-muted)' }}>:</span>
          <span style={{ color: 'var(--ansi-blue)', fontWeight: 600 }}>~</span>
          <span style={{ color: 'var(--text-muted)' }}>$ </span>
          <span style={{ color: 'var(--text-primary)' }}>ls -la</span>
          <div style={{ color: 'var(--text-secondary)', fontSize: '0.92em', marginTop: 2 }}>
            <span style={{ color: 'var(--ansi-blue)' }}>drwxr-xr-x</span>{' '}
            <span>projects/</span>{'  '}
            <span style={{ color: 'var(--ansi-cyan)' }}>README.txt</span>{'  '}
            <span style={{ color: 'var(--ansi-green)' }}>deploy.sh</span>
          </div>
        </div>
      )}
      <div style={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap' }}>
        <span style={{ color: 'var(--ansi-green)', fontWeight: 600 }}>student@nexshell</span>
        <span style={{ color: 'var(--text-muted)' }}>:</span>
        <span style={{ color: 'var(--ansi-blue)', fontWeight: 600 }}>~</span>
        <span style={{ color: 'var(--text-muted)' }}>$ </span>
        <span style={{ color: 'var(--text-primary)', whiteSpace: 'pre' }}>mkdir </span>
        <span
          className={`mini-cursor mini-cursor-${cursorStyle}`}
          aria-hidden="true"
        />
        <span
          style={{
            color: 'var(--text-primary)',
            opacity: ghostOpacity,
            whiteSpace: 'pre',
          }}
        >
          projects
        </span>
      </div>
    </div>
  );
};

export const SettingsView: React.FC<Props> = ({
  settings,
  appVersion,
  repo,
  dataDir,
  plugins,
  pluginApiVersion,
  immersiveMode = false,
  onToggleImmersive,
  onSaveSettings,
  onResetVfs,
  onCheckUpdates,
  onProgressImported,
  onInstallPlugin,
  onTogglePlugin,
  onUninstallPlugin,
  onTryCommand,
  onReplayOnboarding,
  notify,
}) => {
  const { t } = useI18n();
  const [section, setSection] = useState<SettingsSection>('appearance');
  const [importText, setImportText] = useState('');
  const [resetOpen, setResetOpen] = useState(false);

  const enabledCount = plugins.filter((p) => p.enabled).length;

  const patch = (partial: Partial<AppSettings>) => {
    onSaveSettings({ ...settings, ...partial });
  };

  const handleExport = async () => {
    const raw = await api.exportProgress();
    const blob = new Blob([raw], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'nexshell-progress.json';
    a.click();
    URL.revokeObjectURL(url);
    notify('Progress exported to nexshell-progress.json');
  };

  const handleImport = async () => {
    if (!importText.trim()) return;
    try {
      await api.importProgress(importText);
      setImportText('');
      onProgressImported();
      notify('Progress imported successfully');
    } catch (e) {
      notify(`Import failed: ${String(e)}`);
    }
  };

  const navItems: { id: SettingsSection; label: string; icon: React.FC<{ size?: number }> }[] = [
    { id: 'appearance', label: t('set.secAppearance'), icon: Palette },
    { id: 'terminal', label: t('set.secTerminal'), icon: Terminal },
    { id: 'learning', label: t('set.secLearning'), icon: GraduationCap },
    { id: 'audio', label: t('set.secAudio'), icon: Volume2 },
    { id: 'motion', label: t('set.secMotion'), icon: SlidersHorizontal },
    { id: 'data', label: t('set.secData'), icon: Database },
  ];

  const cursorStyle: CursorStyle = settings.cursor_style || 'bar';
  const ghostOpacity = settings.ghost_opacity ?? 0.42;
  const accentColor: AccentColor = settings.accent_color || 'emerald';
  const soundVolume = settings.sound_volume ?? 0.45;

  return (
    <div style={{ display: 'flex', flexDirection: 'column', flex: 1, minHeight: 0, overflow: 'hidden' }}>
      <div
        style={{
          padding: '18px 28px 14px',
          borderBottom: '1px solid var(--border-subtle)',
          display: 'flex',
          justifyContent: 'space-between',
          alignItems: 'center',
          gap: 12,
        }}
      >
        <div>
          <h1 className="page-title">{t('set.title')}</h1>
          <p className="page-subtitle">{t('set.sub')}</p>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <Badge tone="neutral">{enabledCount}/{plugins.length} {t('set.tabPlugins')}</Badge>
          <span className="tag" dir="ltr">v{appVersion}</span>
        </div>
      </div>

      <div className="settings-shell">
        <nav className="settings-nav" role="tablist" aria-orientation="vertical" aria-label="Settings sections">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = section === item.id;
            return (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={active}
                className={`settings-nav-item ${active ? 'is-active' : ''}`}
                onClick={() => setSection(item.id)}
              >
                <Icon size={15} />
                <span>{item.label}</span>
              </button>
            );
          })}
        </nav>

        <div className="settings-content" role="tabpanel">
          {section === 'appearance' && (
            <div className="settings-section">
              <div>
                <h2 className="dock-section-title" style={{ marginBottom: 8 }}>{t('set.theme')}</h2>
                <div className="theme-grid">
                  {THEMES.map((th) => {
                    const active = settings.theme === th.id;
                    return (
                      <button
                        key={th.id}
                        type="button"
                        className={`theme-card ${active ? 'is-active' : ''}`}
                        aria-pressed={active}
                        onClick={() => patch({ theme: th.id })}
                      >
                        <span>{th.label}</span>
                        <span style={{ display: 'flex', gap: 4 }}>
                          {th.swatch.map((col) => (
                            <span
                              key={col}
                              style={{
                                width: 11,
                                height: 11,
                                borderRadius: 3,
                                background: col,
                                border: '1px solid rgba(128,128,128,0.35)',
                              }}
                            />
                          ))}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.accent')}</div>
                  <div className="settings-row-desc">
                    Colors active indicators, progress bars, primary actions, and focus rings.
                  </div>
                </div>
                <div className="accent-swatches">
                  {ACCENTS.map((ac) => {
                    const active = accentColor === ac.id;
                    return (
                      <button
                        key={ac.id}
                        type="button"
                        className={`accent-swatch ${active ? 'is-active' : ''}`}
                        style={{ background: ac.color }}
                        aria-label={`Accent color ${ac.label}`}
                        aria-pressed={active}
                        title={ac.label}
                        onClick={() => patch({ accent_color: ac.id })}
                      >
                        {active && <Check size={13} color="#06120e" strokeWidth={2.8} />}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div>
                <h2 className="dock-section-title" style={{ marginBottom: 8 }}>Live Terminal Preview</h2>
                <MiniTerminalPreview
                  cursorStyle={cursorStyle}
                  ghostOpacity={ghostOpacity}
                  fontSize={settings.font_size}
                  lineHeight={settings.line_height}
                  fontFamily={settings.font_family}
                />
              </div>
            </div>
          )}

          {section === 'terminal' && (
            <div className="settings-section">
              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.fontFamily')}</div>
                  <div className="settings-row-desc">Monospace font stack for prompts, output, and scripts.</div>
                </div>
                <div className="settings-control">
                  <select
                    className="select-input"
                    aria-label={t('set.fontFamily')}
                    value={settings.font_family}
                    onChange={(e) => patch({ font_family: e.target.value })}
                  >
                    {FONT_OPTIONS.map((f) => (
                      <option key={f.value} value={f.value}>{f.label}</option>
                    ))}
                  </select>
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.fontSize')}</div>
                  <div className="settings-row-desc">Adjust readability for long sessions ({settings.font_size}px).</div>
                </div>
                <div className="settings-control" style={{ alignItems: 'center', gap: 10 }}>
                  <Slider
                    value={settings.font_size}
                    min={12}
                    max={20}
                    step={1}
                    ariaLabel={t('set.fontSize')}
                    onChange={(v) => patch({ font_size: v })}
                  />
                  <span className="mono" style={{ width: 34, textAlign: 'end', fontSize: 12 }}>{settings.font_size}</span>
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.lineHeight')}</div>
                  <div className="settings-row-desc">Vertical spacing between terminal lines ({settings.line_height.toFixed(1)}).</div>
                </div>
                <div className="settings-control" style={{ alignItems: 'center', gap: 10 }}>
                  <Slider
                    value={settings.line_height}
                    min={1.2}
                    max={1.9}
                    step={0.1}
                    ariaLabel={t('set.lineHeight')}
                    onChange={(v) => patch({ line_height: Number(v.toFixed(1)) })}
                  />
                  <span className="mono" style={{ width: 34, textAlign: 'end', fontSize: 12 }}>
                    {settings.line_height.toFixed(1)}
                  </span>
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.cursorStyle')}</div>
                  <div className="settings-row-desc">Visual caret style inside the interactive shell prompt.</div>
                </div>
                <div className="settings-control">
                  <SegmentedControl<CursorStyle>
                    value={cursorStyle}
                    ariaLabel={t('set.cursorStyle')}
                    layoutGroupId="settings-cursor"
                    size="xs"
                    options={[
                      { value: 'bar', label: 'Bar' },
                      { value: 'block', label: 'Block' },
                      { value: 'underline', label: 'Underline' },
                    ]}
                    onChange={(v) => patch({ cursor_style: v })}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.ghostOpacity')}</div>
                  <div className="settings-row-desc">
                    Transparency of live Learn While Typing command suggestions ({Math.round(ghostOpacity * 100)}%).
                  </div>
                </div>
                <div className="settings-control" style={{ alignItems: 'center', gap: 10 }}>
                  <Slider
                    value={ghostOpacity}
                    min={0.15}
                    max={0.85}
                    step={0.05}
                    ariaLabel={t('set.ghostOpacity')}
                    onChange={(v) => patch({ ghost_opacity: Number(v.toFixed(2)) })}
                  />
                  <span className="mono" style={{ width: 38, textAlign: 'end', fontSize: 12 }}>
                    {Math.round(ghostOpacity * 100)}%
                  </span>
                </div>
              </div>

              <div>
                <MiniTerminalPreview
                  cursorStyle={cursorStyle}
                  ghostOpacity={ghostOpacity}
                  fontSize={settings.font_size}
                  lineHeight={settings.line_height}
                  fontFamily={settings.font_family}
                  compact
                />
              </div>
            </div>
          )}

          {section === 'learning' && (
            <div className="settings-section">
              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.assistantMode')}</div>
                  <div className="settings-row-desc">
                    Guided shows full ghost commands, Assisted shows syntax skeletons, Independent hides automatic hints.
                  </div>
                </div>
                <div className="settings-control" style={{ width: 'auto' }}>
                  <SegmentedControl<AssistantMode>
                    value={settings.assistant_mode}
                    ariaLabel={t('set.assistantMode')}
                    layoutGroupId="settings-assist"
                    size="xs"
                    options={[
                      { value: 'guided', label: 'Guided' },
                      { value: 'subtle', label: 'Assisted' },
                      { value: 'off', label: 'Independent' },
                    ]}
                    onChange={(v) => patch({ assistant_mode: v })}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.termMode')}</div>
                  <div className="settings-row-desc">
                    Learn enables coaching strips and guided notes; Pro gives a minimal authentic shell.
                  </div>
                </div>
                <div className="settings-control" style={{ width: 'auto' }}>
                  <SegmentedControl<TerminalMode>
                    value={settings.terminal_mode}
                    ariaLabel={t('set.termMode')}
                    layoutGroupId="settings-term-mode"
                    size="xs"
                    options={[
                      { value: 'learn', label: 'Learn' },
                      { value: 'pro', label: 'Pro' },
                    ]}
                    onChange={(v) => patch({ terminal_mode: v })}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.errorMode')}</div>
                  <div className="settings-row-desc">
                    Append root-cause explanations and suggested fixes below standard Linux stderr.
                  </div>
                </div>
                <div className="settings-control" style={{ width: 'auto' }}>
                  <SegmentedControl<ErrorMode>
                    value={settings.error_mode}
                    ariaLabel={t('set.errorMode')}
                    layoutGroupId="settings-error-mode"
                    size="xs"
                    options={[
                      { value: 'educational', label: 'Educational' },
                      { value: 'standard', label: 'Standard' },
                    ]}
                    onChange={(v) => patch({ error_mode: v })}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.dailyGoal')}</div>
                  <div className="settings-row-desc">Daily XP target tracked on your Home dashboard and Analytics.</div>
                </div>
                <div className="settings-control" style={{ width: 120 }}>
                  <input
                    type="number"
                    min={25}
                    max={1000}
                    step={25}
                    aria-label={t('set.dailyGoal')}
                    className="text-input mono"
                    style={{ width: '100%', textAlign: 'end' }}
                    value={settings.daily_xp_goal}
                    onChange={(e) => {
                      const val = Number(e.target.value);
                      if (!Number.isNaN(val)) patch({ daily_xp_goal: Math.max(25, Math.min(1000, val)) });
                    }}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.retentionReviews')}</div>
                  <div className="settings-row-desc">{t('set.retentionReviewsDesc')}</div>
                </div>
                <Switch
                  checked={settings.retention_reviews_enabled !== false}
                  aria-label={t('set.retentionReviews')}
                  onCheckedChange={(checked) => patch({ retention_reviews_enabled: checked })}
                />
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">Show Welcome Back Home on launch</div>
                  <div className="settings-row-desc">
                    Open your progress summary and recommended lesson before jumping into the terminal.
                  </div>
                </div>
                <Switch
                  checked={settings.show_welcome_on_start !== false}
                  aria-label="Show Welcome Back Home on launch"
                  onCheckedChange={(checked) => patch({ show_welcome_on_start: checked })}
                />
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.replayOnboarding')}</div>
                  <div className="settings-row-desc">
                    Re-run the first-launch Welcome intro and 4-step distro/assistance setup.
                  </div>
                </div>
                <Button variant="secondary" size="sm" onClick={onReplayOnboarding}>
                  <Sparkles size={13} /> {t('set.replayOnboarding')}
                </Button>
              </div>
            </div>
          )}

          {section === 'audio' && (
            <div className="settings-section">
              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">Sound effects</div>
                  <div className="settings-row-desc">
                    Subtle offline audio cues after user actions. Never autoplays on startup.
                  </div>
                </div>
                <Switch
                  checked={settings.sound_enabled}
                  aria-label="Enable sound effects"
                  onCheckedChange={(checked) => patch({ sound_enabled: checked })}
                />
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">Master volume</div>
                  <div className="settings-row-desc">Keep feedback comfortable for long sessions ({Math.round(soundVolume * 100)}%).</div>
                </div>
                <div className="settings-control" style={{ alignItems: 'center', gap: 10 }}>
                  <Slider
                    value={soundVolume}
                    min={0}
                    max={1}
                    step={0.05}
                    ariaLabel="Master sound volume"
                    onChange={(v) => patch({ sound_volume: Number(v.toFixed(2)) })}
                  />
                  <span className="mono" style={{ width: 38, textAlign: 'end', fontSize: 12 }}>
                    {Math.round(soundVolume * 100)}%
                  </span>
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">Error feedback sounds</div>
                  <div className="settings-row-desc">Play a low soft tap when a command or quiz answer fails.</div>
                </div>
                <Switch
                  checked={settings.sound_errors}
                  aria-label="Error feedback sounds"
                  onCheckedChange={(checked) => patch({ sound_errors: checked })}
                />
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">Achievement &amp; level-up sounds</div>
                  <div className="settings-row-desc">Play subtle chimes on badges, milestones, and level ups.</div>
                </div>
                <Switch
                  checked={settings.sound_achievements}
                  aria-label="Achievement and level-up sounds"
                  onCheckedChange={(checked) => patch({ sound_achievements: checked })}
                />
              </div>

              <div>
                <h2 className="dock-section-title" style={{ marginBottom: 8 }}>Preview Offline Sound Assets</h2>
                <div className="sound-list">
                  {SOUND_CATALOG.map((item) => (
                    <div key={item.id} className="sound-item">
                      <div style={{ minWidth: 0 }}>
                        <div style={{ fontSize: 12.5, fontWeight: 550, color: 'var(--text-primary)' }}>
                          {item.label}
                        </div>
                        <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                          {item.description}
                        </div>
                      </div>
                      <Button
                        variant="ghost"
                        size="xs"
                        aria-label={`Preview ${item.label}`}
                        onClick={() => previewSound(item.id)}
                      >
                        <Play size={11} /> Preview
                      </Button>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          )}

          {section === 'motion' && (
            <div className="settings-section">
              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.immersiveTitle')}</div>
                  <div className="settings-row-desc">{t('set.immersiveDesc')}</div>
                </div>
                {onToggleImmersive && (
                  <Button
                    variant={immersiveMode ? 'secondary' : 'primary'}
                    size="sm"
                    onClick={onToggleImmersive}
                  >
                    <Maximize2 size={13} />
                    <span>{immersiveMode ? t('imm.exitMode') : t('imm.enterMode')}</span>
                  </Button>
                )}
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.immersiveRemember')}</div>
                  <div className="settings-row-desc">{t('set.immersiveRememberDesc')}</div>
                </div>
                <Switch
                  checked={settings.immersive_remember_on_restart !== false}
                  aria-label={t('set.immersiveRemember')}
                  onCheckedChange={(checked) =>
                    patch({ immersive_remember_on_restart: checked })
                  }
                />
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.immersiveBoot')}</div>
                  <div className="settings-row-desc">{t('set.immersiveBootDesc')}</div>
                </div>
                <Switch
                  checked={settings.immersive_boot_sequence !== false}
                  aria-label={t('set.immersiveBoot')}
                  onCheckedChange={(checked) =>
                    patch({ immersive_boot_sequence: checked })
                  }
                />
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.immersiveShortcut')}</div>
                  <div className="settings-row-desc">{t('set.immersiveShortcutDesc')}</div>
                </div>
                <div className="settings-control" style={{ width: 'auto' }}>
                  <SegmentedControl<ImmersiveShortcut>
                    value={settings.immersive_shortcut || 'F11'}
                    ariaLabel={t('set.immersiveShortcut')}
                    layoutGroupId="settings-immersive-shortcut"
                    size="xs"
                    options={[
                      { value: 'F11', label: 'F11' },
                      { value: 'Ctrl+Shift+F', label: 'Ctrl+Shift+F' },
                      { value: 'Alt+Enter', label: 'Alt+Enter' },
                    ]}
                    onChange={(v) => patch({ immersive_shortcut: v })}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">UI animations &amp; transitions</div>
                  <div className="settings-row-desc">Subtle motion for view switches, sidebar indicator, and banners.</div>
                </div>
                <Switch
                  checked={settings.animations_enabled}
                  aria-label="UI animations and transitions"
                  onCheckedChange={(checked) => patch({ animations_enabled: checked })}
                />
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">Reduced motion mode</div>
                  <div className="settings-row-desc">
                    Force minimal motion even if your operating system does not enable reduced motion.
                  </div>
                </div>
                <Switch
                  checked={settings.reduced_motion}
                  aria-label="Reduced motion mode"
                  onCheckedChange={(checked) => patch({ reduced_motion: checked })}
                />
              </div>

              <div className="settings-row">
                <div className="settings-row-text">
                  <div className="settings-row-title">{t('set.language')}</div>
                  <div className="settings-row-desc">Mirrors interface chrome for Arabic RTL while keeping terminals LTR.</div>
                </div>
                <div className="settings-control" style={{ width: 'auto' }}>
                  <SegmentedControl<UiLanguage>
                    value={settings.language || 'en'}
                    ariaLabel={t('set.language')}
                    layoutGroupId="settings-lang"
                    size="xs"
                    options={[
                      { value: 'en', label: 'English (LTR)' },
                      { value: 'ar', label: 'العربية (RTL)' },
                    ]}
                    onChange={(lang) => {
                      patch({ language: lang });
                      notify(
                        lang === 'ar'
                          ? 'تم تحويل لغة الواجهة إلى العربية.'
                          : 'Interface language switched to English.',
                      );
                    }}
                  />
                </div>
              </div>

              <div style={{ marginTop: 6 }}>
                <h2 className="dock-section-title" style={{ marginBottom: 8 }}>{t('set.shortcuts')}</h2>
                <table className="data-table">
                  <tbody>
                    {SHORTCUTS.map(([keys, desc]) => (
                      <tr key={keys}>
                        <td style={{ width: 220 }}>
                          <span className="tag" dir="ltr">{keys}</span>
                        </td>
                        <td style={{ color: 'var(--text-secondary)' }}>{desc}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          )}

          {section === 'data' && (
            <div className="settings-section">
              <div className="panel-card">
                <h2 className="dock-section-title" style={{ marginBottom: 8 }}>{t('set.updates')}</h2>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 14, flexWrap: 'wrap' }}>
                  <div style={{ fontSize: 12, color: 'var(--text-secondary)', display: 'flex', flexDirection: 'column', gap: 4 }}>
                    <div>
                      About: <strong style={{ color: 'var(--text-primary)' }}>NexShell</strong>{' '}
                      <span className="mono" dir="ltr">v{appVersion}</span> · Semantic Versioning · Safe simulated Rust engine · MIT License
                    </div>
                    <div>Repository: <span className="mono" dir="ltr">{repo}</span></div>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 10, marginTop: 4 }}>
                      <Switch
                        checked={settings.auto_check_updates}
                        aria-label="Automatically check for updates on startup"
                        onCheckedChange={(checked) => patch({ auto_check_updates: checked })}
                      />
                      <span>Check for signed updates automatically on launch</span>
                    </div>
                  </div>
                  <Button variant="primary" size="sm" onClick={onCheckUpdates}>
                    <RefreshCw size={13} /> {t('set.checkUpdates')}
                  </Button>
                </div>
              </div>

              <div className="panel-card">
                <h2 className="dock-section-title" style={{ marginBottom: 8 }}>{t('set.localData')}</h2>
                <div style={{ fontSize: 11.5, color: 'var(--text-muted)', marginBottom: 12 }}>
                  Stored locally in: <span className="mono" dir="ltr">{dataDir}</span>
                </div>
                <div style={{ display: 'flex', gap: 8, marginBottom: 12, flexWrap: 'wrap' }}>
                  <Button variant="secondary" size="sm" onClick={() => void handleExport()}>
                    <Download size={13} /> {t('set.exportProgress')}
                  </Button>
                  <Button variant="danger" size="sm" onClick={() => setResetOpen(true)}>
                    <RotateCcw size={13} /> {t('set.resetVfs')}
                  </Button>
                </div>
                <div style={{ display: 'flex', gap: 8, alignItems: 'flex-start' }}>
                  <textarea
                    className="textarea-input mono"
                    dir="ltr"
                    rows={2}
                    style={{ flex: 1, fontSize: 11.5 }}
                    placeholder="Paste exported progress JSON here to restore..."
                    value={importText}
                    onChange={(e) => setImportText(e.target.value)}
                  />
                  <Button variant="secondary" size="sm" onClick={() => void handleImport()}>
                    <Upload size={13} /> {t('set.importProgress')}
                  </Button>
                </div>
              </div>

              <div>
                <h2 className="dock-section-title" style={{ marginBottom: 10 }}>
                  {t('set.tabPlugins')} ({enabledCount}/{plugins.length})
                </h2>
                <PluginManagerPanel
                  plugins={plugins}
                  apiVersion={pluginApiVersion}
                  onInstallPlugin={onInstallPlugin}
                  onTogglePlugin={onTogglePlugin}
                  onUninstallPlugin={onUninstallPlugin}
                  onTryCommand={onTryCommand}
                  notify={notify}
                />
              </div>
            </div>
          )}
        </div>
      </div>

      <Dialog open={resetOpen} onOpenChange={setResetOpen}>
        <DialogContent size="sm">
          <DialogHeader>
            <DialogTitle>{t('set.resetVfs')}</DialogTitle>
            <DialogDescription>
              This resets the active distribution virtual filesystem to its initial state. An automatic safety snapshot is saved beforehand. Your XP, lessons, and settings remain intact.
            </DialogDescription>
          </DialogHeader>
          <DialogBody>
            <span style={{ fontSize: 12.5, color: 'var(--text-secondary)' }}>
              You can restore the previous filesystem anytime under Distros → Snapshots &amp; Restore.
            </span>
          </DialogBody>
          <DialogFooter>
            <Button variant="secondary" size="sm" onClick={() => setResetOpen(false)}>Cancel</Button>
            <Button
              variant="danger"
              size="sm"
              onClick={() => {
                setResetOpen(false);
                onResetVfs();
              }}
            >
              <RotateCcw size={13} /> Reset Filesystem
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
};
