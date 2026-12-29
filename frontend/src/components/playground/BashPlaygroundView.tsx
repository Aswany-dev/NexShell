import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  Play,
  Bug,
  CheckCircle2,
  Lightbulb,
  Save,
  Plus,
  Terminal,
  FileCode2,
  ChevronLeft,
  ChevronRight,
  BookOpen,
  X,
  XCircle,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  PlaygroundRunResponse,
  ProgressSummary,
  ScriptExerciseVerifyResponse,
  ScriptStudioExerciseCard,
  UnlockedAchievement,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { lintBashScript, tokenizeBashLine } from './bashSyntax';

interface Props {
  tabId: string;
  homeDir: string;
  vfsRevision: number;
  onVfsMutated: (rev: number) => void;
  onProgressUpdated: (p: ProgressSummary, unlocked: UnlockedAchievement[]) => void;
  onOpenInTerminal: (cmd: string) => void;
  notify: (msg: string) => void;
}

interface ScriptTemplate {
  id: string;
  title: string;
  filename: string;
  sampleArgs: string;
  summary: string;
  code: string;
}

const TEMPLATES: ScriptTemplate[] = [
  {
    id: 'vars-quoting',
    title: 'Variables & Quoting',
    filename: 'vars_demo.sh',
    sampleArgs: '',
    summary: 'Double vs single quotes and string interpolation',
    code: `#!/bin/bash
USER_ROLE="sysadmin"
HOST="nexshell-lab"
echo "Hello, $USER_ROLE on $HOST"
echo 'Single quotes stay literal: $USER_ROLE'
`,
  },
  {
    id: 'conditionals',
    title: 'Conditionals (if/elif/else)',
    filename: 'check_env.sh',
    sampleArgs: 'prod',
    summary: 'Branching on string comparisons and test brackets',
    code: `#!/bin/bash
ENV_NAME=$1
if [ "$ENV_NAME" = "prod" ]; then
  echo "STRICT: production checks enabled"
elif [ "$ENV_NAME" = "staging" ]; then
  echo "WARN: staging verification mode"
else
  echo "DEV: local sandbox mode ($ENV_NAME)"
fi
`,
  },
  {
    id: 'loops',
    title: 'for & while Loops',
    filename: 'loops_demo.sh',
    sampleArgs: '',
    summary: 'Iterate over lists and counter-driven while loops',
    code: `#!/bin/bash
for svc in ssh nginx cron; do
  echo "Checking service: $svc"
done

COUNT=1
while [ $COUNT -le 3 ]; do
  echo "Attempt #$COUNT"
  COUNT=$((COUNT + 1))
done
`,
  },
  {
    id: 'functions',
    title: 'Functions, local & return',
    filename: 'funcs_demo.sh',
    sampleArgs: 'NexShell',
    summary: 'Modular functions with scoped local vars and exit status',
    code: `#!/bin/bash
APP="global_app"

greet() {
  local APP=$1
  echo "Welcome to $APP"
  return 0
}

greet "$1"
echo "Function exit code: $?"
echo "Global APP preserved: $APP"
`,
  },
  {
    id: 'args-exit',
    title: 'Positional Args & Exit Codes',
    filename: 'args_demo.sh',
    sampleArgs: 'alpha beta gamma',
    summary: 'Inspect $1, $2, $# and conditional chaining with && / ||',
    code: `#!/bin/bash
echo "Arg count: $#"
echo "First arg: $1"
echo "Second arg: $2"

check_nonempty() {
  if [ "$1" != "" ]; then
    return 0
  fi
  return 1
}

check_nonempty "$1" && echo "OK: got input" || echo "MISSING: pass an arg"
`,
  },
  {
    id: 'pipes-redir',
    title: 'Pipes & Redirection',
    filename: 'pipe_demo.sh',
    sampleArgs: '',
    summary: 'Filter simulated VFS text via pipelines and save output',
    code: `#!/bin/bash
echo -e "INFO boot ok\\nERROR db timeout\\nINFO retry ok\\nERROR disk full" > /tmp/pg_sample.log
echo "Matching errors:"
grep ERROR /tmp/pg_sample.log | wc -l
grep ERROR /tmp/pg_sample.log
`,
  },
  {
    id: 'arithmetic',
    title: 'Arithmetic $((...))',
    filename: 'math_demo.sh',
    sampleArgs: '6 7',
    summary: 'Integer arithmetic inside expressions and loop accumulators',
    code: `#!/bin/bash
A=$1
B=$2
SUM=$((A + B))
PROD=$((A * B))
echo "Sum: $SUM"
echo "Product: $PROD"

TOTAL=0
for n in 1 2 3 4 5; do
  TOTAL=$((TOTAL + n))
done
echo "1+2+3+4+5 = $TOTAL"
`,
  },
  {
    id: 'log-backup',
    title: 'VFS Log Backup Automator',
    filename: 'backup_logs.sh',
    sampleArgs: '',
    summary: 'Create sample logs in VFS, archive to tar.gz, verify status',
    code: `#!/bin/bash
mkdir -p /tmp/pg_logs
echo "event=started" > /tmp/pg_logs/app.log
echo "event=healthy" > /tmp/pg_logs/health.log

backup_dir() {
  local src=$1
  local dest=$2
  tar -czf "$dest" "$src" && return 0 || return 1
}

backup_dir /tmp/pg_logs /tmp/pg_logs_bak.tar.gz
if [ $? -eq 0 ]; then
  echo "ARCHIVE_OK: /tmp/pg_logs_bak.tar.gz"
else
  echo "ARCHIVE_FAILED"
fi
`,
  },
];

const CHEAT_SHEET: [string, string][] = [
  ['#!/bin/bash', 'Shebang declaring Bash interpreter'],
  ['VAR="val" / $VAR', 'Assign without spaces around ='],
  ['if [ "$A" = "x" ]; then', 'Spaces are required inside [ ... ]'],
  ['for i in a b c; do ... done', 'Iterate over word list'],
  ['while [ $N -le 5 ]; do ... done', 'Numeric comparisons: -eq -ne -lt -le -gt -ge'],
  ['fn() { local x=$1; return 0; }', 'Function with local scope & return code'],
  ['$((x + y * 2))', 'Integer arithmetic expansion'],
  ['$1 $2 $# $?', 'Positional args, arg count, last exit code'],
  ['cmd1 && cmd2 || cmd3', 'Run cmd2 on exit 0; cmd3 on failure'],
  ['cmd > f.txt / cmd >> f.txt', 'Overwrite / append stdout to VFS file'],
];

function parseArgsInput(raw: string): string[] {
  const out: string[] = [];
  let cur = '';
  let quote: string | null = null;
  for (let i = 0; i < raw.length; i += 1) {
    const ch = raw[i];
    if (quote) {
      if (ch === quote) quote = null;
      else cur += ch;
    } else if (ch === '"' || ch === "'") {
      quote = ch;
    } else if (/\s/.test(ch)) {
      if (cur.length > 0) {
        out.push(cur);
        cur = '';
      }
    } else {
      cur += ch;
    }
  }
  if (cur.length > 0) out.push(cur);
  return out;
}

export const BashPlaygroundView: React.FC<Props> = ({
  tabId,
  homeDir,
  vfsRevision,
  onVfsMutated,
  onProgressUpdated,
  onOpenInTerminal,
  notify,
}) => {
  const { t } = useI18n();
  const defaultPath = `${homeDir.replace(/\/$/, '')}/scripts/${TEMPLATES[3].filename}`;
  const [scriptPath, setScriptPath] = useState(defaultPath);
  const [code, setCode] = useState(TEMPLATES[3].code);
  const [argsInput, setArgsInput] = useState(TEMPLATES[3].sampleArgs);
  const [vfsScripts, setVfsScripts] = useState<string[]>([]);
  const [exercises, setExercises] = useState<ScriptStudioExerciseCard[]>([]);
  const [activeExerciseId, setActiveExerciseId] = useState<string | null>(null);
  const [showHint, setShowHint] = useState(false);
  const [verifyResult, setVerifyResult] = useState<ScriptExerciseVerifyResponse | null>(null);
  const [checking, setChecking] = useState(false);
  const [runResult, setRunResult] = useState<PlaygroundRunResponse | null>(null);
  const [selectedStep, setSelectedStep] = useState<number>(0);
  const [running, setRunning] = useState(false);
  const [saving, setSaving] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [cheatOpen, setCheatOpen] = useState(false);
  const highlightRef = useRef<HTMLPreElement | null>(null);

  const refreshScripts = async (tid: string) => {
    try {
      const list = await api.listPlaygroundScripts(tid);
      setVfsScripts(list);
    } catch {
      // Keep existing list on transient error
    }
  };

  useEffect(() => {
    let active = true;
    api
      .listPlaygroundScripts(tabId)
      .then((list) => {
        if (active) setVfsScripts(list);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [tabId, vfsRevision]);

  useEffect(() => {
    let active = true;
    api
      .listScriptStudioExercises()
      .then((list) => {
        if (active) setExercises(list);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  const lineNumbers = useMemo(() => {
    const count = Math.max(1, code.split('\n').length);
    return Array.from({ length: count }, (_, i) => i + 1);
  }, [code]);

  const highlightedLines = useMemo(
    () => code.split('\n').map((line) => tokenizeBashLine(line)),
    [code],
  );

  const lintIssues = useMemo(() => lintBashScript(code), [code]);

  const activeExercise = useMemo(
    () => exercises.find((e) => e.id === activeExerciseId) ?? null,
    [exercises, activeExerciseId],
  );

  const loadTemplate = (tpl: ScriptTemplate) => {
    setActiveExerciseId(null);
    setVerifyResult(null);
    setShowHint(false);
    setScriptPath(`${homeDir.replace(/\/$/, '')}/scripts/${tpl.filename}`);
    setCode(tpl.code);
    setArgsInput(tpl.sampleArgs);
    setErrorMsg(null);
    setRunResult(null);
    setSelectedStep(0);
  };

  const loadExercise = (ex: ScriptStudioExerciseCard) => {
    setActiveExerciseId(ex.id);
    setVerifyResult(null);
    setShowHint(false);
    setScriptPath(`${homeDir.replace(/\/$/, '')}/scripts/${ex.id}.sh`);
    setCode(ex.starter_code);
    setArgsInput(ex.sample_args.join(' '));
    setErrorMsg(null);
    setRunResult(null);
    setSelectedStep(0);
  };

  const handleCheckExercise = async () => {
    if (!activeExercise) return;
    setChecking(true);
    setErrorMsg(null);
    try {
      const res = await api.verifyScriptStudioExercise(tabId, activeExercise.id, code);
      setVerifyResult(res);
      onProgressUpdated(res.progress, res.unlocked_achievements);
      if (res.passed) {
        setExercises((prev) =>
          prev.map((e) => (e.id === activeExercise.id ? { ...e, completed: true } : e)),
        );
        notify(
          res.xp_earned > 0
            ? t('pg.passed', { xp: res.xp_earned })
            : t('pg.passedReplay'),
        );
      } else {
        notify(t('pg.failed'));
      }
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setChecking(false);
    }
  };

  const handleLoadVfsScript = async (path: string) => {
    try {
      const preview = await api.vfsReadPreview(tabId, path);
      if (preview.is_binary) {
        setErrorMsg(`Cannot open binary file: ${path}`);
        return;
      }
      setActiveExerciseId(null);
      setVerifyResult(null);
      setShowHint(false);
      setScriptPath(path);
      setCode(preview.content);
      setErrorMsg(null);
      setRunResult(null);
      setSelectedStep(0);
    } catch (e) {
      setErrorMsg(String(e));
    }
  };

  const handleSave = async (): Promise<string | null> => {
    const target = scriptPath.trim();
    if (!target) {
      setErrorMsg('Enter a virtual filesystem path (e.g. ~/scripts/my_script.sh).');
      return null;
    }
    setSaving(true);
    setErrorMsg(null);
    try {
      const res = await api.savePlaygroundScript(tabId, target, code);
      setScriptPath(res.path);
      onVfsMutated(res.revision);
      await refreshScripts(tabId);
      notify(`Saved executable script: ${res.path} (+x)`);
      return res.path;
    } catch (e) {
      setErrorMsg(String(e));
      return null;
    } finally {
      setSaving(false);
    }
  };

  const handleRun = async (trace: boolean) => {
    setRunning(true);
    setErrorMsg(null);
    try {
      const parsedArgs = parseArgsInput(argsInput);
      const res = await api.runPlaygroundScript(tabId, code, parsedArgs, trace);
      setRunResult(res);
      setSelectedStep(0);
      onVfsMutated(res.vfs_revision);
      onProgressUpdated(res.progress, res.unlocked_achievements);
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setRunning(false);
    }
  };

  const handleOpenInTerminal = async () => {
    const saved = await handleSave();
    if (!saved) return;
    const argsSuffix = argsInput.trim() ? ` ${argsInput.trim()}` : '';
    const escapedPath = saved.includes(' ') ? `'${saved.replace(/'/g, "'\\''")}'` : saved;
    onOpenInTerminal(`${escapedPath}${argsSuffix}`);
  };

  const activeTraceStep =
    runResult && runResult.trace.length > 0
      ? runResult.trace[Math.min(selectedStep, runResult.trace.length - 1)]
      : null;

  const displayedVars = activeTraceStep
    ? activeTraceStep.variables
    : runResult?.final_variables || {};
  const varEntries = Object.entries(displayedVars);

  return (
    <div className="playground-layout">
      {/* Left Sidebar: VFS Scripts + Templates + Cheat-sheet */}
      <aside className="pg-sidebar">
        <div>
          <h2 style={{ fontSize: 15, fontWeight: 700, display: 'flex', alignItems: 'center', gap: 6 }}>
            <FileCode2 size={15} color="var(--accent)" /> Bash Playground
          </h2>
          <p style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 2 }}>
            Runs strictly inside your isolated virtual filesystem.
          </p>
        </div>

        <div>
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 6 }}>
            <span className="level-header" style={{ marginBottom: 0 }}>My VFS Scripts ({vfsScripts.length})</span>
            <button
              type="button"
              className="fe-edit-btn"
              onClick={() => {
                setScriptPath(`${homeDir.replace(/\/$/, '')}/scripts/script.sh`);
                setCode('#!/bin/bash\n# Draft your simulated Bash script here\necho "Hello from NexShell"\n');
                setArgsInput('');
                setRunResult(null);
                setErrorMsg(null);
              }}
              title="Start a blank script"
            >
              <Plus size={10} /> New
            </button>
          </div>
          {vfsScripts.length === 0 ? (
            <div style={{ fontSize: 11, color: 'var(--text-muted)', padding: '4px 2px' }}>
              No `.sh` scripts in `~/scripts` yet. Save a script to persist it in the live VFS.
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
              {vfsScripts.map((p) => {
                const name = p.split('/').pop() || p;
                return (
                  <button
                    type="button"
                    key={p}
                    className={`lesson-nav-btn ${scriptPath === p ? 'active' : ''}`}
                    onClick={() => void handleLoadVfsScript(p)}
                    title={p}
                  >
                    <span className="mono" style={{ fontSize: 11, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {name}
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        <div>
          <div className="level-header">
            {t('pg.exercises')} ({exercises.filter((e) => e.completed).length}/{exercises.length})
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
            {exercises.map((ex) => (
              <button
                type="button"
                key={ex.id}
                className={`pg-ex-btn ${activeExerciseId === ex.id ? 'active' : ''}`}
                onClick={() => loadExercise(ex)}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 5, justifyContent: 'space-between' }}>
                  <span style={{ fontWeight: 600, fontSize: 11.5 }}>{ex.title}</span>
                  {ex.completed && <CheckCircle2 size={12} color="var(--accent)" />}
                </div>
                <div style={{ fontSize: 10, color: 'var(--text-muted)', display: 'flex', gap: 6 }}>
                  <span>{ex.mode === 'debug' ? t('pg.debug') : t('pg.author')}</span>
                  <span>·</span>
                  <span>{ex.difficulty}</span>
                  <span>·</span>
                  <span>+{ex.xp} XP</span>
                </div>
              </button>
            ))}
          </div>
        </div>

        <div>
          <div className="level-header">Interactive Templates ({TEMPLATES.length})</div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 3 }}>
            {TEMPLATES.map((tpl) => (
              <button
                type="button"
                key={tpl.id}
                className="pg-template-btn"
                onClick={() => loadTemplate(tpl)}
              >
                <div style={{ fontWeight: 600, fontSize: 11.5 }}>{tpl.title}</div>
                <div style={{ fontSize: 10, color: 'var(--text-muted)' }}>{tpl.summary}</div>
              </button>
            ))}
          </div>
        </div>

        <div className="pg-cheat-wrap">
          <button
            type="button"
            className="pg-cheat-toggle"
            onClick={() => setCheatOpen((v) => !v)}
          >
            <BookOpen size={12} /> Bash Syntax Cheat-Sheet
            <span style={{ marginLeft: 'auto', fontSize: 10 }}>{cheatOpen ? 'Hide' : 'Show'}</span>
          </button>
          {cheatOpen && (
            <div className="pg-cheat-list">
              {CHEAT_SHEET.map(([syn, desc]) => (
                <div key={syn} className="pg-cheat-row">
                  <code className="mono" style={{ color: 'var(--cyan)', fontSize: 10 }}>{syn}</code>
                  <span style={{ fontSize: 10, color: 'var(--text-muted)' }}>{desc}</span>
                </div>
              ))}
            </div>
          )}
        </div>
      </aside>

      {/* Center Editor + Bottom Output / Debugger Split */}
      <div className="pg-main">
        <div className="pg-toolbar">
          <label className="pg-field" style={{ flex: 1, minWidth: 180 }}>
            <span className="pg-field-label">VFS Path</span>
            <input
              type="text"
              className="text-input mono"
              value={scriptPath}
              onChange={(e) => setScriptPath(e.target.value)}
              placeholder="~/scripts/hello.sh"
              style={{ fontSize: 12, padding: '4px 8px' }}
            />
          </label>
          <label className="pg-field" style={{ width: 170 }}>
            <span className="pg-field-label">Args ($1 $2 ...)</span>
            <input
              type="text"
              className="text-input mono"
              value={argsInput}
              onChange={(e) => setArgsInput(e.target.value)}
              placeholder="arg1 arg2"
              style={{ fontSize: 12, padding: '4px 8px' }}
            />
          </label>
          <div className="pg-actions">
            <button
              type="button"
              className="icon-btn"
              disabled={saving}
              onClick={() => void handleSave()}
              title="Save script to VFS and mark executable (chmod 755)"
            >
              <Save size={13} /> Save (+x)
            </button>
            <button
              type="button"
              className="icon-btn primary"
              disabled={running}
              onClick={() => void handleRun(false)}
            >
              <Play size={13} /> Run
            </button>
            <button
              type="button"
              className="icon-btn"
              disabled={running}
              onClick={() => void handleRun(true)}
              style={{ borderColor: 'rgba(34,211,238,0.45)', color: 'var(--cyan)' }}
            >
              <Bug size={13} /> Debug Trace
            </button>
            <button
              type="button"
              className="icon-btn"
              disabled={saving}
              onClick={() => void handleOpenInTerminal()}
              title="Save script and execute it in the active terminal pane"
            >
              <Terminal size={13} /> Run in Terminal
            </button>
            {activeExercise && (
              <button
                type="button"
                className="icon-btn primary"
                disabled={checking}
                onClick={() => void handleCheckExercise()}
              >
                <CheckCircle2 size={13} /> {t('pg.checkExercise')}
              </button>
            )}
          </div>
        </div>

        {activeExercise && (
          <div className="pg-ex-banner">
            <div className="pg-ex-head">
              <strong style={{ fontSize: 12.5 }}>{activeExercise.title}</strong>
              <span className="tag">{activeExercise.mode === 'debug' ? t('pg.debug') : t('pg.author')}</span>
              <span className="tag">{activeExercise.difficulty}</span>
              <span className="tag green">+{activeExercise.xp} XP</span>
              <span style={{ flex: 1 }} />
              <button
                type="button"
                className="fe-edit-btn"
                onClick={() => setShowHint((v) => !v)}
              >
                <Lightbulb size={11} /> {t('pg.showHint')}
              </button>
              <button
                type="button"
                className="fe-edit-btn"
                onClick={() => {
                  setActiveExerciseId(null);
                  setVerifyResult(null);
                  setShowHint(false);
                }}
              >
                <X size={11} /> {t('pg.exitExercise')}
              </button>
            </div>
            <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>{activeExercise.prompt}</div>
            {showHint && (
              <div style={{ fontSize: 11.5, color: 'var(--amber)' }}>
                {activeExercise.hint}
              </div>
            )}
            {verifyResult && (
              <div className="pg-ex-checks">
                {verifyResult.checks.map((c) => (
                  <span key={c.label} className={`pg-ex-check ${c.passed ? 'is-pass' : 'is-fail'}`}>
                    {c.passed ? <CheckCircle2 size={11} /> : <XCircle size={11} />}
                    <span>{c.label}</span>
                  </span>
                ))}
              </div>
            )}
          </div>
        )}

        {errorMsg && (
          <div className="notice-banner" style={{ margin: '8px 14px 0', borderColor: 'var(--danger)', color: 'var(--danger)' }}>
            {errorMsg}
          </div>
        )}

        <div className="pg-editor-wrap">
          <div className="pg-gutter mono" aria-hidden="true">
            {lineNumbers.map((n) => (
              <div key={n}>{n}</div>
            ))}
          </div>
          <div className="pg-editor-stack">
            <pre ref={highlightRef} className="pg-highlight" aria-hidden="true">
              {highlightedLines.map((tokens, lineIdx) => (
                <div key={lineIdx} className="pg-highlight-line">
                  {tokens.length === 0
                    ? '\u200b'
                    : tokens.map((tok, tIdx) =>
                        tok.kind === 'plain' ? (
                          <React.Fragment key={tIdx}>{tok.text}</React.Fragment>
                        ) : (
                          <span key={tIdx} className={`pg-tok-${tok.kind}`}>
                            {tok.text}
                          </span>
                        ),
                      )}
                </div>
              ))}
            </pre>
            <textarea
              className="pg-textarea mono"
              value={code}
              onChange={(e) => setCode(e.target.value)}
              onScroll={(e) => {
                if (highlightRef.current) {
                  highlightRef.current.scrollTop = e.currentTarget.scrollTop;
                  highlightRef.current.scrollLeft = e.currentTarget.scrollLeft;
                }
              }}
              spellCheck={false}
              aria-label="Bash script editor"
              onKeyDown={(e) => {
                if (e.key === 'Tab') {
                  e.preventDefault();
                  const el = e.currentTarget;
                  const start = el.selectionStart;
                  const end = el.selectionEnd;
                  const next = `${code.slice(0, start)}  ${code.slice(end)}`;
                  setCode(next);
                  requestAnimationFrame(() => {
                    el.selectionStart = start + 2;
                    el.selectionEnd = start + 2;
                  });
                }
              }}
            />
          </div>
        </div>

        <div className="pg-lint-bar">
          {lintIssues.length === 0 ? (
            <span className="pg-lint-ok">
              <CheckCircle2 size={12} /> {t('pg.lintOk')}
            </span>
          ) : (
            lintIssues.slice(0, 3).map((issue, idx) => (
              <span key={idx} className={`pg-lint-issue is-${issue.severity}`}>
                <AlertTriangle size={12} /> L{issue.line}: {issue.message}
              </span>
            ))
          )}
        </div>

        <div className="pg-output-area">
          <div className="pg-output-bar">
            <span className="dock-section-title" style={{ marginBottom: 0 }}>Output & Debugger</span>
            {runResult && (
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <span className={`tag ${runResult.exit_code === 0 ? 'green' : 'red'}`}>
                  exit {runResult.exit_code}
                </span>
                <span className="tag">{runResult.duration_ms} ms</span>
                {runResult.trace.length > 0 && (
                  <span className="tag">{runResult.trace.length} trace step{runResult.trace.length === 1 ? '' : 's'}</span>
                )}
              </div>
            )}
          </div>

          <div className="pg-output-grid">
            {/* stdout / stderr */}
            <div className="pg-stream-pane">
              {!runResult ? (
                <div style={{ color: 'var(--text-muted)', fontSize: 12, padding: 10 }}>
                  Click <strong>Run</strong> to execute your script in the simulated shell, or <strong>Debug Trace</strong> to inspect every statement and variable step-by-step.
                </div>
              ) : (
                <div style={{ padding: 10, display: 'flex', flexDirection: 'column', gap: 8 }}>
                  {runResult.stdout && (
                    <pre className="pg-pre mono">{runResult.stdout}</pre>
                  )}
                  {runResult.stderr && (
                    <pre className="pg-pre mono" style={{ color: 'var(--danger)' }}>{runResult.stderr}</pre>
                  )}
                  {!runResult.stdout && !runResult.stderr && (
                    <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>(No output produced)</span>
                  )}
                </div>
              )}
            </div>

            {/* Step-by-Step Trace Debugger */}
            {runResult && runResult.trace.length > 0 && (
              <div className="pg-trace-pane">
                <div className="pg-trace-head">
                  <span style={{ fontSize: 11, fontWeight: 700, color: 'var(--cyan)' }}>
                    Step {selectedStep + 1} / {runResult.trace.length}
                  </span>
                  <div style={{ display: 'flex', gap: 4 }}>
                    <button
                      type="button"
                      className="fe-edit-btn"
                      disabled={selectedStep <= 0}
                      onClick={() => setSelectedStep((s) => Math.max(0, s - 1))}
                    >
                      <ChevronLeft size={12} /> Prev
                    </button>
                    <button
                      type="button"
                      className="fe-edit-btn"
                      disabled={selectedStep >= runResult.trace.length - 1}
                      onClick={() => setSelectedStep((s) => Math.min(runResult.trace.length - 1, s + 1))}
                    >
                      Next <ChevronRight size={12} />
                    </button>
                  </div>
                </div>
                <div className="pg-trace-list">
                  {runResult.trace.map((st, idx) => (
                    <button
                      type="button"
                      key={st.step}
                      className={`pg-trace-row ${idx === selectedStep ? 'active' : ''} ${st.exit_code !== 0 ? 'is-failed' : ''}`}
                      style={{ paddingLeft: 8 + Math.min(st.depth, 5) * 12 }}
                      onClick={() => setSelectedStep(idx)}
                    >
                      <span className="pg-step-num mono">{st.step}</span>
                      <span className="tag" style={{ fontSize: 9, padding: '1px 4px' }}>{st.kind}</span>
                      <span className="mono" style={{ fontSize: 11, flex: 1, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                        {st.summary}
                      </span>
                      <span className={`mono ${st.exit_code === 0 ? 'pg-ok' : 'pg-err'}`}>
                        {st.exit_code}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            )}

            {/* Live Variables Inspector */}
            <div className="pg-vars-pane">
              <div className="pg-vars-head">
                {activeTraceStep ? `Variables @ Step ${activeTraceStep.step}` : 'Variables'}
              </div>
              {varEntries.length === 0 ? (
                <div style={{ fontSize: 11, color: 'var(--text-muted)', padding: 8 }}>
                  Run a script to inspect user variables, `$1..$n`, `$#`, and `$?`.
                </div>
              ) : (
                <div className="pg-vars-list">
                  {varEntries.map(([k, v]) => (
                    <div key={k} className="pg-var-row mono">
                      <span style={{ color: 'var(--tok-var)' }}>${k}</span>
                      <span style={{ color: 'var(--text-secondary)', wordBreak: 'break-all' }}>{v}</span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
