import React, { useEffect, useState } from 'react';
import {
  AlertTriangle,
  GitBranch,
  GitCommitHorizontal,
  GitMerge,
  GitPullRequest,
  Play,
  RefreshCw,
  Terminal,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type { DistroId, GitLabSnapshot } from '../../api/types';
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

export const GitLabPanel: React.FC<Props> = ({
  tabId,
  distroId,
  vfsRevision,
  onVfsMutated,
  onRunInTerminal,
  notify,
}) => {
  const { t } = useI18n();
  const [snap, setSnap] = useState<GitLabSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [selectedRoot, setSelectedRoot] = useState<string | null>(null);
  const [cmdInput, setCmdInput] = useState('git status');
  const [prTitle, setPrTitle] = useState('Merge feature changes');
  const [prSource, setPrSource] = useState('');

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await api.getGitLab(tabId);
        if (cancelled) return;
        setSnap(data);
        setSelectedRoot((prev) =>
          prev && data.repos.some((r) => r.root === prev)
            ? prev
            : data.active_repo_path ?? data.repos[0]?.root ?? null,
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

  const activeRepo =
    snap?.repos.find((r) => r.root === selectedRoot) ??
    snap?.repos.find((r) => r.root === snap.active_repo_path) ??
    snap?.repos[0] ??
    null;

  const branchNames = Object.keys(activeRepo?.branches ?? {});
  const commits = Object.values(activeRepo?.commits ?? {})
    .sort((a, b) => b.timestamp - a.timestamp)
    .slice(0, 12);
  const effectiveSource =
    prSource && branchNames.includes(prSource)
      ? prSource
      : branchNames.find((b) => b !== 'main') ?? branchNames[0] ?? '';

  const runCmd = async (command: string) => {
    if (!command.trim()) return;
    setBusy(true);
    try {
      const data = await api.gitLabRun(tabId, command);
      setSnap(data);
      setErrorMsg(null);
      onVfsMutated(vfsRevision + 1);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const setupScenario = async (scenario: string, label: string) => {
    setBusy(true);
    try {
      const data = await api.gitLabSetupScenario(tabId, scenario);
      setSnap(data);
      if (data.active_repo_path) setSelectedRoot(data.active_repo_path);
      setErrorMsg(null);
      onVfsMutated(vfsRevision + 1);
      notify(label);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const createPr = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeRepo || !effectiveSource || !prTitle.trim()) return;
    setBusy(true);
    try {
      const data = await api.gitLabCreatePr(
        tabId,
        activeRepo.root,
        prTitle.trim(),
        effectiveSource,
        'main',
      );
      setSnap(data);
      setErrorMsg(null);
      notify(t('gitlab.prCreated'));
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const mergePr = async (prId: number) => {
    if (!activeRepo) return;
    setBusy(true);
    try {
      const data = await api.gitLabMergePr(tabId, activeRepo.root, prId);
      setSnap(data);
      setErrorMsg(null);
      onVfsMutated(vfsRevision + 1);
      notify(t('gitlab.prMerged'));
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const refresh = async () => {
    setBusy(true);
    try {
      const data = await api.getGitLab(tabId);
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

  return (
    <div className="netlab-root">
      <div className="lab-banner">
        <AlertTriangle size={14} />
        <span>{t('gitlab.simBanner')}</span>
      </div>

      {errorMsg && (
        <div className="lab-error" role="alert">
          {errorMsg}
        </div>
      )}

      <div className="lab-toolbar">
        <div className="lab-presets">
          <span className="lab-section-label">{t('gitlab.scenarios')}</span>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void setupScenario('feature_branch', t('gitlab.scFeature'))}
          >
            {t('gitlab.scFeature')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void setupScenario('merge_conflict', t('gitlab.scConflict'))}
          >
            {t('gitlab.scConflict')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => void setupScenario('rebase_history', t('gitlab.scRebase'))}
          >
            {t('gitlab.scRebase')}
          </Button>
        </div>
        <div className="lab-toolbar-actions">
          <Button variant="ghost" size="sm" disabled={busy} onClick={() => void refresh()}>
            <RefreshCw size={13} />
            {t('netlab.refresh')}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() =>
              onRunInTerminal(activeRepo ? `cd ${activeRepo.root} && git status` : 'git status')
            }
          >
            <Terminal size={13} />
            {t('netlab.openTerminal')}
          </Button>
        </div>
      </div>

      {(snap?.repos ?? []).length > 1 && (
        <div className="lab-quick-cmds">
          {(snap?.repos ?? []).map((r) => (
            <button
              key={r.root}
              type="button"
              className={`lab-chip mono ${activeRepo?.root === r.root ? 'is-active' : ''}`}
              onClick={() => setSelectedRoot(r.root)}
            >
              {r.root}
            </button>
          ))}
        </div>
      )}

      <div className="netlab-grid">
        <section className="lab-card">
          <header className="lab-card-head">
            <GitBranch size={15} />
            <h3>{t('gitlab.branches')}</h3>
            {activeRepo && activeRepo.conflicts.length > 0 && (
              <Badge tone="danger">{activeRepo.conflicts.length} conflict(s)</Badge>
            )}
          </header>
          {!activeRepo ? (
            <div className="lab-empty-sm">{t('gitlab.noRepo')}</div>
          ) : (
            <div className="lab-list">
              <div className="lab-row-sub mono">{activeRepo.root}</div>
              {Object.entries(activeRepo.branches).map(([name, tip]) => (
                <div key={name} className="lab-row lab-row-compact">
                  <span className="mono">{name}</span>
                  {activeRepo.head_branch === name && <Badge tone="accent">HEAD</Badge>}
                  <span className="lab-muted mono">{tip}</span>
                  {activeRepo.head_branch !== name && (
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={busy}
                      onClick={() => void runCmd(`git switch ${name}`)}
                    >
                      switch
                    </Button>
                  )}
                </div>
              ))}
            </div>
          )}
        </section>

        <section className="lab-card">
          <header className="lab-card-head">
            <GitCommitHorizontal size={15} />
            <h3>{t('gitlab.commits')}</h3>
          </header>
          <div className="lab-list">
            {commits.length === 0 ? (
              <div className="lab-empty-sm">{t('gitlab.noCommits')}</div>
            ) : (
              commits.map((c) => (
                <div key={c.id} className="lab-row lab-row-compact">
                  <span className="mono" style={{ color: 'var(--accent)' }}>
                    {c.id}
                  </span>
                  <span style={{ flex: 1 }}>{c.message}</span>
                  <span className="lab-muted">{c.parents.length > 1 ? 'merge' : ''}</span>
                </div>
              ))
            )}
          </div>
        </section>

        <section className="lab-card lab-card-wide">
          <header className="lab-card-head">
            <GitPullRequest size={15} />
            <h3>{t('gitlab.prs')}</h3>
          </header>
          <div className="lab-list">
            {(snap?.pull_requests ?? []).length === 0 ? (
              <div className="lab-empty-sm">{t('gitlab.noPrs')}</div>
            ) : (
              (snap?.pull_requests ?? []).map((pr) => (
                <div key={pr.id} className="lab-row lab-row-compact">
                  <Badge tone={pr.status === 'merged' ? 'accent' : 'warning'}>
                    #{pr.id} {pr.status}
                  </Badge>
                  <span style={{ flex: 1 }}>{pr.title}</span>
                  <span className="lab-muted mono">
                    {pr.source_branch} → {pr.target_branch}
                  </span>
                  {pr.status === 'open' && (
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={busy}
                      onClick={() => void mergePr(pr.id)}
                    >
                      <GitMerge size={12} />
                      {t('gitlab.mergePr')}
                    </Button>
                  )}
                </div>
              ))
            )}
          </div>
          {activeRepo && branchNames.length > 1 && (
            <form className="lab-inline-form" onSubmit={(e) => void createPr(e)}>
              <input
                className="lab-input lab-input-grow"
                value={prTitle}
                onChange={(e) => setPrTitle(e.target.value)}
                placeholder="PR title"
              />
              <select
                className="lab-select mono"
                value={effectiveSource}
                onChange={(e) => setPrSource(e.target.value)}
              >
                {branchNames
                  .filter((b) => b !== 'main')
                  .map((b) => (
                    <option key={b} value={b}>
                      {b} → main
                    </option>
                  ))}
              </select>
              <Button variant="secondary" size="sm" type="submit" disabled={busy}>
                {t('gitlab.createPr')}
              </Button>
            </form>
          )}
        </section>

        <section className="lab-card lab-card-wide">
          <header className="lab-card-head">
            <Terminal size={15} />
            <h3>{t('gitlab.cli')}</h3>
          </header>
          <div className="lab-quick-cmds">
            {[
              'git status',
              'git log --oneline --graph',
              'git branch',
              'git diff',
              'git add .',
              'git remote -v',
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
              placeholder="git status"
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
