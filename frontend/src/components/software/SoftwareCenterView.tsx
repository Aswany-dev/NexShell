import React, { useCallback, useEffect, useMemo, useState } from 'react';
import {
  AlertTriangle,
  ArrowUpCircle,
  CheckCircle2,
  Download,
  GitBranch,
  Layers,
  Package,
  RefreshCw,
  Search,
  Shield,
  Terminal,
  Trash2,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  DistroId,
  InstallPlan,
  SoftwareCatalogSnapshot,
  SoftwarePackageEntry,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';

interface Props {
  tabId: string;
  distroId: DistroId;
  vfsRevision: number;
  onVfsMutated: (revision: number) => void;
  onRunInTerminal: (command: string) => void;
  notify: (msg: string) => void;
}

type StatusFilter = 'all' | 'installed' | 'updates';

function formatSize(kb: number): string {
  if (kb >= 1024) return `${(kb / 1024).toFixed(1)} MB`;
  return `${kb} KB`;
}

function cliInstallCommand(pkg: SoftwarePackageEntry, manager: string): string {
  if (manager === 'pacman') {
    return pkg.aur ? `yay -S ${pkg.name}` : `pacman -S ${pkg.name}`;
  }
  if (manager === 'dnf') {
    return `dnf install -y ${pkg.name}`;
  }
  return `sudo apt install -y ${pkg.name}`;
}

function cliRemoveCommand(pkg: SoftwarePackageEntry, manager: string): string {
  if (manager === 'pacman') return `pacman -R ${pkg.name}`;
  if (manager === 'dnf') return `dnf remove ${pkg.name}`;
  return `sudo apt remove ${pkg.name}`;
}

export const SoftwareCenterView: React.FC<Props> = ({
  tabId,
  distroId,
  vfsRevision,
  onVfsMutated,
  onRunInTerminal,
  notify,
}) => {
  const { t } = useI18n();
  const [snapshot, setSnapshot] = useState<SoftwareCatalogSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [query, setQuery] = useState('');
  const [statusFilter, setStatusFilter] = useState<StatusFilter>('all');
  const [sectionFilter, setSectionFilter] = useState<string>('all');
  const [selectedName, setSelectedName] = useState<string | null>(null);
  const [installPlan, setInstallPlan] = useState<InstallPlan | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await api.getSoftwareCatalog(tabId);
        if (cancelled) return;
        setSnapshot(data);
        setSelectedName((prev) =>
          prev && data.packages.some((p) => p.name === prev)
            ? prev
            : data.packages[0]?.name ?? null,
        );
        setErrorMsg(null);
      } catch (err) {
        if (!cancelled) setErrorMsg(String(err));
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [tabId, distroId, vfsRevision]);

  const sections = useMemo(() => {
    if (!snapshot) return ['all'];
    const set = new Set<string>();
    for (const p of snapshot.packages) set.add(p.section);
    return ['all', ...Array.from(set).sort()];
  }, [snapshot]);

  const filtered = useMemo(() => {
    if (!snapshot) return [];
    const q = query.trim().toLowerCase();
    return snapshot.packages.filter((p) => {
      if (statusFilter === 'installed' && !p.installed) return false;
      if (statusFilter === 'updates' && !p.available_update) return false;
      if (sectionFilter !== 'all' && p.section !== sectionFilter) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.description.toLowerCase().includes(q) ||
        p.section.toLowerCase().includes(q)
      );
    });
  }, [snapshot, query, statusFilter, sectionFilter]);

  const selected = useMemo(() => {
    if (!snapshot || !selectedName) return null;
    return snapshot.packages.find((p) => p.name === selectedName) ?? null;
  }, [snapshot, selectedName]);

  const refresh = useCallback(async () => {
    setBusy('refresh');
    try {
      const data = await api.getSoftwareCatalog(tabId);
      setSnapshot(data);
      setErrorMsg(null);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(null);
    }
  }, [tabId]);

  const handleSelect = (name: string) => {
    setSelectedName(name);
    setInstallPlan(null);
    setErrorMsg(null);
  };

  const handlePreviewDeps = async (name: string) => {
    setBusy('preview');
    setErrorMsg(null);
    try {
      const plan = await api.softwarePreviewInstall(name);
      setInstallPlan(plan);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(null);
    }
  };

  const handleInstall = async (name: string) => {
    setBusy('install');
    setErrorMsg(null);
    try {
      const next = await api.softwareInstall(tabId, name);
      setSnapshot(next);
      setInstallPlan(null);
      onVfsMutated(next.vfs_revision);
      if (next.last_message) notify(next.last_message);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(null);
    }
  };

  const handleRemove = async (name: string) => {
    setBusy('remove');
    setErrorMsg(null);
    try {
      const next = await api.softwareRemove(tabId, name, false);
      setSnapshot(next);
      setInstallPlan(null);
      onVfsMutated(next.vfs_revision);
      if (next.last_message) notify(next.last_message);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(null);
    }
  };

  const handleUpdate = async (pkgName: string | null) => {
    setBusy(pkgName ? 'update-one' : 'update-all');
    setErrorMsg(null);
    try {
      const next = await api.softwareUpdate(tabId, pkgName);
      setSnapshot(next);
      onVfsMutated(next.vfs_revision);
      if (next.last_message) notify(next.last_message);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(null);
    }
  };

  if (loading && !snapshot) {
    return (
      <div className="page-scroll">
        <div className="sw-shell">
          <div className="sw-empty">{t('sw.loading')}</div>
        </div>
      </div>
    );
  }

  return (
    <div className="page-scroll">
      <div className="sw-shell">
        <header className="sw-header">
          <div>
            <div className="sw-kicker">
              <Package size={15} />
              <span>{t('sw.title')}</span>
              {snapshot && (
                <Badge tone="accent">
                  {snapshot.distro_name} · {snapshot.package_manager}
                </Badge>
              )}
            </div>
            <p className="page-subtitle">{t('sw.subtitle')}</p>
          </div>

          <div className="sw-header-actions">
            {snapshot && snapshot.total_updates > 0 && (
              <Button
                variant="primary"
                size="sm"
                disabled={busy !== null}
                onClick={() => handleUpdate(null)}
              >
                <ArrowUpCircle size={14} />
                {t('sw.updateAll', { count: String(snapshot.total_updates) })}
              </Button>
            )}
            <Button
              variant="secondary"
              size="sm"
              disabled={busy !== null}
              onClick={refresh}
            >
              <RefreshCw size={14} />
              {t('sw.refresh')}
            </Button>
          </div>
        </header>

        {snapshot && (
          <div className="sw-stats tabular">
            <div className="sw-stat">
              <span className="sw-stat-label">{t('sw.available')}</span>
              <span className="sw-stat-value">{snapshot.total_available}</span>
            </div>
            <div className="sw-stat">
              <span className="sw-stat-label">{t('sw.installed')}</span>
              <span className="sw-stat-value">{snapshot.total_installed}</span>
            </div>
            <div className="sw-stat">
              <span className="sw-stat-label">{t('sw.updates')}</span>
              <span className={`sw-stat-value ${snapshot.total_updates > 0 ? 'is-amber' : ''}`}>
                {snapshot.total_updates}
              </span>
            </div>
          </div>
        )}

        <div className="sw-toolbar">
          <div className="sw-search-wrap">
            <Search size={14} className="sw-search-icon" />
            <input
              type="text"
              className="sw-search"
              value={query}
              placeholder={t('sw.searchPlaceholder')}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>

          <div className="sw-filter-tabs" role="tablist" aria-label={t('sw.filterLabel')}>
            {(['all', 'installed', 'updates'] as StatusFilter[]).map((tab) => (
              <button
                key={tab}
                type="button"
                role="tab"
                aria-selected={statusFilter === tab}
                className={`sw-tab-btn ${statusFilter === tab ? 'is-active' : ''}`}
                onClick={() => setStatusFilter(tab)}
              >
                {tab === 'all'
                  ? t('sw.tabAll')
                  : tab === 'installed'
                    ? t('sw.tabInstalled')
                    : t('sw.tabUpdates')}
                {tab === 'updates' && snapshot && snapshot.total_updates > 0 && (
                  <span className="sw-tab-badge tabular">{snapshot.total_updates}</span>
                )}
              </button>
            ))}
          </div>
        </div>

        <div className="sw-section-chips">
          {sections.map((sec) => (
            <button
              key={sec}
              type="button"
              className={`sw-chip ${sectionFilter === sec ? 'is-active' : ''}`}
              onClick={() => setSectionFilter(sec)}
            >
              {sec === 'all' ? t('sw.allSections') : sec}
            </button>
          ))}
        </div>

        {errorMsg && (
          <div className="sw-alert is-error" role="alert">
            <AlertTriangle size={14} />
            <span>{errorMsg}</span>
          </div>
        )}

        <div className="sw-grid">
          <section className="sw-list" aria-label={t('sw.packageList')}>
            {filtered.length === 0 ? (
              <div className="sw-empty">{t('sw.noMatches')}</div>
            ) : (
              filtered.map((pkg) => {
                const isSelected = pkg.name === selectedName;
                return (
                  <button
                    key={pkg.name}
                    type="button"
                    className={`sw-row ${isSelected ? 'is-selected' : ''}`}
                    onClick={() => handleSelect(pkg.name)}
                  >
                    <div className="sw-row-top">
                      <span className="sw-row-name mono">{pkg.name}</span>
                      <div className="sw-row-badges">
                        {pkg.aur && <Badge tone="warning">AUR</Badge>}
                        {pkg.essential && <Badge tone="info">{t('sw.essential')}</Badge>}
                        {pkg.available_update && (
                          <Badge tone="warning">{t('sw.updateBadge')}</Badge>
                        )}
                        {pkg.installed && !pkg.available_update && (
                          <Badge tone="accent">{t('sw.installed')}</Badge>
                        )}
                      </div>
                    </div>
                    <div className="sw-row-desc">{pkg.description}</div>
                    <div className="sw-row-meta tabular">
                      <span className="mono">{pkg.installed_version ?? pkg.version}</span>
                      <span>·</span>
                      <span>{pkg.section}</span>
                      <span>·</span>
                      <span>{formatSize(pkg.size_kb)}</span>
                      {pkg.dependencies.length > 0 && (
                        <>
                          <span>·</span>
                          <span>
                            {pkg.dependencies.length} {t('sw.depsShort')}
                          </span>
                        </>
                      )}
                    </div>
                  </button>
                );
              })
            )}
          </section>

          <aside className="sw-inspector" aria-label={t('sw.inspector')}>
            {selected && snapshot ? (
              <>
                <div className="sw-ins-head">
                  <div>
                    <h2 className="sw-ins-title mono">{selected.name}</h2>
                    <div className="sw-ins-sub tabular">
                      {selected.section} · {formatSize(selected.size_kb)}
                    </div>
                  </div>
                  <div className="sw-row-badges">
                    {selected.aur && <Badge tone="warning">AUR</Badge>}
                    {selected.essential && (
                      <Badge tone="info">
                        <Shield size={11} /> {t('sw.essential')}
                      </Badge>
                    )}
                    {selected.installed && (
                      <Badge tone="accent">
                        <CheckCircle2 size={11} /> {t('sw.installed')}
                      </Badge>
                    )}
                  </div>
                </div>

                <p className="sw-ins-desc">{selected.description}</p>

                <div className="sw-ins-kv tabular">
                  <div>
                    <span className="sw-kv-label">{t('sw.version')}</span>
                    <span className="mono">{selected.installed_version ?? selected.version}</span>
                  </div>
                  {selected.available_update && (
                    <div>
                      <span className="sw-kv-label">{t('sw.candidate')}</span>
                      <span className="mono is-amber">{selected.available_update}</span>
                    </div>
                  )}
                  <div>
                    <span className="sw-kv-label">{t('sw.pkgManager')}</span>
                    <span className="mono">
                      {selected.aur && snapshot.package_manager === 'pacman'
                        ? 'yay (AUR)'
                        : snapshot.package_manager}
                    </span>
                  </div>
                </div>

                <div className="sw-ins-actions">
                  {!selected.installed ? (
                    <>
                      <Button
                        variant="secondary"
                        size="sm"
                        disabled={busy !== null}
                        onClick={() => handlePreviewDeps(selected.name)}
                      >
                        <GitBranch size={14} />
                        {t('sw.previewDeps')}
                      </Button>
                      <Button
                        variant="primary"
                        size="sm"
                        disabled={busy !== null}
                        onClick={() => handleInstall(selected.name)}
                      >
                        <Download size={14} />
                        {t('sw.install')}
                      </Button>
                    </>
                  ) : (
                    <>
                      {selected.available_update && (
                        <Button
                          variant="primary"
                          size="sm"
                          disabled={busy !== null}
                          onClick={() => handleUpdate(selected.name)}
                        >
                          <ArrowUpCircle size={14} />
                          {t('sw.updateTo', { version: selected.available_update })}
                        </Button>
                      )}
                      <Button
                        variant="danger"
                        size="sm"
                        disabled={
                          busy !== null ||
                          selected.essential ||
                          selected.reverse_dependents.length > 0
                        }
                        onClick={() => handleRemove(selected.name)}
                      >
                        <Trash2 size={14} />
                        {t('sw.remove')}
                      </Button>
                    </>
                  )}

                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() =>
                      onRunInTerminal(
                        selected.installed
                          ? cliRemoveCommand(selected, snapshot.package_manager)
                          : cliInstallCommand(selected, snapshot.package_manager),
                      )
                    }
                  >
                    <Terminal size={14} />
                    {t('sw.runInCli')}
                  </Button>
                </div>

                {selected.installed && selected.essential && (
                  <div className="sw-note">
                    <Shield size={13} />
                    <span>{t('sw.essentialProtected')}</span>
                  </div>
                )}

                {selected.installed && selected.reverse_dependents.length > 0 && (
                  <div className="sw-note is-warn">
                    <Layers size={13} />
                    <span>
                      {t('sw.blockedBy', {
                        pkgs: selected.reverse_dependents.join(', '),
                      })}
                    </span>
                  </div>
                )}

                {installPlan && installPlan.target === selected.name && (
                  <div className="sw-plan-box">
                    <div className="sw-plan-head">
                      <span>{t('sw.planTitle')}</span>
                      <span className="mono tabular">
                        {formatSize(installPlan.total_download_kb)}
                      </span>
                    </div>
                    <div className="sw-plan-order">
                      {installPlan.to_install.map((name, idx) => (
                        <React.Fragment key={name}>
                          {idx > 0 && <span className="sw-plan-arrow">→</span>}
                          <span
                            className={`sw-plan-pill mono ${
                              name === selected.name ? 'is-target' : ''
                            }`}
                          >
                            {name}
                          </span>
                        </React.Fragment>
                      ))}
                    </div>
                    {installPlan.already_installed.length > 0 && (
                      <div className="sw-plan-sub">
                        {t('sw.alreadySatisfied')}:{' '}
                        <span className="mono">
                          {installPlan.already_installed.join(', ')}
                        </span>
                      </div>
                    )}
                    <div className="sw-plan-cta">
                      <Button
                        variant="primary"
                        size="sm"
                        disabled={busy !== null}
                        onClick={() => handleInstall(selected.name)}
                      >
                        {t('sw.confirmInstall', {
                          count: String(installPlan.to_install.length),
                        })}
                      </Button>
                    </div>
                  </div>
                )}

                <div className="sw-dep-section">
                  <div className="sw-dep-title">{t('sw.dependencies')}</div>
                  {selected.dependencies.length === 0 ? (
                    <div className="sw-dep-none">{t('sw.noDeps')}</div>
                  ) : (
                    <div className="sw-dep-list">
                      {selected.dependencies.map((dep) => {
                        const depPkg = snapshot.packages.find((p) => p.name === dep);
                        return (
                          <button
                            key={dep}
                            type="button"
                            className={`sw-dep-chip mono ${
                              depPkg?.installed ? 'is-installed' : ''
                            }`}
                            onClick={() => handleSelect(dep)}
                          >
                            <span>{dep}</span>
                            {depPkg?.installed && <CheckCircle2 size={11} />}
                          </button>
                        );
                      })}
                    </div>
                  )}
                </div>

                <div className="sw-dep-section">
                  <div className="sw-dep-title">{t('sw.reverseDeps')}</div>
                  {selected.reverse_dependents.length === 0 ? (
                    <div className="sw-dep-none">{t('sw.noReverseDeps')}</div>
                  ) : (
                    <div className="sw-dep-list">
                      {selected.reverse_dependents.map((dep) => (
                        <button
                          key={dep}
                          type="button"
                          className="sw-dep-chip is-warn mono"
                          onClick={() => handleSelect(dep)}
                        >
                          {dep}
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              </>
            ) : (
              <div className="sw-empty">{t('sw.selectPrompt')}</div>
            )}
          </aside>
        </div>
      </div>
    </div>
  );
};
