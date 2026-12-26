import React, { useCallback, useEffect, useRef, useState } from 'react';
import { AlertTriangle, BookOpen, CornerDownLeft, Search } from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  AssistantMode,
  CommandDoc,
  CompletionItem,
  DistroProfile,
  ErrorDiagnosis,
  ErrorMode,
  InputAnalysis,
  TabSnapshot,
  TerminalMode,
  VerificationReport,
} from '../../api/types';
import { renderAnsi } from '../../utils/ansi';
import { AssistantBar } from './AssistantBar';
import { useI18n } from '../../i18n/context';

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
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
  errorMode: ErrorMode;
  entries: HistoryEntry[];
  isFocused: boolean;
  isSplit: boolean;
  onFocus: () => void;
  onExecute: (command: string) => Promise<{ verification: VerificationReport | null } | void>;
  onClearLocal: () => void;
  onOpenLesson: (lessonId: string) => void;
  onToggleErrorMode: () => void;
  prefillCommand?: string | null;
  onConsumePrefill?: () => void;
}

const LARGE_OUTPUT_LINE_LIMIT = 400;
const LARGE_OUTPUT_CHAR_LIMIT = 64_000;
const LARGE_OUTPUT_EDGE_LINES = 150;

function computeLongestCommonPrefix(items: string[]): string {
  if (items.length === 0) return '';
  let prefix = items[0];
  for (let i = 1; i < items.length; i++) {
    while (!items[i].startsWith(prefix) && prefix.length > 0) {
      prefix = prefix.slice(0, -1);
    }
    if (!prefix) break;
  }
  return prefix;
}

interface EntryRowProps {
  item: HistoryEntry;
  showDiagnosis: boolean;
  onRunSuggested: (cmd: string) => void;
  onPrefill: (cmd: string) => void;
  onOpenLesson: (lessonId: string) => void;
  onToggleErrorMode: () => void;
}

const TerminalEntryRow = React.memo<EntryRowProps>(
  ({ item, showDiagnosis, onRunSuggested, onPrefill, onOpenLesson, onToggleErrorMode }) => {
    const { t, isRtl } = useI18n();
    const [expanded, setExpanded] = useState(false);

    const lines = item.stdout ? item.stdout.split('\n') : [];
    const isLarge =
      item.stdout.length > LARGE_OUTPUT_CHAR_LIMIT || lines.length > LARGE_OUTPUT_LINE_LIMIT;
    const displayedStdout =
      isLarge && !expanded
        ? `${lines.slice(0, LARGE_OUTPUT_EDGE_LINES).join('\n')}\n… (${lines.length - LARGE_OUTPUT_EDGE_LINES * 2} lines hidden for smooth rendering) …\n${lines.slice(-LARGE_OUTPUT_EDGE_LINES).join('\n')}`
        : item.stdout;

    return (
      <div className="term-entry">
        <div className="term-cmd-line" dir="ltr">
          <span className="term-prompt-prefix">{renderAnsi(item.prompt)}</span>
          <span>{item.command}</span>
        </div>
        {item.stdout && (
          <div className="term-output" dir="ltr">
            {renderAnsi(displayedStdout)}
            {isLarge && (
              <button
                className="diag-fix-btn"
                style={{ marginTop: 6, display: 'inline-block' }}
                onClick={(e) => {
                  e.stopPropagation();
                  setExpanded((prev) => !prev);
                }}
              >
                {expanded ? 'Collapse large output' : `Show all ${lines.length} lines`}
              </button>
            )}
          </div>
        )}
        {item.stderr && <div className="term-stderr" dir="ltr">{renderAnsi(item.stderr)}</div>}
        {item.diagnosis && showDiagnosis && (
          <div
            className="term-diagnosis"
            dir={isRtl ? 'rtl' : 'ltr'}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="diag-head-row">
              <div className="diag-head">
                <AlertTriangle size={13} />
                <span>{t('err.title')}: {item.diagnosis.headline}</span>
              </div>
              <button
                type="button"
                className="diag-mode-link"
                onClick={onToggleErrorMode}
                title="Switch to standard Linux-style error output only"
              >
                {t('err.standardToggle')}
              </button>
            </div>
            {item.diagnosis.root_cause && (
              <div className="diag-block">
                <span className="diag-label">{t('err.why')}: </span>
                <span style={{ color: 'var(--text-secondary)' }}>{item.diagnosis.root_cause}</span>
              </div>
            )}
            <div className="diag-block">
              <span className="diag-label">{t('err.fix')}: </span>
              <span style={{ color: 'var(--text-primary)' }}>{item.diagnosis.suggestion}</span>
            </div>
            <div className="diag-actions-row">
              {item.diagnosis.suggested_command && (
                <button
                  type="button"
                  className="diag-fix-btn"
                  dir="ltr"
                  onClick={() => onRunSuggested(item.diagnosis!.suggested_command!)}
                >
                  <CornerDownLeft size={10} style={{ marginInlineEnd: 4, verticalAlign: 'middle' }} />
                  {item.diagnosis.suggested_command}
                </button>
              )}
              {item.diagnosis.related_commands.length > 0 && (
                <div className="diag-pills-inline">
                  <span className="diag-label">{t('err.related')}:</span>
                  {item.diagnosis.related_commands.map((rc) => (
                    <button
                      key={rc}
                      type="button"
                      className="asst-related-chip mono"
                      dir="ltr"
                      onClick={() => onPrefill(`${rc} `)}
                    >
                      {rc}
                    </button>
                  ))}
                </div>
              )}
              {item.diagnosis.learning_resources.length > 0 && (
                <div className="diag-pills-inline">
                  <BookOpen size={11} color="var(--cyan)" />
                  <span className="diag-label">{t('err.resources')}:</span>
                  {item.diagnosis.learning_resources.map((res) => (
                    <button
                      key={res.lesson_id}
                      type="button"
                      className="diag-lesson-btn"
                      onClick={() => onOpenLesson(res.lesson_id)}
                    >
                      {res.title}
                    </button>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}
      </div>
    );
  },
);

TerminalEntryRow.displayName = 'TerminalEntryRow';

export const TerminalPane: React.FC<Props> = ({
  tab,
  distro,
  terminalMode,
  assistantMode,
  errorMode,
  entries,
  isFocused,
  isSplit,
  onFocus,
  onExecute,
  onClearLocal,
  onOpenLesson,
  onToggleErrorMode,
  prefillCommand,
  onConsumePrefill,
}) => {
  const { t, translateCommandSummary } = useI18n();
  const [input, setInput] = useState('');
  const [cursor, setCursor] = useState(0);
  const [analysis, setAnalysis] = useState<InputAnalysis | null>(null);
  const [showCompletions, setShowCompletions] = useState(false);
  const [selectedCompletionIdx, setSelectedCompletionIdx] = useState(0);
  const [completionNavActive, setCompletionNavActive] = useState(false);
  const [histIdx, setHistIdx] = useState<number>(-1);
  const [rSearchOpen, setRSearchOpen] = useState(false);
  const [rSearchQuery, setRSearchQuery] = useState('');
  const [hoverDoc, setHoverDoc] = useState<CommandDoc | null>(null);
  const [busy, setBusy] = useState(false);

  const inputRef = useRef<HTMLInputElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);

  const [lastPrefill, setLastPrefill] = useState<string | null>(null);
  if (prefillCommand && prefillCommand !== lastPrefill) {
    setLastPrefill(prefillCommand);
    setInput(prefillCommand);
    setCursor(prefillCommand.length);
  } else if (!prefillCommand && lastPrefill !== null) {
    setLastPrefill(null);
  }

  useEffect(() => {
    if (prefillCommand && isFocused) {
      inputRef.current?.focus();
      onConsumePrefill?.();
    }
  }, [prefillCommand, isFocused, onConsumePrefill]);

  useEffect(() => {
    scrollRef.current?.scrollTo({ top: scrollRef.current.scrollHeight });
  }, [entries.length, tab.prompt]);

  useEffect(() => {
    if (!input) {
      return;
    }
    const timer = window.setTimeout(() => {
      api
        .analyzeInput(tab.id, input, cursor)
        .then((res) => {
          setAnalysis(res);
          setSelectedCompletionIdx(0);
          setCompletionNavActive(false);
        })
        .catch(() => setAnalysis(null));
    }, 30);
    return () => window.clearTimeout(timer);
  }, [input, cursor, tab.id, assistantMode, terminalMode]);

  const setInputAndFocus = useCallback((nextVal: string, nextCursor?: number) => {
    const pos = nextCursor ?? nextVal.length;
    setInput(nextVal);
    setCursor(pos);
    setShowCompletions(false);
    setCompletionNavActive(false);
    window.setTimeout(() => {
      const el = inputRef.current;
      if (el) {
        el.focus();
        el.setSelectionRange(pos, pos);
      }
    }, 0);
  }, []);

  const submitCommand = async (cmdToRun?: string) => {
    const cmd = (cmdToRun ?? input).trimEnd();
    setInput('');
    setCursor(0);
    setHistIdx(-1);
    setShowCompletions(false);
    setCompletionNavActive(false);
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

  const applyCompletion = useCallback(
    (item: CompletionItem, currentAnalysis: InputAnalysis | null) => {
      if (item.replaces_full_line) {
        setInputAndFocus(item.insert_text, item.insert_text.length);
        return;
      }
      const start = currentAnalysis?.replace_start ?? input.length;
      const end = currentAnalysis?.replace_end ?? input.length;
      const needsTrailingSpace =
        ['command', 'flag', 'mode', 'variable', 'service', 'package', 'pid'].includes(item.kind) &&
        !item.insert_text.endsWith('/') &&
        !input.slice(end).startsWith(' ');
      const inserted = needsTrailingSpace ? `${item.insert_text} ` : item.insert_text;
      const next = input.slice(0, start) + inserted + input.slice(end);
      setInputAndFocus(next, start + inserted.length);
    },
    [input, setInputAndFocus],
  );

  const handleInsertFlag = useCallback(
    (flag: string) => {
      const needsSpace = input.length > 0 && !input.endsWith(' ');
      const next = `${input}${needsSpace ? ' ' : ''}${flag} `;
      setInputAndFocus(next, next.length);
    },
    [input, setInputAndFocus],
  );

  const rSearchMatch = rSearchQuery
    ? [...tab.history].reverse().find((h) => h.toLowerCase().includes(rSearchQuery.toLowerCase())) || ''
    : '';

  const effectiveAnalysis = input ? analysis : null;
  const completions = effectiveAnalysis?.completions ?? [];
  const effectiveShowCompletions = input && showCompletions && completions.length > 0;
  const safeSelectedIdx =
    completions.length > 0 ? Math.min(selectedCompletionIdx, completions.length - 1) : 0;

  const triggerAutocomplete = async (forceOpen: boolean) => {
    let cur = effectiveAnalysis;
    if (!cur) {
      try {
        cur = await api.analyzeInput(tab.id, input, cursor);
        setAnalysis(cur);
      } catch {
        return;
      }
    }
    const items = cur.completions;
    if (items.length === 0) return;

    if (forceOpen) {
      setShowCompletions(true);
      setSelectedCompletionIdx(0);
      setCompletionNavActive(false);
      return;
    }

    if (showCompletions && completionNavActive) {
      applyCompletion(items[Math.min(selectedCompletionIdx, items.length - 1)], cur);
      return;
    }

    const tokenItems = items.filter((c) => !c.replaces_full_line);
    if (items.length === 1) {
      applyCompletion(items[0], cur);
      return;
    }
    if (tokenItems.length === 1) {
      applyCompletion(tokenItems[0], cur);
      return;
    }
    if (tokenItems.length > 1) {
      const typed = input.slice(cur.replace_start, cur.replace_end);
      const lcp = computeLongestCommonPrefix(tokenItems.map((c) => c.insert_text));
      if (lcp.length > typed.length) {
        const next = input.slice(0, cur.replace_start) + lcp + input.slice(cur.replace_end);
        setInputAndFocus(next, cur.replace_start + lcp.length);
        return;
      }
    }
    setShowCompletions(true);
    setSelectedCompletionIdx(0);
    setCompletionNavActive(false);
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === ' ' && e.ctrlKey) {
      e.preventDefault();
      void triggerAutocomplete(true);
      return;
    }
    if (e.key === 'Escape' && effectiveShowCompletions) {
      e.preventDefault();
      setShowCompletions(false);
      setCompletionNavActive(false);
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      if (effectiveShowCompletions && completionNavActive && completions[safeSelectedIdx]) {
        applyCompletion(completions[safeSelectedIdx], effectiveAnalysis);
        return;
      }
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
      setCursor(0);
      setHistIdx(-1);
      setShowCompletions(false);
      setCompletionNavActive(false);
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
      void triggerAutocomplete(false);
      return;
    }
    if (e.key === 'ArrowRight' && effectiveAnalysis?.ghost_completion && e.currentTarget.selectionStart === input.length) {
      e.preventDefault();
      const next = input + effectiveAnalysis.ghost_completion;
      setInputAndFocus(next, next.length);
      return;
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (effectiveShowCompletions) {
        setCompletionNavActive(true);
        setSelectedCompletionIdx((prev) => (prev - 1 + completions.length) % completions.length);
        return;
      }
      if (tab.history.length === 0) return;
      const nextIdx = histIdx < 0 ? tab.history.length - 1 : Math.max(0, histIdx - 1);
      const h = tab.history[nextIdx] || '';
      setHistIdx(nextIdx);
      setInput(h);
      setCursor(h.length);
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (effectiveShowCompletions) {
        setCompletionNavActive(true);
        setSelectedCompletionIdx((prev) => (prev + 1) % completions.length);
        return;
      }
      if (histIdx < 0) return;
      if (histIdx + 1 >= tab.history.length) {
        setHistIdx(-1);
        setInput('');
        setCursor(0);
      } else {
        const nextIdx = histIdx + 1;
        const h = tab.history[nextIdx] || '';
        setHistIdx(nextIdx);
        setInput(h);
        setCursor(h.length);
      }
    }
  };

  const handleTokenHover = (cmdText: string) => {
    if (terminalMode === 'pro' || assistantMode === 'off') return;
    api
      .getCommandHover(cmdText)
      .then((doc) => setHoverDoc(doc))
      .catch(() => setHoverDoc(null));
  };

  const submitRef = useRef(submitCommand);
  useEffect(() => {
    submitRef.current = submitCommand;
  });
  const handleRunSuggested = useCallback((cmd: string) => {
    void submitRef.current(cmd);
  }, []);

  const syncCursor = (el: HTMLInputElement) => {
    const pos = el.selectionStart ?? el.value.length;
    setCursor(pos);
  };

  const showDiagnosis =
    terminalMode === 'learn' && errorMode === 'educational' && assistantMode !== 'off';

  return (
    <div
      className={`term-pane ${isSplit && isFocused ? 'pane-focused' : ''}`}
      onMouseDown={onFocus}
      onClick={() => !rSearchOpen && inputRef.current?.focus()}
    >
      <div className="term-scroll" ref={scrollRef} dir="ltr">
        <div className={`term-banner ${terminalMode === 'pro' ? 'pro-minimal' : ''}`}>
          {terminalMode === 'pro' ? (
            <>
              <div style={{ opacity: 0.78 }}>{distro.motd.trim()}</div>
              <div style={{ marginTop: 2, fontSize: 10, color: 'var(--text-muted)' }}>
                {t('term.proBanner')}
              </div>
            </>
          ) : (
            <>
              <div>
                <strong>{distro.name} {distro.version}</strong> — {distro.codename} (NexShell Simulated Environment)
              </div>
              <div style={{ opacity: 0.85 }}>{distro.motd.trim()}</div>
              <div style={{ marginTop: 4, fontSize: 11, color: 'var(--text-muted)' }}>
                Tip: Type <code>help</code>, press <code>Tab</code> / <code>Ctrl+Space</code> for context-aware autocomplete, or switch to <strong>Pro</strong> mode (<code>Ctrl+Shift+M</code>). Isolated virtual filesystem — host OS untouched.
              </div>
            </>
          )}
        </div>

        {entries.map((item) => (
          <TerminalEntryRow
            key={item.id}
            item={item}
            showDiagnosis={showDiagnosis}
            onRunSuggested={handleRunSuggested}
            onPrefill={setInputAndFocus}
            onOpenLesson={onOpenLesson}
            onToggleErrorMode={onToggleErrorMode}
          />
        ))}

        {/* Live syntax-highlighted input line */}
        <div className="term-input-row" dir="ltr">
          <span className="term-prompt-prefix">{renderAnsi(tab.prompt)}</span>
          <div className="term-input-wrap">
            <div className="term-input-mirror" aria-hidden="true">
              {effectiveAnalysis?.tokens.length ? (
                effectiveAnalysis.tokens.map((tok, i) => (
                  <span
                    key={i}
                    className={`tok-${tok.kind}`}
                    onMouseEnter={() => tok.kind === 'command' && handleTokenHover(tok.text)}
                    onMouseLeave={() => setHoverDoc(null)}
                    style={{
                      pointerEvents:
                        tok.kind === 'command' && terminalMode === 'learn' && assistantMode !== 'off'
                          ? 'auto'
                          : 'none',
                    }}
                  >
                    {tok.text}
                  </span>
                ))
              ) : (
                <span>{input}</span>
              )}
              {effectiveAnalysis?.ghost_completion && (
                <span className="tok-ghost">{effectiveAnalysis.ghost_completion}</span>
              )}
            </div>
            <input
              ref={inputRef}
              className="term-input-real"
              type="text"
              value={input}
              onChange={(e) => {
                const v = e.target.value;
                setInput(v);
                setCursor(e.target.selectionStart ?? v.length);
                if (!v) {
                  setAnalysis(null);
                  setShowCompletions(false);
                  setCompletionNavActive(false);
                }
              }}
              onClick={(e) => syncCursor(e.currentTarget)}
              onKeyUp={(e) => syncCursor(e.currentTarget)}
              onSelect={(e) => syncCursor(e.currentTarget)}
              onKeyDown={handleKeyDown}
              autoFocus={isFocused}
              spellCheck={false}
              autoComplete="off"
              autoCorrect="off"
              autoCapitalize="off"
              aria-label="Linux terminal command input"
            />
          </div>
        </div>
      </div>

      {hoverDoc && terminalMode === 'learn' && assistantMode !== 'off' && (
        <div className="term-hover-tooltip">
          <div className="mono" dir="ltr" style={{ color: 'var(--cyan)', fontWeight: 700 }}>{hoverDoc.syntax}</div>
          <div style={{ marginTop: 3, color: 'var(--text-secondary)' }}>
            {translateCommandSummary(hoverDoc.name, hoverDoc.summary)}
          </div>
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
                setInputAndFocus(rSearchMatch, rSearchMatch.length);
                setRSearchOpen(false);
              }
            }}
            placeholder="type to search history..."
          />
          <span style={{ color: 'var(--accent)' }}>{rSearchMatch}</span>
        </div>
      )}

      {effectiveShowCompletions && effectiveAnalysis && (
        <div className="completions-popup" role="listbox" aria-label="Command completions" onClick={(e) => e.stopPropagation()}>
          {completions.map((c, idx) => (
            <button
              key={`${c.kind}-${c.insert_text}-${idx}`}
              type="button"
              role="option"
              aria-selected={idx === safeSelectedIdx}
              className={`comp-row ${idx === safeSelectedIdx ? 'selected' : ''}`}
              onMouseEnter={() => setSelectedCompletionIdx(idx)}
              onClick={() => applyCompletion(c, effectiveAnalysis)}
            >
              <span className={`comp-kind kind-${c.kind}`}>{c.kind === 'history' ? 'hist' : c.kind === 'command' ? 'cmd' : c.kind === 'variable' ? 'env' : c.kind === 'service' ? 'svc' : c.kind === 'package' ? 'pkg' : c.kind}</span>
              <span className="comp-label mono">{c.label}</span>
              <span className="comp-detail">{c.detail}</span>
            </button>
          ))}
        </div>
      )}

      <AssistantBar
        terminalMode={terminalMode}
        mode={assistantMode}
        hint={effectiveAnalysis?.hint ?? null}
        onInsertFlag={handleInsertFlag}
        onUseExample={(cmd) => setInputAndFocus(cmd, cmd.length)}
      />
    </div>
  );
};
