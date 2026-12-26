import React, { useState } from 'react';
import { Download, Plug, RefreshCw, RotateCcw, Upload } from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  AppSettings,
  AssistantMode,
  ErrorMode,
  InstalledPlugin,
  TerminalMode,
  UiLanguage,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { PluginManagerPanel } from './PluginManagerPanel';

const SHORTCUTS = [
  ['Ctrl+1 .. Ctrl+7', 'Switch sidebar view (Shell, Academy, Docs, Progress, Distros, Settings, Scripts)'],
  ['Ctrl+Shift+T', 'New terminal tab'],
  ['Ctrl+Shift+W', 'Close focused terminal tab'],
  ['F2', 'Rename focused terminal tab'],
  ['Alt+Left / Alt+Right', 'Cycle between open tabs'],
  ['Ctrl+Shift+D', 'Toggle vertical split pane (side-by-side)'],
  ['Ctrl+Shift+H', 'Toggle horizontal split pane (top/bottom)'],
  ['Ctrl+Shift+O', 'Switch focus between split panes'],
  ['Ctrl+Shift+E / Ctrl+B', 'Toggle live Visual Filesystem Explorer'],
  ['Ctrl+Shift+M', 'Toggle Learn Mode / Pro Mode'],
  ['Tab / Ctrl+Space', 'Context-aware autocomplete'],
  ['Ctrl+R', 'Reverse command history search'],
  ['Ctrl+L', 'Clear focused terminal viewport'],
];

const THEMES = [
  { id: 'nexshell-dark', label: 'NexShell Dark', swatch: ['#0a0e14', '#10b981', '#22d3ee'] },
  { id: 'ubuntu-yaru', label: 'Ubuntu Yaru', swatch: ['#1c1018', '#e95420', '#f4a261'] },
  { id: 'kali-tactical', label: 'Kali Tactical', swatch: ['#070b14', '#2777ff', '#00d4ff'] },
  { id: 'arch-nord', label: 'Arch Nord', swatch: ['#242933', '#88c0d0', '#a3be8c'] },
  { id: 'gruvbox-dark', label: 'Gruvbox Dark', swatch: ['#1d2021', '#b8bb26', '#fabd2f'] },
  { id: 'catppuccin-mocha', label: 'Catppuccin Mocha', swatch: ['#11111b', '#a6e3a1', '#cba6f7'] },
];

interface Props {
  settings: AppSettings;
  appVersion: string;
  repo: string;
  dataDir: string;
  plugins: InstalledPlugin[];
  pluginApiVersion: string;
  onSaveSettings: (s: AppSettings) => void;
  onResetVfs: () => void;
  onCheckUpdates: () => void;
  onProgressImported: () => void;
  onInstallPlugin: (rawJson: string) => Promise<InstalledPlugin[]>;
  onTogglePlugin: (pluginId: string, enabled: boolean) => Promise<InstalledPlugin[]>;
  onUninstallPlugin: (pluginId: string) => Promise<InstalledPlugin[]>;
  onTryCommand: (cmd: string) => void;
  notify: (msg: string) => void;
}

export const SettingsView: React.FC<Props> = ({
  settings,
  appVersion,
  repo,
  dataDir,
  plugins,
  pluginApiVersion,
  onSaveSettings,
  onResetVfs,
  onCheckUpdates,
  onProgressImported,
  onInstallPlugin,
  onTogglePlugin,
  onUninstallPlugin,
  onTryCommand,
  notify,
}) => {
  const { t } = useI18n();
  const [tab, setTab] = useState<'general' | 'plugins'>('general');
  const [importText, setImportText] = useState('');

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

  return (
    <div className="page-scroll" style={{ maxWidth: 920 }}>
      <div className="page-header">
        <div>
          <h1 className="page-title">{t('set.title')}</h1>
          <p className="page-subtitle">{t('set.sub')}</p>
        </div>
        <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
          <div className="mode-toggle" role="tablist" aria-label="Settings sections">
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'general'}
              className={tab === 'general' ? 'active' : ''}
              onClick={() => setTab('general')}
            >
              {t('set.tabGeneral')}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'plugins'}
              className={tab === 'plugins' ? 'active' : ''}
              onClick={() => setTab('plugins')}
            >
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                <Plug size={12} /> {t('set.tabPlugins')} ({enabledCount}/{plugins.length})
              </span>
            </button>
          </div>
          <span className="tag" dir="ltr">v{appVersion}</span>
        </div>
      </div>

      {tab === 'plugins' ? (
        <PluginManagerPanel
          plugins={plugins}
          apiVersion={pluginApiVersion}
          onInstallPlugin={onInstallPlugin}
          onTogglePlugin={onTogglePlugin}
          onUninstallPlugin={onUninstallPlugin}
          onTryCommand={onTryCommand}
          notify={notify}
        />
      ) : (
        <>
          <div className="panel-card" style={{ marginBottom: 14 }}>
            <h2 className="dock-section-title">{t('set.theme')}</h2>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 10 }}>
              {THEMES.map((th) => {
                const active = settings.theme === th.id;
                return (
                  <button
                    key={th.id}
                    type="button"
                    onClick={() => patch({ theme: th.id })}
                    style={{
                      padding: '10px 12px',
                      borderRadius: 4,
                      border: `1px solid ${active ? 'var(--accent)' : 'var(--border)'}`,
                      background: active ? 'var(--accent-dim)' : 'var(--bg-term)',
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'space-between',
                    }}
                  >
                    <span style={{ fontWeight: 600 }}>{th.label}</span>
                    <span style={{ display: 'flex', gap: 4 }}>
                      {th.swatch.map((col) => (
                        <span key={col} style={{ width: 12, height: 12, borderRadius: 2, background: col, border: '1px solid rgba(255,255,255,0.2)' }} />
                      ))}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="panel-card" style={{ marginBottom: 14, display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 16 }}>
            <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <span className="dock-section-title">{t('set.language')}</span>
              <select
                className="select-input"
                value={settings.language || 'en'}
                onChange={(e) => {
                  const lang = e.target.value as UiLanguage;
                  patch({ language: lang });
                  notify(lang === 'ar' ? 'تم تحويل لغة الواجهة إلى العربية.' : 'Interface language switched to English.');
                }}
              >
                <option value="en">English (LTR)</option>
                <option value="ar">العربية (RTL)</option>
              </select>
            </label>

            <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <span className="dock-section-title">{t('set.dailyGoal')}</span>
              <input
                type="number"
                min={25}
                max={1000}
                step={25}
                className="text-input"
                value={settings.daily_xp_goal}
                onChange={(e) => patch({ daily_xp_goal: Number(e.target.value) || 150 })}
              />
            </label>

            <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <span className="dock-section-title">{t('set.fontSize')} ({settings.font_size}px)</span>
              <input
                type="range"
                min={12}
                max={20}
                value={settings.font_size}
                onChange={(e) => patch({ font_size: Number(e.target.value) })}
              />
            </label>

            <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <span className="dock-section-title">{t('set.lineHeight')} ({settings.line_height.toFixed(1)})</span>
              <input
                type="range"
                min={1.2}
                max={1.9}
                step={0.1}
                value={settings.line_height}
                onChange={(e) => patch({ line_height: Number(e.target.value) })}
              />
            </label>

            <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <span className="dock-section-title">{t('set.termMode')}</span>
              <select
                className="select-input"
                value={settings.terminal_mode}
                onChange={(e) => patch({ terminal_mode: e.target.value as TerminalMode })}
              >
                <option value="learn">Learn Mode (Hints, Breakdowns &amp; Guided Errors)</option>
                <option value="pro">Pro Mode (Minimal Terminal, Full Autocomplete)</option>
              </select>
            </label>

            <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <span className="dock-section-title">{t('set.errorMode')}</span>
              <select
                className="select-input"
                value={settings.error_mode}
                onChange={(e) => patch({ error_mode: e.target.value as ErrorMode })}
              >
                <option value="educational">Educational (Linux Error + Cause + Fix + Lessons)</option>
                <option value="standard">Standard (Authentic Linux stderr Only)</option>
              </select>
            </label>

            <label style={{ display: 'flex', flexDirection: 'column', gap: 6, gridColumn: '1 / -1' }}>
              <span className="dock-section-title">{t('set.assistantMode')}</span>
              <select
                className="select-input"
                value={settings.assistant_mode}
                onChange={(e) => patch({ assistant_mode: e.target.value as AssistantMode })}
              >
                <option value="guided">Guided (Syntax + Breakdown + Flags + Examples)</option>
                <option value="subtle">Subtle (Compact syntax bar + Next step)</option>
                <option value="off">Off (No inline hints; autocomplete stays active)</option>
              </select>
            </label>
          </div>

          <div className="panel-card" style={{ marginBottom: 14 }}>
            <h2 className="dock-section-title">{t('set.shortcuts')}</h2>
            <table className="data-table">
              <tbody>
                {SHORTCUTS.map(([keys, desc]) => (
                  <tr key={keys}>
                    <td style={{ width: 210 }}>
                      <span className="tag" dir="ltr">{keys}</span>
                    </td>
                    <td style={{ color: 'var(--text-secondary)' }}>{desc}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="panel-card" style={{ marginBottom: 14 }}>
            <h2 className="dock-section-title">{t('set.updates')}</h2>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12 }}>
              <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                <div>Repository: <span className="mono" dir="ltr">{repo}</span></div>
                <div>Current version: <span className="mono" dir="ltr">v{appVersion}</span></div>
                <label style={{ display: 'flex', alignItems: 'center', gap: 6, marginTop: 6 }}>
                  <input
                    type="checkbox"
                    checked={settings.auto_check_updates}
                    onChange={(e) => patch({ auto_check_updates: e.target.checked })}
                  />
                  Check for updates automatically on startup
                </label>
              </div>
              <button type="button" className="icon-btn primary" onClick={onCheckUpdates}>
                <RefreshCw size={13} /> {t('set.checkUpdates')}
              </button>
            </div>
          </div>

          <div className="panel-card">
            <h2 className="dock-section-title">{t('set.localData')}</h2>
            <div style={{ fontSize: 11, color: 'var(--text-muted)', marginBottom: 10 }}>
              Stored locally in: <span className="mono" dir="ltr">{dataDir}</span>
            </div>
            <div style={{ display: 'flex', gap: 8, marginBottom: 12 }}>
              <button type="button" className="icon-btn" onClick={() => void handleExport()}>
                <Download size={13} /> {t('set.exportProgress')}
              </button>
              <button type="button" className="icon-btn danger" onClick={onResetVfs}>
                <RotateCcw size={13} /> {t('set.resetVfs')}
              </button>
            </div>
            <div style={{ display: 'flex', gap: 8 }}>
              <textarea
                className="textarea-input mono"
                dir="ltr"
                rows={2}
                style={{ flex: 1, fontSize: 11 }}
                placeholder="Paste exported progress JSON here to restore..."
                value={importText}
                onChange={(e) => setImportText(e.target.value)}
              />
              <button type="button" className="icon-btn" onClick={() => void handleImport()}>
                <Upload size={13} /> {t('set.importProgress')}
              </button>
            </div>
          </div>
        </>
      )}
    </div>
  );
};
