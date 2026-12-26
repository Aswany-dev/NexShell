import React, { useEffect, useRef, useState } from 'react';
import { AlertTriangle, CornerDownLeft, Search } from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  AssistantMode,
  CommandDoc,
  DistroProfile,
  ErrorDiagnosis,
  InputAnalysis,
  TabSnapshot,
  VerificationReport,
} from '../../api/types';
import { renderAnsi } from '../../utils/ansi';
import { AssistantBar } from './AssistantBar';

export interface HistoryEntry {
  id: number;
  prompt: string;
  command: string;
  stdout: string;
  stderr: string;
  exitCode: number;
  diagnosis: ErrorDiagnosis | null;
}

interface Props {
  tab: TabSnapshot;
  distro: DistroProfile;
  assistantMode: AssistantMode;
  entries: HistoryEntry[];
  onExecute: (command: string) => Promise<{ verification: VerificationReport | null } | void>;
  onClearLocal: () => void;
  prefillCommand?: string | null;
  onConsumePrefill?: () => void;
}

export const TerminalPane: React.FC<Props> = ({
  tab,
  distro,
  assistantMode,
  entries,
  onExecute,
  onClearLocal,
  prefillCommand,
  onConsumePrefill,
}) => {
  const [input, setInput] = useState('');
  const [analysis, setAnalysis] = useState<InputAnalysis | null>(null);
  const [showCompletions, setShowCompletions] = useState(false);
  const [histIdx, setHistIdx] = useState<number>(-1);
  const [rSearchOpen, setRSearchOpen] = useState(false);
  const [rSearchQuery, setRSearchQuery] = useState('');
  const [hoverDoc, setHoverDoc] = useState<CommandDoc | null>(null);
  const [busy, setBusy] = useState(false);

  const inputRef = useRef<HTMLInputElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const lastTabTime = useRef(0);

  useEffect(() => {
    if (prefillCommand) {
      setInput(prefillCommand);
      inputRef.current?.focus();
      onConsumePrefill?.();
    }
  }, [prefillCommand, onConsumePrefill]);

  useEffect(() => {
    scrollRef.current?.scrollTo({ top: scrollRef.current.scrollHeight });
  }, [entries.length, tab.prompt]);

  useEffect(() => {
    if (!input) {
      setAnalysis(null);
      setShowCompletions(false);
      return;
    }
    const timer = window.setTimeout(() => {
      api
        .analyzeInput(tab.id, input, input.length)
        .then((res) => setAnalysis(res))
        .catch(() => setAnalysis(null));
    }, 35);
    return () => window.clearTimeout(timer);
  }, [input, tab.id, assistantMode]);

  const submitCommand = async (cmdToRun?: string) => {
    const cmd = (cmdToRun ?? input).trimEnd();
    setInput('');
    setHistIdx(-1);
    setShowCompletions(false);
    setAnalysis(null);
    if (!cmd.trim()) return;
    setBusy(true);
    try {
      await onExecute(cmd);
    } finally {
      setBusy(false);
      setTimeout(() => inputRef.current?.focus(), 0);
    }
  };

  const applyCompletion = (insertText: string) => {
    const parts = input.split(/(\s+)/);
    if (parts.length > 0 && !input.endsWith(' ')) {
      parts[parts.length - 1] = insertText;
      setInput(parts.join(''));
    } else {
      setInput(input + insertText);
    }
    setShowCompletions(false);
    inputRef.current?.focus();
  };

  const rSearchMatch = rSearchQuery
    ? [...tab.history].reverse().find((h) => h.toLowerCase().includes(rSearchQuery.toLowerCase())) || ''
    : '';

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      if (!busy) {
        void submitCommand();
      }
      return;
    }
    if (e.key === 'l' && e.ctrlKey) {
      e.preventDefault();
      onClearLocal();
      return;
    }
    if (e.key === 'c' && e.ctrlKey) {
      e.preventDefault();
      setInput('');
      setHistIdx(-1);
      setShowCompletions(false);
      return;
    }
    if (e.key === 'r' && e.ctrlKey) {
      e.preventDefault();
      setRSearchOpen((o) => !o);
      setRSearchQuery('');
      return;
    }
    if (e.key === 'Tab') {
      e.preventDefault();
      const now = Date.now();
      if (analysis?.ghost_completion) {
        setInput((prev) => prev + analysis.ghost_completion);
        if (now - lastTabTime.current < 450 && analysis.completions.length > 1) {
          setShowCompletions(true);
        }
      } else if (analysis?.completions.length) {
        if (analysis.completions.length === 1) {
          applyCompletion(analysis.completions[0].insert_text);
        } else {
          setShowCompletions(true);
        }
      }
      lastTabTime.current = now;
      return;
    }
    if (e.key === 'ArrowRight' && analysis?.ghost_completion && e.currentTarget.selectionStart === input.length) {
      e.preventDefault();
      setInput((prev) => prev + analysis.ghost_completion);
      return;
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (tab.history.length === 0) return;
      const nextIdx = histIdx < 0 ? tab.history.length - 1 : Math.max(0, histIdx - 1);
      setHistIdx(nextIdx);
      setInput(tab.history[nextIdx] || '');
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (histIdx < 0) return;
      if (histIdx + 1 >= tab.history.length) {
        setHistIdx(-1);
        setInput('');
      } else {
        const nextIdx = histIdx + 1;
        setHistIdx(nextIdx);
        setInput(tab.history[nextIdx] || '');
      }
    }
  };

  const handleTokenHover = (cmdText: string) => {
    if (assistantMode === 'off') return;
    api
      .getCommandHover(cmdText)
      .then((doc) => setHoverDoc(doc))
      .catch(() => setHoverDoc(null));
  };

  return (
    <div className="term-pane" onClick={() => !rSearchOpen && inputRef.current?.focus()}>
      <div className="term-scroll" ref={scrollRef}>
        <div className="term-banner">
          <div>
            <strong>{distro.name} {distro.version}</strong> — {distro.codename} (NexShell Simulated Environment)
          </div>
          <div style={{ opacity: 0.85 }}>{distro.motd.trim()}</div>
          <div style={{ marginTop: 4, fontSize: 11, color: 'var(--text-muted)' }}>
            Tip: Type <code>help</code>, <code>neofetch</code>, or open the <strong>Academy</strong> rail for guided labs. Isolated virtual filesystem — host OS untouched.
          </div>
        </div>

        {entries.map((item) => (
          <div key={item.id} className="term-entry">
            <div className="term-cmd-line">
              <span className="term-prompt-prefix">{renderAnsi(item.prompt)}</span>
              <span>{item.command}</span>
            </div>
            {item.stdout && <div className="term-output">{renderAnsi(item.stdout)}</div>}
            {item.stderr && <div className="term-stderr">{renderAnsi(item.stderr)}</div>}
            {item.diagnosis && assistantMode !== 'off' && (
              <div className="term-diagnosis">
                <div className="diag-head">
                  <AlertTriangle size={13} />
                  <span>{item.diagnosis.headline}</span>
                </div>
                <div style={{ color: 'var(--text-secondary)' }}>{item.diagnosis.explanation}</div>
                <div style={{ color: 'var(--text-primary)' }}>{item.diagnosis.suggestion}</div>
                {item.diagnosis.suggested_command && (
                  <button
                    className="diag-fix-btn"
                    onClick={(e) => {
                      e.stopPropagation();
                      void submitCommand(item.diagnosis!.suggested_command!);
                    }}
                  >
                    <CornerDownLeft size={10} style={{ marginRight: 4, verticalAlign: 'middle' }} />
                    Run: {item.diagnosis.suggested_command}
                  </button>
                )}
              </div>
            )}
          </div>
        ))}

        {/* Live syntax-highlighted input line */}
        <div className="term-input-row">
          <span className="term-prompt-prefix">{renderAnsi(tab.prompt)}</span>
          <div className="term-input-wrap">
            <div className="term-input-mirror" aria-hidden="true">
              {analysis?.tokens.length ? (
                analysis.tokens.map((t, i) => (
                  <span
                    key={i}
                    className={`tok-${t.kind}`}
                    onMouseEnter={() => t.kind === 'command' && handleTokenHover(t.text)}
                    onMouseLeave={() => setHoverDoc(null)}
                    style={{ pointerEvents: t.kind === 'command' ? 'auto' : 'none' }}
                  >
                    {t.text}
                  </span>
                ))
              ) : (
                <span>{input}</span>
              )}
              {analysis?.ghost_completion && (
                <span className="tok-ghost">{analysis.ghost_completion}</span>
              )}
            </div>
            <input
              ref={inputRef}
              className="term-input-real"
              type="text"
              value={input}
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={handleKeyDown}
              autoFocus
              spellCheck={false}
              autoComplete="off"
              autoCorrect="off"
              autoCapitalize="off"
              aria-label="Linux terminal command input"
            />
          </div>
        </div>
      </div>

      {hoverDoc && (
        <div
          style={{
            position: 'absolute',
            bottom: 72,
            left: 16,
            background: 'var(--bg-elevated)',
            border: '1px solid var(--border-strong)',
            borderRadius: 4,
            padding: '8px 12px',
            maxWidth: 380,
            boxShadow: '0 8px 24px rgba(0,0,0,0.5)',
            fontSize: 12,
            zIndex: 20,
          }}
        >
          <div className="mono" style={{ color: 'var(--cyan)', fontWeight: 700 }}>{hoverDoc.syntax}</div>
          <div style={{ marginTop: 3, color: 'var(--text-secondary)' }}>{hoverDoc.summary}</div>
        </div>
      )}

      {rSearchOpen && (
        <div className="rsearch-bar" onClick={(e) => e.stopPropagation()}>
          <Search size={13} color="var(--accent)" />
          <span>(reverse-i-search):</span>
          <input
            autoFocus
            value={rSearchQuery}
            onChange={(e) => setRSearchQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                setRSearchOpen(false);
                inputRef.current?.focus();
              } else if (e.key === 'Enter') {
                setInput(rSearchMatch);
                setRSearchOpen(false);
                inputRef.current?.focus();
              }
            }}
            placeholder="type to search history..."
          />
          <span style={{ color: 'var(--accent)' }}>{rSearchMatch}</span>
        </div>
      )}

      {showCompletions && analysis && analysis.completions.length > 0 && (
        <div className="completions-grid">
          {analysis.completions.map((c) => (
            <button
              key={c.insert_text}
              className="comp-chip"
              title={c.detail}
              onClick={(e) => {
                e.stopPropagation();
                applyCompletion(c.insert_text);
              }}
            >
              {c.label}
            </button>
          ))}
        </div>
      )}

      <AssistantBar mode={assistantMode} hint={analysis?.hint ?? null} />
    </div>
  );
};
