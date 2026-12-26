import React, { useState } from 'react';
import {
  AlertTriangle,
  BookOpen,
  CheckCircle2,
  FileUp,
  Play,
  Plug,
  Power,
  ShieldCheck,
  Terminal,
  Trash2,
} from 'lucide-react';
import type { InstalledPlugin } from '../../api/types';

interface Props {
  plugins: InstalledPlugin[];
  apiVersion: string;
  onInstallPlugin: (rawJson: string) => Promise<InstalledPlugin[]>;
  onTogglePlugin: (pluginId: string, enabled: boolean) => Promise<InstalledPlugin[]>;
  onUninstallPlugin: (pluginId: string) => Promise<InstalledPlugin[]>;
  onTryCommand: (cmd: string) => void;
  notify: (msg: string) => void;
}

const STARTER_PLUGIN_TEMPLATE = JSON.stringify(
  {
    api_version: '1.0',
    id: 'hello-lab',
    name: 'Hello Lab Helper',
    version: '1.0.0',
    min_app_version: '1.0.0',
    author: 'Community Author',
    description: 'Adds a safe sandboxed greeting command and quick cheat-sheet module.',
    permissions: ['read_env'],
    commands: [
      {
        name: 'greet',
        summary: 'Print a sandboxed welcome banner with current user and directory.',
        syntax: 'greet [NAME]',
        args: [{ name: 'NAME', description: 'Optional name to greet' }],
        flags: [],
        examples: ['greet', 'greet Linux'],
        action: {
          kind: 'print_template',
          template: 'Hello {{arg1}} from {{user}}@{{hostname}} ({{distro}}) in {{cwd}}!',
        },
      },
    ],
    modules: [
      {
        title: 'Custom Plugin Quick Guide',
        summary: 'How declarative NexShell plugins extend the terminal safely.',
        content: 'Plugins run entirely inside the simulator with explicit permissions — never on the host OS.',
        tips: ['Try running greet inside the shell after installing.'],
        example_commands: ['greet', 'help'],
      },
    ],
  },
  null,
  2,
);

export const PluginManagerPanel: React.FC<Props> = ({
  plugins,
  apiVersion,
  onInstallPlugin,
  onTogglePlugin,
  onUninstallPlugin,
  onTryCommand,
  notify,
}) => {
  const [rawJson, setRawJson] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);

  const handleInstall = async () => {
    setError(null);
    if (!rawJson.trim()) {
      setError('Paste a plugin manifest JSON or upload a .json file.');
      return;
    }
    setInstalling(true);
    try {
      await onInstallPlugin(rawJson);
      setRawJson('');
    } catch (err) {
      setError(String(err));
    } finally {
      setInstalling(false);
    }
  };

  const handleUpload = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        setRawJson(reader.result);
        notify(`Loaded ${file.name}`);
      }
    };
    reader.readAsText(file);
  };

  const handleToggle = async (plugin: InstalledPlugin) => {
    setError(null);
    setBusyId(plugin.manifest.id);
    try {
      await onTogglePlugin(plugin.manifest.id, !plugin.enabled);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleUninstall = async (plugin: InstalledPlugin) => {
    setError(null);
    setBusyId(plugin.manifest.id);
    try {
      await onUninstallPlugin(plugin.manifest.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div className="plugins-wrap">
      <div className="notice-banner" style={{ borderColor: 'rgba(16, 185, 129, 0.35)', background: 'rgba(16, 185, 129, 0.08)', color: 'var(--text-primary)' }}>
        <ShieldCheck size={16} color="var(--accent)" />
        <span>
          <strong>Plugin API v{apiVersion} Sandbox:</strong> Plugins are declarative JSON manifests validated for API compatibility, built-in command collision prevention, and strict permissions. They cannot spawn host processes, and VFS writes are locked to <code>/tmp/</code> and <code>~/</code>.
        </span>
      </div>

      {error && <div className="creator-error">{error}</div>}

      <div className="plugin-list">
        {plugins.map((plugin) => {
          const m = plugin.manifest;
          const isBusy = busyId === m.id;
          return (
            <article key={m.id} className={`panel-card plugin-card ${plugin.enabled ? 'enabled' : ''}`}>
              <div className="plugin-card-head">
                <div>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <Plug size={14} color={plugin.enabled ? 'var(--accent)' : 'var(--text-muted)'} />
                    <strong style={{ fontSize: 15 }}>{m.name}</strong>
                    <span className="tag mono">v{m.version}</span>
                    <span className="tag mono">API {m.api_version}</span>
                    {plugin.built_in_sample && <span className="tag">bundled</span>}
                    {plugin.compatible ? (
                      <span className="tag green" style={{ display: 'inline-flex', alignItems: 'center', gap: 3 }}>
                        <CheckCircle2 size={10} /> compatible
                      </span>
                    ) : (
                      <span className="tag red" style={{ display: 'inline-flex', alignItems: 'center', gap: 3 }}>
                        <AlertTriangle size={10} /> incompatible
                      </span>
                    )}
                  </div>
                  <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 3 }}>
                    id: <span className="mono" dir="ltr">{m.id}</span> · by {m.author} · {plugin.compatibility_note}
                  </div>
                </div>
                <div style={{ display: 'flex', gap: 6, flexShrink: 0 }}>
                  <button
                    type="button"
                    className={`icon-btn ${plugin.enabled ? 'primary' : ''}`}
                    disabled={isBusy}
                    onClick={() => void handleToggle(plugin)}
                  >
                    <Power size={12} /> {plugin.enabled ? 'Enabled' : 'Disabled'}
                  </button>
                  <button
                    type="button"
                    className="icon-btn danger"
                    disabled={isBusy}
                    onClick={() => void handleUninstall(plugin)}
                    title="Uninstall plugin"
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              </div>

              <p style={{ fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.5 }}>{m.description}</p>

              <div className="plugin-meta-grid">
                <div>
                  <div className="distro-meta-label">Permissions</div>
                  <div className="distro-pill-list" dir="ltr">
                    {m.permissions.length === 0 ? (
                      <span className="tag">none</span>
                    ) : (
                      m.permissions.map((perm) => (
                        <span key={perm} className="tag amber mono">{perm}</span>
                      ))
                    )}
                  </div>
                </div>
                <div>
                  <div className="distro-meta-label">
                    <BookOpen size={11} /> Educational Modules ({m.modules.length})
                  </div>
                  <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                    {m.modules.length === 0 ? 'None' : m.modules.map((mod) => mod.title).join(', ')}
                  </div>
                </div>
              </div>

              {m.commands.length > 0 && (
                <div>
                  <div className="distro-meta-label" style={{ marginBottom: 4 }}>
                    <Terminal size={11} /> Registered Commands ({m.commands.length})
                  </div>
                  <div className="plugin-cmd-list">
                    {m.commands.map((cmd) => (
                      <div key={cmd.name} className="plugin-cmd-row">
                        <div style={{ minWidth: 0 }}>
                          <span className="mono" dir="ltr" style={{ color: 'var(--tok-cmd)', fontWeight: 700 }}>
                            {cmd.syntax}
                          </span>
                          <span style={{ color: 'var(--text-muted)', marginInlineStart: 8, fontSize: 11 }}>
                            {cmd.summary}
                          </span>
                        </div>
                        {plugin.enabled && (
                          <button
                            type="button"
                            className="icon-btn"
                            onClick={() => onTryCommand(cmd.examples[0] || cmd.name)}
                          >
                            <Play size={10} /> Try
                          </button>
                        )}
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </article>
          );
        })}
      </div>

      <div className="panel-card">
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, marginBottom: 10, flexWrap: 'wrap' }}>
          <h2 className="dock-section-title" style={{ marginBottom: 0 }}>Install Plugin from JSON</h2>
          <div style={{ display: 'flex', gap: 6 }}>
            <label className="icon-btn" style={{ cursor: 'pointer' }}>
              <FileUp size={13} /> Upload .json
              <input type="file" accept=".json,application/json" hidden onChange={handleUpload} />
            </label>
            <button type="button" className="icon-btn" onClick={() => setRawJson(STARTER_PLUGIN_TEMPLATE)}>
              Load Starter Template
            </button>
          </div>
        </div>
        <textarea
          className="textarea-input mono"
          dir="ltr"
          rows={10}
          placeholder="Paste a NexShell Plugin API v1.0 manifest JSON here..."
          value={rawJson}
          onChange={(e) => setRawJson(e.target.value)}
        />
        <div style={{ display: 'flex', justifyContent: 'flex-end', marginTop: 10 }}>
          <button type="button" className="icon-btn primary" disabled={installing} onClick={() => void handleInstall()}>
            <Plug size={13} /> {installing ? 'Validating & Installing...' : 'Validate & Install Plugin'}
          </button>
        </div>
      </div>
    </div>
  );
};
