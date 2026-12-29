import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Activity,
  ArrowUpDown,
  Cpu,
  HardDrive,
  MemoryStick,
  Network,
  RefreshCw,
  Skull,
  Terminal,
  Zap,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type { SystemMonitorSnapshot } from '../../api/types';
import { useI18n } from '../../i18n/context';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { ProgressBar } from '../ui/ProgressBar';

interface Props {
  tabId: string;
  vfsRevision: number;
  onVfsMutated: (rev: number) => void;
  onTryCommand: (cmd: string) => void;
  notify: (msg: string) => void;
}

interface SamplePoint {
  cpu: number;
  mem: number;
  disk: number;
  netRx: number;
}

type SortKey = 'pid' | 'ppid' | 'user' | 'nice' | 'cpu' | 'mem' | 'rss_kb' | 'stat' | 'command';

function formatBytes(bytes: number): string {
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GiB`;
  if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(1)} MiB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${bytes} B`;
}

function formatUptime(secs: number): string {
  const hrs = Math.floor(secs / 3600);
  const mins = Math.floor((secs % 3600) / 60);
  return `${hrs}h ${mins}m`;
}

const Sparkline: React.FC<{ values: number[]; max?: number; stroke: string }> = ({
  values,
  max,
  stroke,
}) => {
  const w = 240;
  const h = 44;
  const pad = 4;
  const safeVals = values.length === 1 ? [values[0], values[0]] : values;
  const peak = max ?? Math.max(1, ...safeVals);
  const points = safeVals
    .map((v, idx) => {
      const x =
        safeVals.length <= 1 ? w : (idx / (safeVals.length - 1)) * (w - pad * 2) + pad;
      const clamped = Math.max(0, Math.min(peak, v));
      const y = h - pad - (clamped / peak) * (h - pad * 2);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' ');
  const fillPath = safeVals.length
    ? `M${pad},${h - pad} L${points.split(' ').join(' L')} L${w - pad},${h - pad} Z`
    : '';
  return (
    <svg className="mon-sparkline" viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" aria-hidden="true">
      {fillPath && <path d={fillPath} fill={stroke} opacity={0.14} />}
      {points && (
        <polyline
          fill="none"
          stroke={stroke}
          strokeWidth={1.75}
          strokeLinejoin="round"
          strokeLinecap="round"
          points={points}
        />
      )}
    </svg>
  );
};

export const SystemMonitorView: React.FC<Props> = ({
  tabId,
  vfsRevision,
  onVfsMutated,
  onTryCommand,
  notify,
}) => {
  const { t } = useI18n();
  const [snap, setSnap] = useState<SystemMonitorSnapshot | null>(null);
  const [samples, setSamples] = useState<SamplePoint[]>([]);
  const [autoRefresh, setAutoRefresh] = useState(true);
  const [busy, setBusy] = useState(false);
  const [filter, setFilter] = useState('');
  const [sortKey, setSortKey] = useState<SortKey>('cpu');
  const [sortAsc, setSortAsc] = useState(false);
  const [niceDrafts, setNiceDrafts] = useState<Record<number, string>>({});
  const lastRevRef = useRef<number>(vfsRevision);

  const pushSample = useCallback((data: SystemMonitorSnapshot) => {
    const memPct = (data.mem_used_mb / Math.max(1, data.mem_total_mb)) * 100;
    setSamples((prev) => {
      const next = [
        ...prev,
        {
          cpu: data.cpu_total_pct,
          mem: memPct,
          disk: data.disk_used_pct,
          netRx: data.net_stats.rx_bytes,
        },
      ];
      return next.length > 24 ? next.slice(next.length - 24) : next;
    });
  }, []);

  const refresh = useCallback(async () => {
    try {
      const data = await api.getSystemMonitor(tabId);
      setSnap(data);
      pushSample(data);
      if (data.vfs_revision !== lastRevRef.current) {
        lastRevRef.current = data.vfs_revision;
      }
    } catch (err) {
      notify(err instanceof Error ? err.message : String(err));
    }
  }, [tabId, pushSample, notify]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void refresh();
    }, 0);
    return () => window.clearTimeout(timer);
  }, [refresh, vfsRevision]);

  useEffect(() => {
    if (!autoRefresh) return undefined;
    const id = window.setInterval(() => {
      void refresh();
    }, 2000);
    return () => window.clearInterval(id);
  }, [autoRefresh, refresh]);

  const handleWorkload = async (kind: 'cpu' | 'mem' | 'io' | 'net') => {
    setBusy(true);
    try {
      const data = await api.monitorSpawnWorkload(tabId, kind);
      setSnap(data);
      pushSample(data);
      if (data.vfs_revision !== vfsRevision) {
        lastRevRef.current = data.vfs_revision;
        onVfsMutated(data.vfs_revision);
      }
    } catch (err) {
      notify(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleKill = async (pid: number, signal: 'SIGTERM' | 'SIGKILL') => {
    setBusy(true);
    try {
      const data = await api.monitorKillProcess(tabId, pid, signal);
      setSnap(data);
      pushSample(data);
      notify(`Sent ${signal} to PID ${pid}`);
    } catch (err) {
      notify(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRenice = async (pid: number, currentNice: number) => {
    const raw = niceDrafts[pid] ?? String(currentNice);
    const parsed = Number.parseInt(raw, 10);
    if (Number.isNaN(parsed)) {
      notify(`Invalid nice value: ${raw}`);
      return;
    }
    setBusy(true);
    try {
      const data = await api.monitorReniceProcess(tabId, pid, parsed);
      setSnap(data);
      pushSample(data);
      setNiceDrafts((prev) => {
        const copy = { ...prev };
        delete copy[pid];
        return copy;
      });
      notify(`Updated PID ${pid} nice to ${Math.max(-20, Math.min(19, parsed))}`);
    } catch (err) {
      notify(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const toggleSort = (key: SortKey) => {
    if (sortKey === key) setSortAsc((v) => !v);
    else {
      setSortKey(key);
      setSortAsc(key === 'pid' || key === 'user' || key === 'command');
    }
  };

  const visibleProcesses = useMemo(() => {
    if (!snap) return [];
    const q = filter.trim().toLowerCase();
    const rows = q
      ? snap.processes.filter(
          (p) =>
            String(p.pid).includes(q) ||
            p.user.toLowerCase().includes(q) ||
            p.command.toLowerCase().includes(q) ||
            (p.service_unit?.toLowerCase().includes(q) ?? false),
        )
      : [...snap.processes];
    rows.sort((a, b) => {
      let cmp: number;
      if (sortKey === 'user' || sortKey === 'stat' || sortKey === 'command') {
        cmp = a[sortKey].localeCompare(b[sortKey]);
      } else {
        cmp = a[sortKey] - b[sortKey];
      }
      return sortAsc ? cmp : -cmp;
    });
    return rows;
  }, [snap, filter, sortKey, sortAsc]);

  if (!snap) {
    return (
      <div className="page-scroll">
        <div className="mon-wrap" style={{ color: 'var(--text-muted)' }}>
          Loading simulated System Monitor...
        </div>
      </div>
    );
  }

  const memPct = Math.min(100, Math.round((snap.mem_used_mb / Math.max(1, snap.mem_total_mb)) * 100));
  const swapPct = Math.min(100, Math.round((snap.swap_used_mb / Math.max(1, snap.swap_total_mb)) * 100));
  const runningCount = snap.processes.filter((p) => p.stat.startsWith('R')).length;

  return (
    <div className="page-scroll">
      <div className="mon-wrap">
        <div className="mon-header">
          <div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
              <Activity size={18} style={{ color: 'var(--accent)' }} />
              <h1 className="page-title" style={{ margin: 0 }}>{t('mon.title')}</h1>
              <Badge tone={snap.is_root ? 'warning' : 'neutral'}>
                {snap.active_user}@{snap.hostname}
              </Badge>
            </div>
            <p className="page-subtitle" style={{ marginTop: 4 }}>{t('mon.subtitle')}</p>
          </div>
          <div className="mon-header-actions">
            <Button
              variant={autoRefresh ? 'subtle' : 'secondary'}
              size="xs"
              active={autoRefresh}
              onClick={() => setAutoRefresh((v) => !v)}
            >
              {t('mon.autoRefresh')}
            </Button>
            <Button variant="secondary" size="xs" onClick={() => void refresh()}>
              <RefreshCw size={12} /> {t('mon.refresh')}
            </Button>
            <Button variant="ghost" size="xs" onClick={() => onTryCommand('top')}>
              <Terminal size={12} /> {t('mon.openInTerm')}
            </Button>
          </div>
        </div>

        {/* Overview Strip */}
        <div className="mon-overview-strip tabular">
          <div className="mon-ov-item">
            <span className="mon-ov-label">{t('mon.uptime')}</span>
            <span className="mon-ov-val mono">{formatUptime(snap.uptime_secs)}</span>
          </div>
          <div className="mon-ov-item">
            <span className="mon-ov-label">{t('mon.loadAvg')}</span>
            <span className="mon-ov-val mono">
              {snap.load_avg.map((v) => v.toFixed(2)).join(' / ')}
            </span>
          </div>
          <div className="mon-ov-item">
            <span className="mon-ov-label">{t('mon.processesTitle')}</span>
            <span className="mon-ov-val mono">
              {snap.processes.length} ({runningCount} R)
            </span>
          </div>
          <div className="mon-ov-item">
            <span className="mon-ov-label">{t('mon.services')}</span>
            <span className="mon-ov-val mono">
              {snap.active_services}/{snap.total_services}
              {snap.failed_services > 0 && (
                <span style={{ color: 'var(--danger)', marginInlineStart: 6, fontSize: 12 }}>
                  ({snap.failed_services} {t('mon.failed')})
                </span>
              )}
            </span>
          </div>
        </div>

        {/* 4 Deterministic Telemetry Panels */}
        <div className="mon-grid">
          {/* CPU */}
          <section className="panel-card mon-panel">
            <div className="mon-panel-head">
              <span className="mon-panel-title">
                <Cpu size={14} style={{ color: 'var(--accent)' }} /> {t('mon.cpu')}
              </span>
              <span className="mon-big-val mono">{snap.cpu_total_pct.toFixed(1)}%</span>
            </div>
            <ProgressBar value={snap.cpu_total_pct} height={5} />
            <Sparkline
              values={samples.map((s) => s.cpu)}
              max={100}
              stroke="var(--accent)"
            />
            <div className="mon-breakdown-row tabular mono">
              <span>{t('mon.user')}: {snap.cpu_user_pct.toFixed(1)}%</span>
              <span>{t('mon.sys')}: {snap.cpu_sys_pct.toFixed(1)}%</span>
              <span>{t('mon.idle')}: {snap.cpu_idle_pct.toFixed(1)}%</span>
            </div>
          </section>

          {/* Memory & Swap */}
          <section className="panel-card mon-panel">
            <div className="mon-panel-head">
              <span className="mon-panel-title">
                <MemoryStick size={14} style={{ color: 'var(--cyan, #38bdf8)' }} /> {t('mon.memory')}
              </span>
              <span className="mon-big-val mono">{memPct}%</span>
            </div>
            <ProgressBar value={memPct} tone="info" height={5} />
            <Sparkline
              values={samples.map((s) => s.mem)}
              max={100}
              stroke="var(--cyan, #38bdf8)"
            />
            <div className="mon-breakdown-row tabular mono">
              <span>{t('mon.used')}: {snap.mem_used_mb.toFixed(0)} / {snap.mem_total_mb.toFixed(0)} MiB</span>
              <span>{t('mon.cached')}: {snap.mem_cached_mb.toFixed(0)} MiB</span>
              <span>{t('mon.swap')}: {swapPct}%</span>
            </div>
          </section>

          {/* Disk / VFS */}
          <section className="panel-card mon-panel">
            <div className="mon-panel-head">
              <span className="mon-panel-title">
                <HardDrive size={14} style={{ color: 'var(--amber)' }} /> {t('mon.disk')}
                {snap.disk_has_quota && <Badge tone="warning">{t('mon.quotaActive')}</Badge>}
              </span>
              <span className="mon-big-val mono">{snap.disk_used_pct.toFixed(1)}%</span>
            </div>
            <ProgressBar value={snap.disk_used_pct} height={5} />
            <Sparkline
              values={samples.map((s) => s.disk)}
              max={100}
              stroke="var(--amber)"
            />
            <div className="mon-breakdown-row tabular mono">
              <span>{t('mon.used')}: {formatBytes(snap.disk_used_bytes)}</span>
              <span>{t('mon.avail')}: {formatBytes(snap.disk_avail_bytes)}</span>
              <span>Total: {formatBytes(snap.disk_total_bytes)}</span>
            </div>
          </section>

          {/* Network */}
          <section className="panel-card mon-panel">
            <div className="mon-panel-head">
              <span className="mon-panel-title">
                <Network size={14} style={{ color: 'var(--accent)' }} /> {t('mon.network')}
              </span>
              <span className="mono" style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                {t('mon.rx')}: {formatBytes(snap.net_stats.rx_bytes)} · {t('mon.tx')}: {formatBytes(snap.net_stats.tx_bytes)}
              </span>
            </div>
            <Sparkline
              values={samples.map((s) => s.netRx)}
              stroke="var(--accent)"
            />
            <div className="mon-breakdown-row tabular mono">
              <span>{t('mon.rx')}: {snap.net_stats.rx_packets} {t('mon.packets')}</span>
              <span>{t('mon.tx')}: {snap.net_stats.tx_packets} {t('mon.packets')}</span>
            </div>
            {snap.net_stats.recent.length === 0 ? (
              <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                {t('mon.noNetActivity')}
              </div>
            ) : (
              <div className="mon-net-log mono" dir="ltr">
                {snap.net_stats.recent
                  .slice(-6)
                  .reverse()
                  .map((r, i) => (
                    <div key={`${r.timestamp}-${i}`} className="mon-net-row">
                      <span style={{ color: 'var(--text-muted)' }}>{r.timestamp}</span>
                      <span style={{ color: 'var(--tok-cmd)', fontWeight: 600 }}>{r.tool}</span>
                      <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                        {r.target}
                      </span>
                      <span>
                        +{r.rx_bytes}B/{r.tx_bytes}B
                      </span>
                    </div>
                  ))}
              </div>
            )}
          </section>
        </div>

        {/* Educational Workload Lab */}
        <section className="panel-card">
          <div style={{ marginBottom: 10 }}>
            <h2 className="analytics-section-title" style={{ margin: 0 }}>
              <Zap size={14} style={{ color: 'var(--amber)' }} /> {t('mon.workloadsTitle')}
            </h2>
            <p style={{ fontSize: 12, color: 'var(--text-muted)', margin: '2px 0 0' }}>
              {t('mon.workloadsSub')}
            </p>
          </div>
          <div className="mon-workloads">
            <button type="button" className="mon-wl-btn" disabled={busy} onClick={() => void handleWorkload('cpu')}>
              <span style={{ fontWeight: 700, fontSize: 12.5 }}>{t('mon.wlCpu')}</span>
              <code className="mono" dir="ltr" style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                {t('mon.wlCpuHint')}
              </code>
            </button>
            <button type="button" className="mon-wl-btn" disabled={busy} onClick={() => void handleWorkload('mem')}>
              <span style={{ fontWeight: 700, fontSize: 12.5 }}>{t('mon.wlMem')}</span>
              <code className="mono" dir="ltr" style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                {t('mon.wlMemHint')}
              </code>
            </button>
            <button type="button" className="mon-wl-btn" disabled={busy} onClick={() => void handleWorkload('io')}>
              <span style={{ fontWeight: 700, fontSize: 12.5 }}>{t('mon.wlIo')}</span>
              <code className="mono" dir="ltr" style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                {t('mon.wlIoHint')}
              </code>
            </button>
            <button type="button" className="mon-wl-btn" disabled={busy} onClick={() => void handleWorkload('net')}>
              <span style={{ fontWeight: 700, fontSize: 12.5 }}>{t('mon.wlNet')}</span>
              <code className="mono" dir="ltr" style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                {t('mon.wlNetHint')}
              </code>
            </button>
          </div>
        </section>

        {/* Sortable Process Table */}
        <section className="panel-card">
          <div className="mon-table-toolbar">
            <h2 className="analytics-section-title" style={{ margin: 0 }}>
              {t('mon.processesTitle')} ({visibleProcesses.length})
            </h2>
            <input
              type="search"
              className="mon-search"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder={t('mon.searchPlaceholder')}
              aria-label={t('mon.searchPlaceholder')}
            />
          </div>
          <div style={{ overflowX: 'auto' }}>
            <table className="data-table tabular">
              <thead>
                <tr>
                  {(
                    [
                      ['pid', 'PID'],
                      ['ppid', 'PPID'],
                      ['user', 'USER'],
                      ['nice', 'NI'],
                      ['cpu', '%CPU'],
                      ['mem', '%MEM'],
                      ['rss_kb', 'RSS'],
                      ['stat', 'STAT'],
                    ] as [SortKey, string][]
                  ).map(([key, label]) => (
                    <th key={key}>
                      <button type="button" className="mon-sort-btn" onClick={() => toggleSort(key)}>
                        {label} <ArrowUpDown size={10} opacity={sortKey === key ? 1 : 0.4} />
                      </button>
                    </th>
                  ))}
                  <th>UNIT</th>
                  <th>
                    <button type="button" className="mon-sort-btn" onClick={() => toggleSort('command')}>
                      COMMAND <ArrowUpDown size={10} opacity={sortKey === 'command' ? 1 : 0.4} />
                    </button>
                  </th>
                  <th>ACTIONS</th>
                </tr>
              </thead>
              <tbody>
                {visibleProcesses.map((p) => {
                  const isInit = p.pid === 1;
                  return (
                    <tr key={p.pid}>
                      <td className="mono">{p.pid}</td>
                      <td className="mono" style={{ color: 'var(--text-muted)' }}>{p.ppid}</td>
                      <td className="mono">{p.user}</td>
                      <td className="mono">{p.nice}</td>
                      <td
                        className="mono"
                        style={{
                          fontWeight: p.cpu >= 10 ? 700 : 400,
                          color: p.cpu >= 25 ? 'var(--danger)' : p.cpu >= 10 ? 'var(--amber)' : 'inherit',
                        }}
                      >
                        {p.cpu.toFixed(1)}
                      </td>
                      <td className="mono">{p.mem.toFixed(1)}</td>
                      <td className="mono">{formatBytes(p.rss_kb * 1024)}</td>
                      <td className="mono">{p.stat}</td>
                      <td className="mono" style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                        {p.service_unit ? p.service_unit.replace('.service', '') : '—'}
                      </td>
                      <td className="mono" dir="ltr" style={{ maxWidth: 260, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                        {p.command}
                      </td>
                      <td>
                        <div className="mon-proc-actions">
                          <input
                            type="number"
                            min={-20}
                            max={19}
                            className="mon-nice-input mono"
                            value={niceDrafts[p.pid] ?? String(p.nice)}
                            onChange={(e) =>
                              setNiceDrafts((prev) => ({ ...prev, [p.pid]: e.target.value }))
                            }
                            aria-label={`Nice priority for PID ${p.pid}`}
                          />
                          <Button
                            variant="ghost"
                            size="xs"
                            disabled={busy}
                            onClick={() => void handleRenice(p.pid, p.nice)}
                          >
                            {t('mon.renice')}
                          </Button>
                          <Button
                            variant="ghost"
                            size="xs"
                            disabled={busy || isInit}
                            title={isInit ? t('mon.pid1Protected') : 'Send SIGTERM'}
                            onClick={() => void handleKill(p.pid, 'SIGTERM')}
                          >
                            TERM
                          </Button>
                          <Button
                            variant="ghost"
                            size="xs"
                            disabled={busy || isInit}
                            title={isInit ? t('mon.pid1Protected') : 'Send SIGKILL'}
                            onClick={() => void handleKill(p.pid, 'SIGKILL')}
                          >
                            <Skull size={11} />
                          </Button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </section>
      </div>
    </div>
  );
};
