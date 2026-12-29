import React, { useEffect, useState } from 'react';
import {
  AlertTriangle,
  KeyRound,
  Play,
  RefreshCw,
  Server,
  ShieldAlert,
  Terminal,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type { DistroId, SshLabSnapshot } from '../../api/types';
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

export const SshLabPanel: React.FC<Props> = ({
  tabId,
  distroId,
  vfsRevision,
  onVfsMutated,
  onRunInTerminal,
  notify,
}) => {
  const { t } = useI18n();
  const [snap, setSnap] = useState<SshLabSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [cmdInput, setCmdInput] = useState('ssh admin@web-prod.local hostname');

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await api.getSshLab(tabId);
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

  const runCmd = async (command: string) => {
    if (!command.trim()) return;
    setBusy(true);
    try {
      const data = await api.sshLabRun(tabId, command);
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
      const data = await api.sshLabPreset(tabId, preset);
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

  const refresh = async () => {
    setBusy(true);
    try {
      const data = await api.getSshLab(tabId);
      setSnap(data);
      setErrorMsg(null);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  if (loading && !snap) {
    return <div className="lab-empty">{t('netlab.refresh')}…</div>;
  }

  const hosts = Object.values(snap?.ssh.hosts ?? {});

  return (
    <div className="netlab-root">
      <div className="lab-banner">
        <AlertTriangle size={14} />
        <span>{t('sshlab.simBanner')}</span>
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
            onClick={() => void applyPreset('bad_key_perms', t('sshlab.presetBadPerms'))}
          >
            {t('sshlab.presetBadPerms')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void applyPreset('host_key_mismatch', t('sshlab.presetHostKey'))}
          >
            {t('sshlab.presetHostKey')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void applyPreset('sshd_down', t('sshlab.presetSshdDown'))}
          >
            {t('sshlab.presetSshdDown')}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            disabled={busy}
            onClick={() => void applyPreset('reset', t('sshlab.presetReset'))}
          >
            {t('sshlab.presetReset')}
          </Button>
        </div>
        <div className="lab-toolbar-actions">
          <Button variant="ghost" size="sm" disabled={busy} onClick={() => void refresh()}>
            <RefreshCw size={13} />
            {t('netlab.refresh')}
          </Button>
          <Button variant="secondary" size="sm" onClick={() => onRunInTerminal('ssh admin@web-prod.local')}>
            <Terminal size={13} />
            {t('netlab.openTerminal')}
          </Button>
        </div>
      </div>

      <div className="netlab-grid">
        {hosts.map((h) => (
          <section key={h.hostname} className="lab-card">
            <header className="lab-card-head">
              <Server size={15} />
              <h3 className="mono">{h.hostname}</h3>
              <span className="lab-head-spacer" />
              <Badge tone={h.sshd_running ? 'accent' : 'danger'}>
                {h.sshd_running ? 'sshd UP' : 'sshd DOWN'}
              </Badge>
            </header>
            <div className="lab-row-sub mono">
              {h.ip} · user {h.user} · {h.key_only ? 'key-only' : 'password/key'}
            </div>
            <div className="lab-row-sub">{h.banner}</div>
            <div className="lab-row-sub mono">
              <KeyRound size={11} style={{ display: 'inline', marginInlineEnd: 4 }} />
              {h.authorized_keys.length} authorized key(s)
            </div>
            <div className="lab-toolbar-actions">
              <Button
                variant="ghost"
                size="sm"
                disabled={busy}
                onClick={() => void runCmd(`ssh ${h.user}@${h.hostname} hostname`)}
              >
                ssh test
              </Button>
              <Button
                variant="ghost"
                size="sm"
                disabled={busy}
                onClick={() => void runCmd(`ssh-copy-id ${h.user}@${h.hostname}`)}
              >
                ssh-copy-id
              </Button>
            </div>
          </section>
        ))}

        <section className="lab-card lab-card-wide">
          <header className="lab-card-head">
            <Terminal size={15} />
            <h3>{t('sshlab.cli')}</h3>
          </header>
          <div className="lab-quick-cmds">
            {[
              'ssh-keygen -t ed25519',
              'ssh-copy-id dba@db-internal.local',
              'ssh dba@db-internal.local hostname',
              'ssh admin@web-prod.local uptime',
              'ssh admin@web-prod.local systemctl status nginx',
              'chmod 600 ~/.ssh/id_ed25519',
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
              placeholder="ssh admin@web-prod.local"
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

        <section className="lab-card lab-card-wide">
          <header className="lab-card-head">
            <ShieldAlert size={15} />
            <h3>{t('sshlab.log')}</h3>
          </header>
          <div className="lab-list">
            {(snap?.ssh.connection_log ?? []).length === 0 ? (
              <div className="lab-empty-sm">{t('sshlab.noLog')}</div>
            ) : (
              [...(snap?.ssh.connection_log ?? [])].reverse().slice(0, 12).map((line, i) => (
                <div key={i} className="lab-row lab-row-compact mono">
                  {line}
                </div>
              ))
            )}
          </div>
        </section>
      </div>
    </div>
  );
};
