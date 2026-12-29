import React, { useEffect, useState } from 'react';
import {
  AlertTriangle,
  Globe,
  Play,
  Plus,
  RefreshCw,
  Route,
  Server,
  Shield,
  Terminal,
  Trash2,
  Wifi,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type { DistroId, NetworkLabSnapshot } from '../../api/types';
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

function formatBytes(n: number): string {
  if (n >= 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`;
  if (n >= 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${n} B`;
}

export const NetworkLabPanel: React.FC<Props> = ({
  tabId,
  distroId,
  vfsRevision,
  onVfsMutated,
  onRunInTerminal,
  notify,
}) => {
  const { t } = useI18n();
  const [snap, setSnap] = useState<NetworkLabSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [cmdInput, setCmdInput] = useState('ping -c 3 web-prod.local');
  const [newRulePort, setNewRulePort] = useState('443');
  const [newRuleProto, setNewRuleProto] = useState<'tcp' | 'udp'>('tcp');
  const [newRuleAction, setNewRuleAction] = useState<'allow' | 'deny'>('allow');

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await api.getNetworkLab(tabId);
        if (cancelled) return;
        setSnap(data);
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

  const refresh = async () => {
    setBusy(true);
    try {
      const data = await api.getNetworkLab(tabId);
      setSnap(data);
      setErrorMsg(null);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const runCmd = async (command: string) => {
    if (!command.trim()) return;
    setBusy(true);
    try {
      const data = await api.networkLabRun(tabId, command);
      setSnap(data);
      setErrorMsg(null);
      onVfsMutated(vfsRevision + 1);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const applyPreset = async (preset: string, label: string) => {
    setBusy(true);
    try {
      const data = await api.networkLabPreset(tabId, preset);
      setSnap(data);
      setErrorMsg(null);
      onVfsMutated(vfsRevision + 1);
      notify(label);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleAddRule = async (e: React.FormEvent) => {
    e.preventDefault();
    const port = Number.parseInt(newRulePort, 10);
    if (!Number.isFinite(port) || port < 1 || port > 65535) return;
    await runCmd(`sudo ufw ${newRuleAction} ${port}/${newRuleProto}`);
  };

  if (loading && !snap) {
    return <div className="lab-empty">{t('netlab.refresh')}…</div>;
  }

  const net = snap?.network;

  return (
    <div className="netlab-root">
      <div className="lab-banner">
        <AlertTriangle size={14} />
        <span>{t('netlab.simBanner')}</span>
        <div className="lab-banner-stats tabular">
          <span>
            {t('netlab.rx')}: {formatBytes(snap?.net_stats.rx_bytes ?? 0)}
          </span>
          <span>
            {t('netlab.tx')}: {formatBytes(snap?.net_stats.tx_bytes ?? 0)}
          </span>
        </div>
      </div>

      {errorMsg && (
        <div className="lab-error" role="alert">
          {errorMsg}
        </div>
      )}

      <div className="lab-toolbar">
        <div className="lab-presets">
          <span className="lab-section-label">{t('netlab.presets')}</span>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void applyPreset('drop_eth0', t('netlab.presetDropEth0'))}
          >
            {t('netlab.presetDropEth0')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void applyPreset('break_dns', t('netlab.presetBreakDns'))}
          >
            {t('netlab.presetBreakDns')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void applyPreset('block_http', t('netlab.presetBlockHttp'))}
          >
            {t('netlab.presetBlockHttp')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void applyPreset('wrong_subnet', t('netlab.presetWrongSubnet'))}
          >
            {t('netlab.presetWrongSubnet')}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            disabled={busy}
            onClick={() => void applyPreset('reset', t('netlab.presetReset'))}
          >
            {t('netlab.presetReset')}
          </Button>
        </div>
        <div className="lab-toolbar-actions">
          <Button variant="ghost" size="sm" disabled={busy} onClick={() => void refresh()}>
            <RefreshCw size={13} />
            {t('netlab.refresh')}
          </Button>
          <Button variant="secondary" size="sm" onClick={() => onRunInTerminal('ip addr && ip route')}>
            <Terminal size={13} />
            {t('netlab.openTerminal')}
          </Button>
        </div>
      </div>

      <div className="netlab-grid">
        <section className="lab-card">
          <header className="lab-card-head">
            <Wifi size={15} />
            <h3>{t('netlab.interfaces')}</h3>
          </header>
          <div className="lab-list">
            {(net?.interfaces ?? []).map((iface) => {
              const isUp = iface.state === 'UP' || iface.flags.split(',').includes('UP');
              return (
                <div key={iface.name} className="lab-row">
                  <div className="lab-row-main">
                    <div className="lab-row-title">
                      <span className="mono">{iface.name}</span>
                      <Badge tone={isUp ? 'accent' : 'danger'}>{iface.state}</Badge>
                      <span className="lab-muted tabular">MTU {iface.mtu}</span>
                    </div>
                    <div className="lab-row-sub mono">
                      {iface.ip ? `${iface.ip}/${iface.prefix_len}` : 'no inet'} · {iface.mac}
                    </div>
                  </div>
                  {iface.name !== 'lo' && (
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={busy}
                      onClick={() =>
                        void runCmd(
                          `sudo ip link set ${iface.name} ${isUp ? 'down' : 'up'}`,
                        )
                      }
                    >
                      {isUp ? t('netlab.toggleDown') : t('netlab.toggleUp')}
                    </Button>
                  )}
                </div>
              );
            })}
          </div>
        </section>

        <section className="lab-card">
          <header className="lab-card-head">
            <Route size={15} />
            <h3>{t('netlab.routes')}</h3>
          </header>
          <div className="lab-list">
            {(net?.routes ?? []).map((r, i) => (
              <div key={`${r.destination}-${r.dev}-${i}`} className="lab-row">
                <div className="lab-row-main">
                  <div className="lab-row-title mono">
                    <span>{r.destination}</span>
                    <Badge tone="neutral">{r.dev}</Badge>
                    <span className="lab-muted">{r.proto}</span>
                  </div>
                  <div className="lab-row-sub mono">
                    {r.gateway ? `via ${r.gateway}` : 'directly connected'}
                    {r.src ? ` · src ${r.src}` : ''}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </section>

        <section className="lab-card">
          <header className="lab-card-head">
            <Globe size={15} />
            <h3>{t('netlab.dns')}</h3>
          </header>
          <div className="lab-dns-servers mono">
            {net && net.dns_servers.length > 0
              ? `nameserver ${net.dns_servers.join(', ')}`
              : 'No nameservers configured'}
          </div>
          <div className="lab-list">
            {Object.entries(net?.dns_records ?? {}).map(([host, ip]) => (
              <div key={host} className="lab-row lab-row-compact">
                <span className="mono">{host}</span>
                <span className="lab-muted mono tabular">{ip}</span>
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={busy}
                  onClick={() => void runCmd(`dig ${host}`)}
                >
                  dig
                </Button>
              </div>
            ))}
          </div>
        </section>

        <section className="lab-card">
          <header className="lab-card-head">
            <Shield size={15} />
            <h3>{t('netlab.firewall')}</h3>
            <span className="lab-head-spacer" />
            <Badge tone={net?.firewall.enabled ? 'accent' : 'warning'}>
              {net?.firewall.enabled ? t('netlab.enabled') : t('netlab.disabled')}
            </Badge>
            <Button
              variant="ghost"
              size="sm"
              disabled={busy}
              onClick={() =>
                void runCmd(`sudo ufw ${net?.firewall.enabled ? 'disable' : 'enable'}`)
              }
            >
              {net?.firewall.enabled ? t('netlab.toggleDown') : t('netlab.toggleUp')}
            </Button>
          </header>
          <div className="lab-row-sub">
            {t('netlab.defaultPolicy', {
              inc: net?.firewall.default_incoming ?? 'deny',
              out: net?.firewall.default_outgoing ?? 'allow',
            })}
          </div>
          <div className="lab-list">
            {(net?.firewall.rules ?? []).length === 0 ? (
              <div className="lab-empty-sm">{t('netlab.noRules')}</div>
            ) : (
              (net?.firewall.rules ?? []).map((rule) => (
                <div key={rule.id} className="lab-row lab-row-compact">
                  <Badge tone={rule.action === 'allow' ? 'accent' : 'danger'}>
                    {rule.action.toUpperCase()}
                  </Badge>
                  <span className="mono tabular">
                    {rule.port}/{rule.proto}
                  </span>
                  <span className="lab-muted">{rule.comment || rule.direction}</span>
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={busy}
                    onClick={() => void runCmd(`sudo ufw delete ${rule.id}`)}
                    aria-label="Delete rule"
                  >
                    <Trash2 size={12} />
                  </Button>
                </div>
              ))
            )}
          </div>
          <form className="lab-inline-form" onSubmit={(e) => void handleAddRule(e)}>
            <select
              className="lab-select"
              value={newRuleAction}
              onChange={(e) => setNewRuleAction(e.target.value as 'allow' | 'deny')}
            >
              <option value="allow">allow</option>
              <option value="deny">deny</option>
            </select>
            <input
              className="lab-input tabular"
              type="number"
              min={1}
              max={65535}
              value={newRulePort}
              onChange={(e) => setNewRulePort(e.target.value)}
              aria-label="Port"
            />
            <select
              className="lab-select"
              value={newRuleProto}
              onChange={(e) => setNewRuleProto(e.target.value as 'tcp' | 'udp')}
            >
              <option value="tcp">tcp</option>
              <option value="udp">udp</option>
            </select>
            <Button variant="secondary" size="sm" type="submit" disabled={busy}>
              <Plus size={12} />
              {t('netlab.addRule')}
            </Button>
          </form>
        </section>

        <section className="lab-card">
          <header className="lab-card-head">
            <Server size={15} />
            <h3>{t('netlab.sockets')}</h3>
          </header>
          <div className="lab-list">
            {(snap?.listening_ports ?? []).length === 0 ? (
              <div className="lab-empty-sm">{t('netlab.noSockets')}</div>
            ) : (
              (snap?.listening_ports ?? []).map(([proto, port, svc, pid]) => (
                <div key={`${proto}-${port}-${svc}`} className="lab-row lab-row-compact">
                  <Badge tone="neutral">{proto.toUpperCase()}</Badge>
                  <span className="mono tabular">0.0.0.0:{port}</span>
                  <span className="lab-muted">
                    {svc}
                    {pid != null ? ` (pid ${pid})` : ''}
                  </span>
                </div>
              ))
            )}
          </div>
        </section>

        <section className="lab-card lab-card-wide">
          <header className="lab-card-head">
            <Terminal size={15} />
            <h3>{t('netlab.diagnostics')}</h3>
          </header>
          <div className="lab-quick-cmds">
            {[
              'ip addr',
              'ip route',
              'ping -c 3 web-prod.local',
              'traceroute api.nexshell.local',
              'dig web-prod.local',
              'curl -i http://localhost',
              'ufw status numbered',
              'ss -tuln',
            ].map((q) => (
              <button
                key={q}
                type="button"
                className="lab-chip mono"
                disabled={busy}
                onClick={() => {
                  setCmdInput(q);
                  void runCmd(q);
                }}
              >
                {q}
              </button>
            ))}
          </div>
          <form
            className="lab-cmd-form"
            onSubmit={(e) => {
              e.preventDefault();
              void runCmd(cmdInput);
            }}
          >
            <input
              className="lab-input lab-input-grow mono"
              value={cmdInput}
              onChange={(e) => setCmdInput(e.target.value)}
              placeholder={t('netlab.cmdPlaceholder')}
            />
            <Button variant="primary" size="sm" type="submit" disabled={busy}>
              <Play size={13} />
              {t('netlab.run')}
            </Button>
          </form>
          {(snap?.last_stdout || snap?.last_stderr) && (
            <pre
              className={`lab-output mono ${
                (snap?.last_exit_code ?? 0) !== 0 ? 'is-error' : ''
              }`}
            >
              {snap.last_stdout}
              {snap.last_stderr}
            </pre>
          )}
        </section>
      </div>
    </div>
  );
};
