import React, { useState } from 'react';
import { Download, Upload, RotateCcw, RefreshCw } from 'lucide-react';
import { api } from '../../api/bridge';
import type { AppSettings, AssistantMode } from '../../api/types';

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
  onSaveSettings: (s: AppSettings) => void;
  onResetVfs: () => void;
  onCheckUpdates: () => void;
  onProgressImported: () => void;
  notify: (msg: string) => void;
}

export const SettingsView: React.FC<Props> = ({
  settings,
  appVersion,
  repo,
  dataDir,
  onSaveSettings,
  onResetVfs,
  onCheckUpdates,
  onProgressImported,
  notify,
}) => {
  const [importText, setImportText] = useState('');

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
    <div className="page-scroll" style={{ maxWidth: 860 }}>
      <div className="page-header">
        <div>
          <h1 className="page-title">Settings</h1>
          <p className="page-subtitle">Customize terminal themes, typography, learning goals, and incremental updates.</p>
        </div>
        <span className="tag">v{appVersion}</span>
      </div>

      <div className="panel-card" style={{ marginBottom: 14 }}>
        <h2 className="dock-section-title">Terminal Color Theme</h2>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 10 }}>
          {THEMES.map((t) => {
            const active = settings.theme === t.id;
            return (
              <button
                key={t.id}
                onClick={() => patch({ theme: t.id })}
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
                <span style={{ fontWeight: 600 }}>{t.label}</span>
                <span style={{ display: 'flex', gap: 4 }}>
                  {t.swatch.map((col) => (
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
          <span className="dock-section-title">Font Size ({settings.font_size}px)</span>
          <input
            type="range"
            min={12}
            max={20}
            value={settings.font_size}
            onChange={(e) => patch({ font_size: Number(e.target.value) })}
          />
        </label>

        <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <span className="dock-section-title">Line Height ({settings.line_height.toFixed(1)})</span>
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
          <span className="dock-section-title">Default Assistant Mode</span>
          <select
            className="select-input"
            value={settings.assistant_mode}
            onChange={(e) => patch({ assistant_mode: e.target.value as AssistantMode })}
          >
            <option value="guided">Guided (Syntax + Args + Flags + Errors)</option>
            <option value="subtle">Subtle (Compact syntax bar + Errors)</option>
            <option value="off">Off (Independent mode)</option>
          </select>
        </label>

        <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <span className="dock-section-title">Daily XP Goal</span>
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
      </div>

      <div className="panel-card" style={{ marginBottom: 14 }}>
        <h2 className="dock-section-title">GitHub Incremental Updates</h2>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12 }}>
          <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
            <div>Repository: <span className="mono">{repo}</span></div>
            <div>Current version: <span className="mono">v{appVersion}</span></div>
            <label style={{ display: 'flex', alignItems: 'center', gap: 6, marginTop: 6 }}>
              <input
                type="checkbox"
                checked={settings.auto_check_updates}
                onChange={(e) => patch({ auto_check_updates: e.target.checked })}
              />
              Check for updates automatically on startup
            </label>
          </div>
          <button className="icon-btn primary" onClick={onCheckUpdates}>
            <RefreshCw size={13} /> Check for Updates Now
          </button>
        </div>
      </div>

      <div className="panel-card">
        <h2 className="dock-section-title">Local Data & Environment</h2>
        <div style={{ fontSize: 11, color: 'var(--text-muted)', marginBottom: 10 }}>
          Stored locally in: <span className="mono">{dataDir}</span>
        </div>
        <div style={{ display: 'flex', gap: 8, marginBottom: 12 }}>
          <button className="icon-btn" onClick={() => void handleExport()}>
            <Download size={13} /> Export Progress JSON
          </button>
          <button className="icon-btn danger" onClick={onResetVfs}>
            <RotateCcw size={13} /> Reset Virtual Filesystem
          </button>
        </div>
        <div style={{ display: 'flex', gap: 8 }}>
          <textarea
            className="textarea-input mono"
            rows={2}
            style={{ flex: 1, fontSize: 11 }}
            placeholder="Paste exported progress JSON here to restore..."
            value={importText}
            onChange={(e) => setImportText(e.target.value)}
          />
          <button className="icon-btn" onClick={() => void handleImport()}>
            <Upload size={13} /> Import
          </button>
        </div>
      </div>
    </div>
  );
};
