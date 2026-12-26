import React, { useState } from 'react';
import {
  AlertTriangle,
  Archive,
  BookOpen,
  Camera,
  Check,
  Folder,
  FileCode2,
  Package,
  Play,
  RotateCcw,
  ShieldAlert,
  Trash2,
} from 'lucide-react';
import type { DistroId, DistroProfile, SnapshotMeta } from '../../api/types';
import { useI18n } from '../../i18n/context';

interface Props {
  distros: DistroProfile[];
  activeId: DistroId;
  snapshots: SnapshotMeta[];
  onSwitch: (id: DistroId) => void;
  onResetVfs: () => void;
  onCreateSnapshot: (name: string, description: string) => Promise<void>;
  onRestoreSnapshot: (snapshotId: string, label: string) => Promise<void>;
  onDeleteSnapshot: (snapshotId: string) => Promise<void>;
  onOpenLesson: (lessonId: string) => void;
  onStartScenario: (scenarioId: string) => void;
  notify: (msg: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatTimestamp(unixSecs: number): string {
  if (!unixSecs) return '—';
  return new Date(unixSecs * 1000).toLocaleString();
}

export const DistroSelector: React.FC<Props> = ({
  distros,
  activeId,
  snapshots,
  onSwitch,
  onResetVfs,
  onCreateSnapshot,
  onRestoreSnapshot,
  onDeleteSnapshot,
  onOpenLesson,
  onStartScenario,
  notify,
}) => {
  const { t } = useI18n();
  const [tab, setTab] = useState<'profiles' | 'snapshots'>('profiles');
  const [snapName, setSnapName] = useState('');
  const [snapDesc, setSnapDesc] = useState('');
  const [busyId, setBusyId] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);

  const handleSaveSnapshot = async (e: React.FormEvent) => {
    e.preventDefault();
    setCreating(true);
    try {
      const name = snapName.trim() || `Snapshot ${new Date().toLocaleTimeString()}`;
      await onCreateSnapshot(name, snapDesc.trim());
      setSnapName('');
      setSnapDesc('');
    } catch (err) {
      notify(String(err));
    } finally {
      setCreating(false);
    }
  };

  const handleRestore = async (snap: SnapshotMeta) => {
    setBusyId(snap.id);
    try {
      await onRestoreSnapshot(snap.id, snap.name);
    } catch (err) {
      notify(String(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleDelete = async (snap: SnapshotMeta) => {
    setBusyId(snap.id);
    try {
      await onDeleteSnapshot(snap.id);
    } catch (err) {
      notify(String(err));
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div className="page-scroll">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t('distro.title')}</h1>
          <p className="page-subtitle">{t('distro.sub')}</p>
        </div>
        <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
          <div className="mode-toggle" role="tablist" aria-label="Distribution and snapshot tabs">
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'profiles'}
              className={tab === 'profiles' ? 'active' : ''}
              onClick={() => setTab('profiles')}
            >
              {t('distro.tabProfiles')} ({distros.length})
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'snapshots'}
              className={tab === 'snapshots' ? 'active' : ''}
              onClick={() => setTab('snapshots')}
            >
              {t('distro.tabSnapshots')} ({snapshots.length})
            </button>
          </div>
          <button type="button" className="icon-btn danger" onClick={onResetVfs}>
            <RotateCcw size={13} /> {t('distro.resetActive')}
          </button>
        </div>
      </div>

      <div className="notice-banner" style={{ marginBottom: 18 }}>
        <AlertTriangle size={15} />
        <span>
          <strong>{t('distro.transparency')}</strong> {t('distro.transparencyBody')}
        </span>
      </div>

      {tab === 'profiles' ? (
        <div className="panel-grid">
          {distros.map((d) => {
            const active = d.id === activeId;
            const repos = d.repositories ?? [];
            const configs = d.config_files ?? [];
            const dirs = d.default_directories ?? [];
            const tools = d.available_tools ?? [];
            const recScenarios = d.recommended_scenario_ids ?? [];

            return (
              <div
                key={d.id}
                className="panel-card distro-card"
                style={{
                  borderColor: active ? d.accent_color : undefined,
                  borderTop: `3px solid ${d.accent_color}`,
                }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                  <div>
                    <div style={{ fontSize: 16, fontWeight: 700 }}>{d.name}</div>
                    <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                      {d.version} ({d.codename}) · {d.shell_name} · {d.package_manager}
                    </div>
                  </div>
                  {active && (
                    <span className="tag green" style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                      <Check size={11} /> {t('distro.active')}
                    </span>
                  )}
                </div>

                <p style={{ fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.5 }}>{d.tagline}</p>

                <div className="code-block" dir="ltr" style={{ fontSize: 11 }}>
                  {d.prompt_style} ls -la
                </div>

                <div className="distro-meta-section">
                  <div className="distro-meta-label">
                    <Package size={11} /> {t('distro.quickRef')}
                  </div>
                  {d.pkg_quick_ref.map((cmd) => (
                    <div key={cmd} className="mono" dir="ltr" style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                      $ {cmd}
                    </div>
                  ))}
                </div>

                {repos.length > 0 && (
                  <div className="distro-meta-section">
                    <div className="distro-meta-label">{t('distro.repos')}</div>
                    <div className="distro-pill-list" dir="ltr">
                      {repos.map((r) => (
                        <span key={r} className="tag mono">{r}</span>
                      ))}
                    </div>
                  </div>
                )}

                {configs.length > 0 && (
                  <div className="distro-meta-section">
                    <div className="distro-meta-label">
                      <FileCode2 size={11} /> {t('distro.configs')}
                    </div>
                    <div className="distro-pill-list" dir="ltr">
                      {configs.slice(0, 4).map((cf) => (
                        <span key={cf} className="distro-path-chip mono">{cf}</span>
                      ))}
                    </div>
                  </div>
                )}

                {dirs.length > 0 && (
                  <div className="distro-meta-section">
                    <div className="distro-meta-label">
                      <Folder size={11} /> {t('distro.dirs')}
                    </div>
                    <div className="distro-pill-list" dir="ltr">
                      {dirs.slice(0, 5).map((dir) => (
                        <span key={dir} className="distro-path-chip mono">{dir}</span>
                      ))}
                    </div>
                  </div>
                )}

                {tools.length > 0 && (
                  <div className="distro-meta-section">
                    <div className="distro-meta-label">{t('distro.tools')}</div>
                    <div className="distro-pill-list" dir="ltr">
                      {tools.slice(0, 8).map((tool) => (
                        <span key={tool} className="tag">{tool}</span>
                      ))}
                    </div>
                  </div>
                )}

                {(d.tutorial_lesson_ids.length > 0 || recScenarios.length > 0) && (
                  <div className="distro-meta-section">
                    {d.tutorial_lesson_ids.length > 0 && (
                      <>
                        <div className="distro-meta-label">
                          <BookOpen size={11} /> {t('distro.recLessons')}
                        </div>
                        <div className="distro-pill-list">
                          {d.tutorial_lesson_ids.slice(0, 3).map((lid) => (
                            <button
                              key={lid}
                              type="button"
                              className="diag-lesson-btn"
                              onClick={() => onOpenLesson(lid)}
                            >
                              {lid}
                            </button>
                          ))}
                        </div>
                      </>
                    )}
                    {recScenarios.length > 0 && (
                      <div style={{ marginTop: 6 }}>
                        <div className="distro-meta-label">
                          <ShieldAlert size={11} /> {t('distro.recChallenges')}
                        </div>
                        <div className="distro-pill-list">
                          {recScenarios.slice(0, 3).map((sid) => (
                            <button
                              key={sid}
                              type="button"
                              className="distro-scenario-btn"
                              onClick={() => onStartScenario(sid)}
                            >
                              <Play size={10} /> {sid}
                            </button>
                          ))}
                        </div>
                      </div>
                    )}
                  </div>
                )}

                <button
                  type="button"
                  className={`icon-btn ${active ? '' : 'primary'}`}
                  style={{ marginTop: 'auto', justifyContent: 'center' }}
                  disabled={active}
                  onClick={() => onSwitch(d.id)}
                >
                  {active ? t('distro.current') : t('distro.switchTo', { name: d.name })}
                </button>
              </div>
            );
          })}
        </div>
      ) : (
        <div className="snapshots-wrap">
          <form className="panel-card snap-create-form" onSubmit={(e) => void handleSaveSnapshot(e)}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, marginBottom: 10 }}>
              <Camera size={15} color="var(--accent)" />
              <h2 className="dock-section-title" style={{ marginBottom: 0 }}>{t('snap.createTitle')}</h2>
              <span className="tag mono">{activeId}</span>
            </div>
            <div className="snap-form-row">
              <input
                type="text"
                className="text-input"
                placeholder={t('snap.namePlaceholder')}
                value={snapName}
                onChange={(e) => setSnapName(e.target.value)}
                maxLength={80}
              />
              <input
                type="text"
                className="text-input"
                placeholder={t('snap.descPlaceholder')}
                value={snapDesc}
                onChange={(e) => setSnapDesc(e.target.value)}
                maxLength={240}
              />
              <button type="submit" className="icon-btn primary" disabled={creating}>
                <Archive size={13} /> {creating ? '...' : t('snap.createBtn')}
              </button>
            </div>
          </form>

          {snapshots.length === 0 ? (
            <div className="panel-card snap-empty">{t('snap.empty')}</div>
          ) : (
            <div className="snap-list">
              {snapshots.map((snap) => {
                const isBusy = busyId === snap.id;
                return (
                  <article key={snap.id} className="panel-card snap-card">
                    <div className="snap-card-head">
                      <div style={{ minWidth: 0 }}>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                          <strong style={{ fontSize: 14 }}>{snap.name}</strong>
                          <span className={`tag ${snap.automatic ? 'amber' : 'green'}`}>
                            {snap.automatic ? t('snap.auto') : t('snap.manual')}
                          </span>
                          <span className="tag mono">{snap.distro}</span>
                        </div>
                        {snap.description && (
                          <div style={{ fontSize: 12, color: 'var(--text-secondary)', marginTop: 4 }}>
                            {snap.description}
                          </div>
                        )}
                        {snap.trigger_command && (
                          <div className="snap-trigger mono" dir="ltr">
                            $ {snap.trigger_command}
                          </div>
                        )}
                      </div>
                      <div className="snap-actions">
                        <button
                          type="button"
                          className="icon-btn primary"
                          disabled={isBusy}
                          onClick={() => void handleRestore(snap)}
                        >
                          <RotateCcw size={12} /> {t('snap.restore')}
                        </button>
                        <button
                          type="button"
                          className="icon-btn danger"
                          disabled={isBusy}
                          onClick={() => void handleDelete(snap)}
                          title={t('snap.delete')}
                        >
                          <Trash2 size={12} /> {t('snap.delete')}
                        </button>
                      </div>
                    </div>
                    <div className="snap-meta-row">
                      <span>{snap.vfs_nodes} VFS nodes</span>
                      <span>{snap.installed_packages} packages</span>
                      <span dir="ltr">{formatBytes(snap.size_bytes)}</span>
                      <span dir="ltr">{formatTimestamp(snap.created_at)}</span>
                      <span className="mono" dir="ltr" style={{ opacity: 0.7 }}>{snap.id}</span>
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
