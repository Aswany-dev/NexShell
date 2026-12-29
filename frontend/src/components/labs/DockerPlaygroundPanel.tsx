import React, { useEffect, useState } from 'react';
import {
  AlertTriangle,
  Box,
  HardDrive,
  Layers,
  Network,
  Play,
  RefreshCw,
  Square,
  Terminal,
  Trash2,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type { DistroId, DockerLabSnapshot } from '../../api/types';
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

export const DockerPlaygroundPanel: React.FC<Props> = ({
  tabId,
  distroId,
  vfsRevision,
  onVfsMutated,
  onRunInTerminal,
  notify,
}) => {
  const { t } = useI18n();
  const [snap, setSnap] = useState<DockerLabSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [cmdInput, setCmdInput] = useState('docker run -d --name web -p 8080:80 nginx:1.26-alpine');

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await api.getDockerLab(tabId);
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
      const data = await api.dockerLabRun(tabId, command);
      setSnap(data);
      setErrorMsg(null);
      onVfsMutated(vfsRevision + 1);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const refresh = async () => {
    setBusy(true);
    try {
      const data = await api.getDockerLab(tabId);
      setSnap(data);
      setErrorMsg(null);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const seedSample = async () => {
    setBusy(true);
    try {
      const data = await api.dockerLabSeedSample(tabId);
      setSnap(data);
      setErrorMsg(null);
      onVfsMutated(vfsRevision + 1);
      notify(t('docklab.seeded'));
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  if (loading && !snap) {
    return <div className="lab-empty">{t('netlab.refresh')}…</div>;
  }

  const dk = snap?.docker;

  return (
    <div className="netlab-root">
      <div className="lab-banner">
        <AlertTriangle size={14} />
        <span>{t('docklab.simBanner')}</span>
      </div>

      {errorMsg && (
        <div className="lab-error" role="alert">
          {errorMsg}
        </div>
      )}

      <div className="lab-toolbar">
        <div className="lab-presets">
          <Button variant="secondary" size="sm" disabled={busy} onClick={() => void seedSample()}>
            {t('docklab.seedSample')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void runCmd('docker build -t myapp:1.0 ~/docker-lab')}
          >
            {t('docklab.buildSample')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void runCmd('cd ~/docker-lab && docker compose up -d')}
          >
            {t('docklab.composeUp')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void runCmd('cd ~/docker-lab && docker compose down')}
          >
            {t('docklab.composeDown')}
          </Button>
        </div>
        <div className="lab-toolbar-actions">
          <Button variant="ghost" size="sm" disabled={busy} onClick={() => void refresh()}>
            <RefreshCw size={13} />
            {t('netlab.refresh')}
          </Button>
          <Button variant="secondary" size="sm" onClick={() => onRunInTerminal('docker ps -a && docker images')}>
            <Terminal size={13} />
            {t('netlab.openTerminal')}
          </Button>
        </div>
      </div>

      <div className="netlab-grid">
        <section className="lab-card lab-card-wide">
          <header className="lab-card-head">
            <Box size={15} />
            <h3>{t('docklab.containers')} ({dk?.containers.length ?? 0})</h3>
          </header>
          <div className="lab-list">
            {(dk?.containers ?? []).length === 0 ? (
              <div className="lab-empty-sm">{t('docklab.noContainers')}</div>
            ) : (
              (dk?.containers ?? []).map((c) => {
                const running = c.state === 'running';
                return (
                  <div key={c.id} className="lab-row">
                    <div className="lab-row-main">
                      <div className="lab-row-title">
                        <span className="mono">{c.name}</span>
                        <Badge tone={running ? 'accent' : 'neutral'}>{c.state}</Badge>
                        <span className="lab-muted mono">{c.image}</span>
                        <span className="lab-muted mono">{c.ip_address}</span>
                      </div>
                      <div className="lab-row-sub mono">
                        {c.id.slice(0, 12)} · {c.network}
                        {c.ports.length > 0 ? ` · ${c.ports.join(', ')}` : ''}
                      </div>
                    </div>
                    <div className="lab-toolbar-actions">
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={busy}
                        onClick={() => void runCmd(`docker logs ${c.name}`)}
                      >
                        logs
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={busy}
                        onClick={() => void runCmd(`docker ${running ? 'stop' : 'start'} ${c.name}`)}
                      >
                        {running ? <Square size={12} /> : <Play size={12} />}
                        {running ? 'stop' : 'start'}
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={busy}
                        onClick={() => void runCmd(`docker rm -f ${c.name}`)}
                        aria-label="Remove container"
                      >
                        <Trash2 size={12} />
                      </Button>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </section>

        <section className="lab-card">
          <header className="lab-card-head">
            <Layers size={15} />
            <h3>{t('docklab.images')} ({dk?.images.length ?? 0})</h3>
          </header>
          <div className="lab-list">
            {(dk?.images ?? []).map((img) => (
              <div key={img.id} className="lab-row lab-row-compact">
                <span className="mono">{img.repository}:{img.tag}</span>
                <span className="lab-muted tabular">{img.size_mb} MB</span>
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={busy}
                  onClick={() => void runCmd(`docker run -d ${img.repository}:${img.tag}`)}
                >
                  run
                </Button>
              </div>
            ))}
          </div>
        </section>

        <section className="lab-card">
          <header className="lab-card-head">
            <HardDrive size={15} />
            <h3>{t('docklab.volumes')} & {t('docklab.networks')}</h3>
          </header>
          <div className="lab-list">
            {(dk?.networks ?? []).map((n) => (
              <div key={n.name} className="lab-row lab-row-compact">
                <Network size={12} />
                <span className="mono">{n.name}</span>
                <span className="lab-muted mono">{n.subnet}</span>
              </div>
            ))}
            {(dk?.volumes ?? []).map((v) => (
              <div key={v.name} className="lab-row lab-row-compact">
                <HardDrive size={12} />
                <span className="mono">{v.name}</span>
                <span className="lab-muted">{v.driver}</span>
              </div>
            ))}
          </div>
        </section>

        <section className="lab-card lab-card-wide">
          <header className="lab-card-head">
            <Terminal size={15} />
            <h3>{t('docklab.cli')}</h3>
          </header>
          <div className="lab-quick-cmds">
            {[
              'docker images',
              'docker pull redis:7-alpine',
              'docker pull postgres:16-alpine',
              'docker run -d --name cache redis:7-alpine',
              'docker ps -a',
              'docker volume create data-vol',
              'docker network create backend',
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
              placeholder="docker ps -a"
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
