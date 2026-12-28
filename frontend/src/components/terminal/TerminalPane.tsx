import React, { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  ArrowRight,
  BookOpen,
  CheckCircle2,
  CornerDownLeft,
  Search,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  ActiveLab,
  AssistantMode,
  CommandDoc,
  CompletionItem,
  CursorStyle,
  DistroProfile,
  ErrorDiagnosis,
  ErrorMode,
  HighlightedToken,
  InputAnalysis,
  TabSnapshot,
  TerminalMode,
  VerificationReport,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { renderAnsi } from '../../utils/ansi';
import { buildSuccessFeedback, computeGuidanceState } from '../../utils/guidedLearning';
import {
  MAX_HIGHLIGHT_LENGTH,
  splitTokensAtCursor,
  tokenizeShellInput,
  tokensMatchInput,
} from '../../utils/shellTokenizer';
import { RichText } from '../ui/RichText';
import { AssistantBar } from './AssistantBar';

export interface HistoryEntry {
  id: number;
  prompt: string;
  command: string;
  stdout: string;
  stderr: string;
  exitCode: number;
  diagnosis: ErrorDiagnosis | null;
  coachNote?: string | null;
}

interface Props {
  tab: TabSnapshot;
  distro: DistroProfile;
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
  errorMode: ErrorMode;
  cursorStyle?: CursorStyle;
  ghostOpacity?: number;
  activeLab?: ActiveLab | null;
  labCommandsRun?: string[];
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
const IPC_ANALYSIS_DEBOUNCE_MS = 70;
const EMPTY_LAB_COMMANDS: string[] = [];
const EMPTY_COMPLETIONS: CompletionItem[] = [];

function computeLongestCommonPrefix(items: string[]): string {
  if (items.length === 0) return '';
  let prefix = items[0];
  for (let i = 1; i < items.length; i += 1) {
    while (!items[i].startsWith(prefix) && prefix.length > 0) {
      prefix = prefix.slice(0, -1);
    }
    if (!prefix) break;
  }
  return prefix;
}

function hasNonEmptyPageSelection(): boolean {
  const sel = window.getSelection?.();
  return Boolean(sel && sel.type === 'Range' && sel.toString().length > 0);
}

interface EntryRowProps {
  item: HistoryEntry;
  hasActiveLab: boolean;
  showDiagnosis: boolean;
  onRunSuggested: (cmd: string) => void;
  onPrefill: (cmd: string) => void;
  onOpenLesson: (lessonId: string) => void;
  onToggleErrorMode: () => void;
}

const TerminalEntryRow = React.memo<EntryRowProps>(
  ({ item, hasActiveLab, showDiagnosis, onRunSuggested, onPrefill, onOpenLesson, onToggleErrorMode }) => {
    const { t, isRtl } = useI18n();
    const [expanded, setExpanded] = useState(false);

    const parsedPrompt = useMemo(() => renderAnsi(item.prompt), [item.prompt]);

    const { isLarge, lineCount, renderedStdout } = useMemo(() => {
      if (!item.stdout) {
        return { isLarge: false, lineCount: 0, renderedStdout: null as React.ReactNode[] | null };
      }
      const needsLineCheck = item.stdout.length > LARGE_OUTPUT_CHAR_LIMIT;
      let count = 0;
      let large = needsLineCheck;
      let displayed = item.stdout;

      if (!expanded) {
        const lines = item.stdout.split('\n');
        count = lines.length;
        large = needsLineCheck || count > LARGE_OUTPUT_LINE_LIMIT;
        if (large) {
          const hidden = Math.max(0, count - LARGE_OUTPUT_EDGE_LINES * 2);
          displayed = `${lines.slice(0, LARGE_OUTPUT_EDGE_LINES).join('\n')}\n… (${hidden} lines hidden for smooth rendering) …\n${lines.slice(-LARGE_OUTPUT_EDGE_LINES).join('\n')}`;
        }
      } else if (needsLineCheck) {
        count = item.stdout.split('\n').length;
      }

      return {
        isLarge: large,
        lineCount: count,
        renderedStdout: renderAnsi(displayed),
      };
    }, [item.stdout, expanded]);

    const parsedStderr = useMemo(
      () => (item.stderr ? renderAnsi(item.stderr) : null),
      [item.stderr],
    );

    const effectiveCoachNote = useMemo(() => {
      if (!showDiagnosis || item.exitCode !== 0) return null;
      return item.coachNote ?? (hasActiveLab ? buildSuccessFeedback(item.command, item.exitCode) : null);
    }, [showDiagnosis, item.exitCode, item.coachNote, hasActiveLab, item.command]);

    return (
      <div className="term-entry">
        <div className="term-cmd-line" dir="ltr">
          <span className="term-prompt-prefix">{parsedPrompt}</span>
          <span>{item.command}</span>
        </div>
        {renderedStdout && (
          <div className="term-output" dir="ltr">
            {renderedStdout}
            {isLarge && (
              <button
                type="button"
                className="diag-fix-btn"
                style={{ marginTop: 6, display: 'inline-block' }}
                onClick={(e) => {
                  e.stopPropagation();
                  setExpanded((prev) => !prev);
                }}
              >
                {expanded ? 'Collapse large output' : `Show all ${lineCount} lines`}
              </button>
            )}
          </div>
        )}
        {parsedStderr && <div className="term-stderr" dir="ltr">{parsedStderr}</div>}
        {effectiveCoachNote && (
          <div className="term-success-ribbon" dir={isRtl ? 'rtl' : 'ltr'} style={{ padding: '6px 10px', marginTop: 6 }}>
            <div className="term-success-ribbon-main" style={{ alignItems: 'center' }}>
              <CheckCircle2 size={13} style={{ color: 'var(--accent)', flexShrink: 0 }} />
              <span style={{ fontSize: 11.5, color: 'var(--text-secondary)' }}>
                <RichText text={effectiveCoachNote} />
              </span>
            </div>
          </div>
        )}
        {item.diagnosis && showDiagnosis && (
          <div
            className="term-diagnosis"
            dir={isRtl ? 'rtl' : 'ltr'}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="diag-head-row">
              <div className="diag-head">
                <AlertTriangle size={13} />
                <span>{t('err.title')}: <RichText text={item.diagnosis.headline} /></span>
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
                <span style={{ color: 'var(--text-secondary)' }}>
                  <RichText text={item.diagnosis.root_cause} />
                </span>
              </div>
            )}
            <div className="diag-block">
              <span className="diag-label">{t('err.fix')}: </span>
              <span style={{ color: 'var(--text-primary)' }}>
                <RichText text={item.diagnosis.suggestion} />
              </span>
            </div>
            <div className="diag-actions-row">
              {item.diagnosis.suggested_command && (
                <button
                  type="button"
                  className="diag-fix-btn"
                  dir="ltr"
                  onClick={() => onRunSuggested(item.diagnosis!.suggested_command!)}
                >
                  <CornerDownLeft size={10} />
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
                  <BookOpen size={11} style={{ color: 'var(--cyan)' }} />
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

interface OutputListProps {
  distro: DistroProfile;
  terminalMode: TerminalMode;
  hasActiveLab: boolean;
  showDiagnosis: boolean;
  entries: HistoryEntry[];
  onRunSuggested: (cmd: string) => void;
  onPrefill: (cmd: string) => void;
  onOpenLesson: (lessonId: string) => void;
  onToggleErrorMode: () => void;
}

/**
 * Scrollback history list strictly isolated from live keystroke state so typing
 * never re-renders existing terminal output rows.
 */
const TerminalOutputList = React.memo<OutputListProps>(
  ({
    distro,
    terminalMode,
    hasActiveLab,
    showDiagnosis,
    entries,
    onRunSuggested,
    onPrefill,
    onOpenLesson,
    onToggleErrorMode,
  }) => {
    const { t } = useI18n();
    return (
      <>
        {!hasActiveLab && (
          <div className={`term-banner ${terminalMode === 'pro' ? 'pro-minimal' : ''}`}>
            {terminalMode === 'pro' ? (
              <>
                <div style={{ opacity: 0.78 }}>{distro.motd.trim()}</div>
                <div style={{ marginTop: 2, fontSize: 10.5, color: 'var(--text-muted)' }}>
                  {t('term.proBanner')}
                </div>
              </>
            ) : (
              <>
                <div>
                  <strong>{distro.name} {distro.version}</strong> — {distro.codename}{' '}
                  <span style={{ color: 'var(--text-muted)' }}>(Simulated Linux Environment)</span>
                </div>
                <div style={{ opacity: 0.85 }}>{distro.motd.trim()}</div>
                <div style={{ marginTop: 4, fontSize: 11.5, color: 'var(--text-muted)' }}>
                  Try <code className="inline-code">help</code>, <code className="inline-code">ls -la</code>, or press <kbd className="ui-kbd">Tab</kbd> for smart autocomplete. Isolated virtual filesystem — host OS untouched.
                </div>
              </>
            )}
          </div>
        )}

        {entries.map((item) => (
          <TerminalEntryRow
            key={item.id}
            item={item}
            hasActiveLab={hasActiveLab}
            showDiagnosis={showDiagnosis}
            onRunSuggested={onRunSuggested}
            onPrefill={onPrefill}
            onOpenLesson={onOpenLesson}
            onToggleErrorMode={onToggleErrorMode}
          />
        ))}
      </>
    );
  },
);

TerminalOutputList.displayName = 'TerminalOutputList';

interface AnalysisState {
  line: string;
  cursor: number;
  data: InputAnalysis;
}

interface InputControllerHandle {
  focus: () => void;
  setInputAndFocus: (nextVal: string, nextCursor?: number) => void;
  submitCommand: (cmdToRun?: string) => Promise<void>;
  isSearchOpen: () => boolean;
}

interface InputAreaProps {
  tab: TabSnapshot;
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
  cursorStyle: CursorStyle;
  ghostOpacity: number;
  activeLab: ActiveLab | null;
  labCommandsRun: string[];
  isFocused: boolean;
  onExecute: (command: string) => Promise<{ verification: VerificationReport | null } | void>;
  onClearLocal: () => void;
  prefillCommand?: string | null;
  onConsumePrefill?: () => void;
  inputFocusedRef: React.MutableRefObject<boolean>;
  controllerRef: React.MutableRefObject<InputControllerHandle>;
  onOverlayStateChange: (state: {
    hoverDoc: CommandDoc | null;
    rSearchOpen: boolean;
    completions: CompletionItem[];
    analysis: InputAnalysis | null;
    selectedIdx: number;
    showCompletions: boolean;
  }) => void;
  onAssistantUpdate: (state: {
    hint: InputAnalysis['hint'];
    guidance: ReturnType<typeof computeGuidanceState>;
  }) => void;
}

function renderTokens(
  tokens: HighlightedToken[],
  enableHover: boolean,
  onHover: (cmd: string) => void,
  onLeave: () => void,
  keyPrefix: string,
): React.ReactNode[] {
  return tokens.map((tok, i) => {
    const hoverable = enableHover && tok.kind === 'command';
    if (!hoverable) {
      return (
        <span key={`${keyPrefix}-${i}`} className={`tok-${tok.kind}`}>
          {tok.text}
        </span>
      );
    }
    return (
      <span
        key={`${keyPrefix}-${i}`}
        className={`tok-${tok.kind}`}
        onMouseEnter={() => onHover(tok.text)}
        onMouseLeave={onLeave}
        style={{ pointerEvents: 'auto' }}
      >
        {tok.text}
      </span>
    );
  });
}

export const TerminalPane: React.FC<Props> = ({
  tab,
  distro,
  terminalMode,
  assistantMode,
  errorMode,
  cursorStyle = 'bar',
  ghostOpacity = 0.42,
  activeLab = null,
  labCommandsRun = EMPTY_LAB_COMMANDS,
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
  const { translateCommandSummary } = useI18n();
  const scrollRef = useRef<HTMLDivElement>(null);
  const inputFocusedRef = useRef(true);

  const controllerRef = useRef<InputControllerHandle>({
    focus: () => {},
    setInputAndFocus: () => {},
    submitCommand: async () => {},
    isSearchOpen: () => false,
  });

  const [assistantSnapshot, setAssistantSnapshot] = useState<{
    hint: InputAnalysis['hint'];
    guidance: ReturnType<typeof computeGuidanceState>;
  }>({
    hint: null,
    guidance: computeGuidanceState({
      activeLab,
      labCommandsRun,
      input: '',
      terminalMode,
      assistantMode,
    }),
  });

  const [overlayState, setOverlayState] = useState<{
    hoverDoc: CommandDoc | null;
    rSearchOpen: boolean;
    completions: CompletionItem[];
    analysis: InputAnalysis | null;
    selectedIdx: number;
    showCompletions: boolean;
  }>({
    hoverDoc: null,
    rSearchOpen: false,
    completions: [],
    analysis: null,
    selectedIdx: 0,
    showCompletions: false,
  });

  // Scroll to bottom when new output arrives, prompt changes, or lab switches
  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    el.scrollTop = el.scrollHeight;
  }, [entries.length, tab.prompt, activeLab?.item_id]);

  // Keep ResizeObserver mounted once so typing/focus never re-subscribes observers
  useEffect(() => {
    const el = scrollRef.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => {
      if (inputFocusedRef.current || el.scrollHeight - el.scrollTop - el.clientHeight < 180) {
        el.scrollTop = el.scrollHeight;
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const handleRunSuggested = useCallback((cmd: string) => {
    void controllerRef.current.submitCommand(cmd);
  }, []);

  const handlePrefill = useCallback((cmd: string) => {
    controllerRef.current.setInputAndFocus(cmd, cmd.length);
  }, []);

  const handleInsertFlag = useCallback((flag: string) => {
    // Delegated through ref inside TerminalInputArea for stable memoized AssistantBar
    insertFlagRef.current(flag);
  }, []);

  const insertFlagRef = useRef<(flag: string) => void>(() => {});
  const applyCompletionRef = useRef<(item: CompletionItem, cur: InputAnalysis | null) => void>(() => {});
  const closeSearchRef = useRef<() => void>(() => {});
  const setSelectedIdxRef = useRef<(idx: number) => void>(() => {});

  const handleAssistantUpdate = useCallback(
    (next: {
      hint: InputAnalysis['hint'];
      guidance: ReturnType<typeof computeGuidanceState>;
    }) => {
      setAssistantSnapshot((prev) => {
        if (
          prev.hint === next.hint &&
          prev.guidance.targetCommand === next.guidance.targetCommand &&
          prev.guidance.stepIndex === next.guidance.stepIndex &&
          prev.guidance.ghostSuffix === next.guidance.ghostSuffix &&
          prev.guidance.syntaxSkeleton === next.guidance.syntaxSkeleton &&
          prev.guidance.mismatchFeedback?.message === next.guidance.mismatchFeedback?.message &&
          prev.guidance.conceptGuide?.command === next.guidance.conceptGuide?.command &&
          prev.guidance.conceptGuide?.whyUseIt === next.guidance.conceptGuide?.whyUseIt &&
          prev.guidance.conceptGuide?.tokens.length === next.guidance.conceptGuide?.tokens.length
        ) {
          return prev;
        }
        return next;
      });
    },
    [],
  );

  const handleOverlayStateChange = useCallback(
    (next: {
      hoverDoc: CommandDoc | null;
      rSearchOpen: boolean;
      completions: CompletionItem[];
      analysis: InputAnalysis | null;
      selectedIdx: number;
      showCompletions: boolean;
    }) => {
      setOverlayState((prev) => {
        if (
          prev.hoverDoc === next.hoverDoc &&
          prev.rSearchOpen === next.rSearchOpen &&
          prev.completions === next.completions &&
          prev.analysis === next.analysis &&
          prev.selectedIdx === next.selectedIdx &&
          prev.showCompletions === next.showCompletions
        ) {
          return prev;
        }
        return next;
      });
    },
    [],
  );

  const showDiagnosis =
    terminalMode === 'learn' && errorMode === 'educational' && assistantMode !== 'off';

  const paneStyle = useMemo(
    () => ({ '--ghost-opacity': String(ghostOpacity) } as React.CSSProperties),
    [ghostOpacity],
  );

  const [rSearchQuery, setRSearchQuery] = useState('');
  const rSearchMatch = useMemo(() => {
    if (!rSearchQuery) return '';
    const q = rSearchQuery.toLowerCase();
    for (let i = tab.history.length - 1; i >= 0; i -= 1) {
      if (tab.history[i].toLowerCase().includes(q)) return tab.history[i];
    }
    return '';
  }, [rSearchQuery, tab.history]);

  return (
    <div
      className={`term-pane ${isSplit && isFocused ? 'pane-focused' : ''}`}
      style={paneStyle}
      onMouseDown={onFocus}
      onClick={() => {
        if (controllerRef.current.isSearchOpen()) return;
        if (hasNonEmptyPageSelection()) return;
        controllerRef.current.focus();
      }}
    >
      <div className="term-scroll" ref={scrollRef} dir="ltr">
        <TerminalOutputList
          distro={distro}
          terminalMode={terminalMode}
          hasActiveLab={Boolean(activeLab)}
          showDiagnosis={showDiagnosis}
          entries={entries}
          onRunSuggested={handleRunSuggested}
          onPrefill={handlePrefill}
          onOpenLesson={onOpenLesson}
          onToggleErrorMode={onToggleErrorMode}
        />

        <TerminalInputArea
          tab={tab}
          terminalMode={terminalMode}
          assistantMode={assistantMode}
          cursorStyle={cursorStyle}
          ghostOpacity={ghostOpacity}
          activeLab={activeLab}
          labCommandsRun={labCommandsRun}
          isFocused={isFocused}
          onExecute={onExecute}
          onClearLocal={onClearLocal}
          prefillCommand={prefillCommand}
          onConsumePrefill={onConsumePrefill}
          inputFocusedRef={inputFocusedRef}
          controllerRef={controllerRef}
          insertFlagRef={insertFlagRef}
          applyCompletionRef={applyCompletionRef}
          closeSearchRef={closeSearchRef}
          setSelectedIdxRef={setSelectedIdxRef}
          onOverlayStateChange={handleOverlayStateChange}
          onAssistantUpdate={handleAssistantUpdate}
          onResetSearchQuery={() => setRSearchQuery('')}
        />
      </div>

      {overlayState.hoverDoc && terminalMode === 'learn' && assistantMode !== 'off' && (
        <div className="term-hover-tooltip">
          <div className="mono" dir="ltr" style={{ color: 'var(--cyan)', fontWeight: 700 }}>
            {overlayState.hoverDoc.syntax}
          </div>
          <div style={{ marginTop: 3, color: 'var(--text-secondary)' }}>
            {translateCommandSummary(overlayState.hoverDoc.name, overlayState.hoverDoc.summary)}
          </div>
        </div>
      )}

      {overlayState.rSearchOpen && (
        <div className="rsearch-bar" onClick={(e) => e.stopPropagation()}>
          <Search size={13} style={{ color: 'var(--accent)' }} />
          <span>(reverse-i-search):</span>
          <input
            autoFocus
            value={rSearchQuery}
            onChange={(e) => setRSearchQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                e.preventDefault();
                e.stopPropagation();
                closeSearchRef.current();
                controllerRef.current.focus();
              } else if (e.key === 'Enter') {
                e.preventDefault();
                e.stopPropagation();
                controllerRef.current.setInputAndFocus(rSearchMatch, rSearchMatch.length);
                closeSearchRef.current();
              }
            }}
            placeholder="type to search history..."
          />
          <span style={{ color: 'var(--accent)' }}>{rSearchMatch}</span>
        </div>
      )}

      {overlayState.showCompletions && overlayState.analysis && overlayState.completions.length > 0 && (
        <div
          className="completions-popup"
          role="listbox"
          aria-label="Command completions"
          onClick={(e) => e.stopPropagation()}
        >
          {overlayState.completions.map((c, idx) => (
            <button
              key={`${c.kind}-${c.insert_text}-${idx}`}
              type="button"
              role="option"
              aria-selected={idx === overlayState.selectedIdx}
              className={`comp-row ${idx === overlayState.selectedIdx ? 'selected' : ''}`}
              onMouseEnter={() => setSelectedIdxRef.current(idx)}
              onClick={() => applyCompletionRef.current(c, overlayState.analysis)}
            >
              <span className={`comp-kind kind-${c.kind}`}>
                {c.kind === 'history'
                  ? 'hist'
                  : c.kind === 'command'
                    ? 'cmd'
                    : c.kind === 'variable'
                      ? 'env'
                      : c.kind === 'service'
                        ? 'svc'
                        : c.kind === 'package'
                          ? 'pkg'
                          : c.kind}
              </span>
              <span className="comp-label mono">{c.label}</span>
              <span className="comp-detail">{c.detail}</span>
            </button>
          ))}
        </div>
      )}

      <AssistantBar
        terminalMode={terminalMode}
        mode={assistantMode}
        hint={assistantSnapshot.hint}
        guidance={assistantSnapshot.guidance}
        onInsertFlag={handleInsertFlag}
        onUseExample={handlePrefill}
      />
    </div>
  );
};

interface InternalInputAreaProps extends InputAreaProps {
  insertFlagRef: React.MutableRefObject<(flag: string) => void>;
  applyCompletionRef: React.MutableRefObject<(item: CompletionItem, cur: InputAnalysis | null) => void>;
  closeSearchRef: React.MutableRefObject<() => void>;
  setSelectedIdxRef: React.MutableRefObject<(idx: number) => void>;
  onResetSearchQuery: () => void;
}

const TerminalInputArea: React.FC<InternalInputAreaProps> = ({
  tab,
  terminalMode,
  assistantMode,
  cursorStyle,
  ghostOpacity,
  activeLab,
  labCommandsRun,
  isFocused,
  onExecute,
  onClearLocal,
  prefillCommand,
  onConsumePrefill,
  inputFocusedRef,
  controllerRef,
  insertFlagRef,
  applyCompletionRef,
  closeSearchRef,
  setSelectedIdxRef,
  onOverlayStateChange,
  onAssistantUpdate,
  onResetSearchQuery,
}) => {
  const [input, setInput] = useState('');
  const [customCursor, setCustomCursor] = useState(0);
  const [hasSelection, setHasSelection] = useState(false);
  const [analysisState, setAnalysisState] = useState<AnalysisState | null>(null);
  const [showCompletions, setShowCompletions] = useState(false);
  const [selectedCompletionIdx, setSelectedCompletionIdx] = useState(0);
  const [completionNavActive, setCompletionNavActive] = useState(false);
  const [histIdx, setHistIdx] = useState(-1);
  const [rSearchOpen, setRSearchOpen] = useState(false);
  const [hoverDoc, setHoverDoc] = useState<CommandDoc | null>(null);
  const [busy, setBusy] = useState(false);
  const [inputFocused, setInputFocused] = useState(true);

  const inputRef = useRef<HTMLInputElement>(null);
  const mirrorRef = useRef<HTMLDivElement>(null);
  const cursorRef = useRef(0);
  const pendingSelectionRef = useRef<number | null>(null);
  const analysisReqIdRef = useRef(0);
  const typingTimerRef = useRef<number | null>(null);

  const useCustomCursor = cursorStyle === 'block' || cursorStyle === 'underline';
  const parsedPrompt = useMemo(() => renderAnsi(tab.prompt), [tab.prompt]);

  const syncMirrorScroll = useCallback(() => {
    const inp = inputRef.current;
    const mir = mirrorRef.current;
    if (inp && mir && mir.scrollLeft !== inp.scrollLeft) {
      mir.scrollLeft = inp.scrollLeft;
    }
  }, []);

  const flashTypingNoBlink = useCallback(() => {
    if (!useCustomCursor) return;
    const mir = mirrorRef.current;
    if (!mir) return;
    mir.classList.add('is-typing');
    if (typingTimerRef.current !== null) {
      window.clearTimeout(typingTimerRef.current);
    }
    typingTimerRef.current = window.setTimeout(() => {
      mirrorRef.current?.classList.remove('is-typing');
      typingTimerRef.current = null;
    }, 450);
  }, [useCustomCursor]);

  useEffect(() => {
    return () => {
      if (typingTimerRef.current !== null) {
        window.clearTimeout(typingTimerRef.current);
      }
    };
  }, []);

  // Apply programmatic cursor positions synchronously before browser paint (eliminates setTimeout races)
  useLayoutEffect(() => {
    const inp = inputRef.current;
    if (!inp) return;
    if (pendingSelectionRef.current !== null) {
      const pos = Math.max(0, Math.min(inp.value.length, pendingSelectionRef.current));
      pendingSelectionRef.current = null;
      if (document.activeElement !== inp && isFocused) {
        inp.focus();
      }
      inp.setSelectionRange(pos, pos);
      cursorRef.current = pos;
      if (useCustomCursor) {
        setCustomCursor((prev) => (prev === pos ? prev : pos));
        setHasSelection(false);
      }
    }
    syncMirrorScroll();
  }, [input, isFocused, useCustomCursor, syncMirrorScroll]);

  // Handle prefill commands from Command Library / Academy / Docs
  const [lastPrefill, setLastPrefill] = useState<string | null>(null);
  if (prefillCommand && prefillCommand !== lastPrefill) {
    setLastPrefill(prefillCommand);
    setInput(prefillCommand);
    if (useCustomCursor) {
      setCustomCursor(prefillCommand.length);
      setHasSelection(false);
    }
  } else if (!prefillCommand && lastPrefill !== null) {
    setLastPrefill(null);
  }

  useEffect(() => {
    if (prefillCommand) {
      const pos = prefillCommand.length;
      cursorRef.current = pos;
      const el = inputRef.current;
      if (el) {
        if (isFocused) el.focus();
        el.setSelectionRange(pos, pos);
      }
      syncMirrorScroll();
      if (isFocused) {
        onConsumePrefill?.();
      }
    }
  }, [prefillCommand, isFocused, onConsumePrefill, syncMirrorScroll]);

  // Background IPC analysis — debounced & sequence-guarded so keystrokes NEVER wait for Rust IPC
  useEffect(() => {
    if (!input.trim() || input.length > MAX_HIGHLIGHT_LENGTH) {
      return;
    }
    const reqId = ++analysisReqIdRef.current;
    const reqLine = input;
    const reqCursor = cursorRef.current;
    const timer = window.setTimeout(() => {
      api
        .analyzeInput(tab.id, reqLine, reqCursor)
        .then((res) => {
          if (reqId !== analysisReqIdRef.current) return;
          setAnalysisState({ line: reqLine, cursor: reqCursor, data: res });
          setSelectedCompletionIdx(0);
          setCompletionNavActive(false);
        })
        .catch(() => {
          if (reqId !== analysisReqIdRef.current) return;
          setAnalysisState(null);
        });
    }, IPC_ANALYSIS_DEBOUNCE_MS);
    return () => window.clearTimeout(timer);
  }, [input, tab.id, assistantMode, terminalMode, showCompletions]);

  const setInputAndFocus = useCallback(
    (nextVal: string, nextCursor?: number) => {
      const pos = nextCursor ?? nextVal.length;
      cursorRef.current = pos;
      pendingSelectionRef.current = pos;
      setInput(nextVal);
      if (useCustomCursor) {
        setCustomCursor((prev) => (prev === pos ? prev : pos));
        setHasSelection(false);
      }
      setShowCompletions(false);
      setCompletionNavActive(false);
      if (!nextVal) {
        analysisReqIdRef.current += 1;
        setAnalysisState(null);
      }
      const el = inputRef.current;
      if (el) {
        el.focus();
      }
    },
    [useCustomCursor],
  );

  const submitCommand = useCallback(
    async (cmdToRun?: string) => {
      const cmd = (cmdToRun ?? input).trimEnd();
      analysisReqIdRef.current += 1;
      cursorRef.current = 0;
      pendingSelectionRef.current = 0;
      setInput('');
      if (useCustomCursor) {
        setCustomCursor(0);
        setHasSelection(false);
      }
      setHistIdx(-1);
      setShowCompletions(false);
      setCompletionNavActive(false);
      setAnalysisState(null);
      setHoverDoc(null);
      if (!cmd.trim()) return;
      setBusy(true);
      try {
        await onExecute(cmd);
      } finally {
        setBusy(false);
        inputRef.current?.focus();
      }
    },
    [input, onExecute, useCustomCursor],
  );

  // Instant 0ms synchronous tokens guaranteed to match `input` character-for-character
  const instantTokens = useMemo(() => tokenizeShellInput(input), [input]);

  // Only adopt backend tokens if they match the exact current `input`
  const freshAnalysis =
    input && analysisState && analysisState.line === input ? analysisState.data : null;

  const displayTokens = useMemo(() => {
    if (freshAnalysis && tokensMatchInput(freshAnalysis.tokens, input)) {
      return freshAnalysis.tokens;
    }
    return instantTokens;
  }, [freshAnalysis, input, instantTokens]);

  const completions = freshAnalysis?.completions ?? EMPTY_COMPLETIONS;
  const effectiveShowCompletions = Boolean(input && showCompletions && completions.length > 0);
  const safeSelectedIdx =
    completions.length > 0 ? Math.min(selectedCompletionIdx, completions.length - 1) : 0;

  const guidance = useMemo(
    () =>
      computeGuidanceState({
        activeLab,
        labCommandsRun,
        input,
        terminalMode,
        assistantMode,
      }),
    [activeLab, labCommandsRun, input, terminalMode, assistantMode],
  );

  const activeGhostText =
    input.length <= MAX_HIGHLIGHT_LENGTH
      ? guidance.ghostSuffix ?? freshAnalysis?.ghost_completion ?? null
      : null;
  const isGuidedGhost = Boolean(guidance.ghostSuffix && guidance.isGuidedGhost);

  // Push non-keystroke companion updates to memoized AssistantBar & overlays
  useEffect(() => {
    onAssistantUpdate({
      hint: freshAnalysis?.hint ?? null,
      guidance,
    });
  }, [freshAnalysis?.hint, guidance, onAssistantUpdate]);

  useEffect(() => {
    onOverlayStateChange({
      hoverDoc,
      rSearchOpen,
      completions,
      analysis: freshAnalysis,
      selectedIdx: safeSelectedIdx,
      showCompletions: effectiveShowCompletions,
    });
  }, [
    hoverDoc,
    rSearchOpen,
    completions,
    freshAnalysis,
    safeSelectedIdx,
    effectiveShowCompletions,
    onOverlayStateChange,
  ]);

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

  const triggerAutocomplete = async (forceOpen: boolean) => {
    if (input.length > MAX_HIGHLIGHT_LENGTH) return;
    const liveCursor = inputRef.current?.selectionStart ?? cursorRef.current;
    let cur =
      analysisState && analysisState.line === input && analysisState.cursor === liveCursor
        ? analysisState.data
        : null;
    if (!cur) {
      const reqId = ++analysisReqIdRef.current;
      try {
        cur = await api.analyzeInput(tab.id, input, liveCursor);
        if (reqId !== analysisReqIdRef.current) return;
        setAnalysisState({ line: input, cursor: liveCursor, data: cur });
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

  const syncCursor = (el: HTMLInputElement) => {
    const start = el.selectionStart ?? el.value.length;
    const end = el.selectionEnd ?? start;
    cursorRef.current = start;
    syncMirrorScroll();
    if (useCustomCursor) {
      const nextHasSel = end !== start;
      setHasSelection((prev) => (prev === nextHasSel ? prev : nextHasSel));
      setCustomCursor((prev) => (prev === start ? prev : start));
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === ' ' && e.ctrlKey) {
      e.preventDefault();
      void triggerAutocomplete(true);
      return;
    }
    if (e.key === 'Escape' && effectiveShowCompletions) {
      e.preventDefault();
      e.stopPropagation();
      setShowCompletions(false);
      setCompletionNavActive(false);
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      if (effectiveShowCompletions && completionNavActive && completions[safeSelectedIdx]) {
        applyCompletion(completions[safeSelectedIdx], freshAnalysis);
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
      const el = e.currentTarget;
      const inputHasSelection =
        el.selectionStart !== null && el.selectionEnd !== null && el.selectionStart !== el.selectionEnd;
      if (inputHasSelection || hasNonEmptyPageSelection()) {
        // Allow native clipboard copy when user has selected text
        return;
      }
      e.preventDefault();
      analysisReqIdRef.current += 1;
      setInput('');
      cursorRef.current = 0;
      pendingSelectionRef.current = 0;
      if (useCustomCursor) {
        setCustomCursor(0);
        setHasSelection(false);
      }
      setHistIdx(-1);
      setShowCompletions(false);
      setCompletionNavActive(false);
      setAnalysisState(null);
      return;
    }
    if (e.key === 'r' && e.ctrlKey) {
      e.preventDefault();
      setRSearchOpen((o) => !o);
      onResetSearchQuery();
      return;
    }
    if (e.key === 'Tab') {
      e.preventDefault();
      if (
        terminalMode === 'learn' &&
        (assistantMode === 'guided' || assistantMode === 'subtle') &&
        guidance.tabAcceptValue &&
        !effectiveShowCompletions
      ) {
        setInputAndFocus(guidance.tabAcceptValue, guidance.tabAcceptValue.length);
        return;
      }
      void triggerAutocomplete(false);
      return;
    }
    if (
      e.key === 'ArrowRight' &&
      activeGhostText &&
      e.currentTarget.selectionStart === input.length &&
      e.currentTarget.selectionEnd === input.length
    ) {
      e.preventDefault();
      const next = input + activeGhostText;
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
      cursorRef.current = h.length;
      pendingSelectionRef.current = h.length;
      setInput(h);
      if (useCustomCursor) {
        setCustomCursor(h.length);
        setHasSelection(false);
      }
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
        cursorRef.current = 0;
        pendingSelectionRef.current = 0;
        setInput('');
        if (useCustomCursor) {
          setCustomCursor(0);
          setHasSelection(false);
        }
      } else {
        const nextIdx = histIdx + 1;
        const h = tab.history[nextIdx] || '';
        setHistIdx(nextIdx);
        cursorRef.current = h.length;
        pendingSelectionRef.current = h.length;
        setInput(h);
        if (useCustomCursor) {
          setCustomCursor(h.length);
          setHasSelection(false);
        }
      }
    }
  };

  const handleTokenHover = useCallback(
    (cmdText: string) => {
      if (terminalMode === 'pro' || assistantMode === 'off') return;
      api
        .getCommandHover(cmdText)
        .then((doc) => setHoverDoc(doc))
        .catch(() => setHoverDoc(null));
    },
    [terminalMode, assistantMode],
  );

  const handleTokenLeave = useCallback(() => {
    setHoverDoc(null);
  }, []);

  // Wire stable imperative handle refs for parent without forcing re-renders
  useEffect(() => {
    controllerRef.current = {
      focus: () => inputRef.current?.focus(),
      setInputAndFocus,
      submitCommand,
      isSearchOpen: () => rSearchOpen,
    };
    insertFlagRef.current = handleInsertFlag;
    applyCompletionRef.current = applyCompletion;
    closeSearchRef.current = () => setRSearchOpen(false);
    setSelectedIdxRef.current = (idx: number) => setSelectedCompletionIdx(idx);
  });

  const enableHover = terminalMode === 'learn' && assistantMode !== 'off';
  const showCustomCaret = useCustomCursor && inputFocused && !hasSelection;
  const caretPos = Math.max(0, Math.min(input.length, customCursor));

  const customCaretContent = useMemo(() => {
    if (!showCustomCaret) return null;
    if (caretPos < input.length) {
      const split = splitTokensAtCursor(displayTokens, caretPos);
      const caretCls =
        cursorStyle === 'block' ? 'term-caret-block' : 'term-caret-underline';
      const atCls = split.atKind ? `tok-${split.atKind}` : undefined;
      return (
        <>
          {renderTokens(split.before, enableHover, handleTokenHover, handleTokenLeave, 'cb')}
          <span className={atCls ? `${atCls} ${caretCls}` : caretCls}>
            {split.atChar ?? ' '}
          </span>
          {renderTokens(split.after, enableHover, handleTokenHover, handleTokenLeave, 'ca')}
          {activeGhostText && (
            <span className={isGuidedGhost ? 'tok-ghost-guided' : 'tok-ghost'}>
              {activeGhostText}
            </span>
          )}
        </>
      );
    }
    const ghostFirst = activeGhostText ? activeGhostText[0] : ' ';
    const ghostRest = activeGhostText ? activeGhostText.slice(1) : '';
    const caretCls =
      cursorStyle === 'block'
        ? 'term-caret-block term-caret-eol'
        : 'term-caret-underline term-caret-eol';
    return (
      <>
        {renderTokens(displayTokens, enableHover, handleTokenHover, handleTokenLeave, 'ce')}
        <span
          className={caretCls}
          style={activeGhostText ? { opacity: Math.max(0.65, ghostOpacity) } : undefined}
        >
          {ghostFirst}
        </span>
        {ghostRest && (
          <span className={isGuidedGhost ? 'tok-ghost-guided' : 'tok-ghost'}>
            {ghostRest}
          </span>
        )}
      </>
    );
  }, [
    showCustomCaret,
    caretPos,
    input.length,
    displayTokens,
    cursorStyle,
    enableHover,
    handleTokenHover,
    handleTokenLeave,
    activeGhostText,
    isGuidedGhost,
    ghostOpacity,
  ]);

  return (
    <>
      <div className="term-input-row" dir="ltr">
        <span className="term-prompt-prefix">{parsedPrompt}</span>
        <div className="term-input-wrap">
          <div ref={mirrorRef} className="term-input-mirror" aria-hidden="true">
            {showCustomCaret ? (
              customCaretContent
            ) : (
              <>
                {renderTokens(displayTokens, enableHover, handleTokenHover, handleTokenLeave, 't')}
                {activeGhostText && (
                  <span className={isGuidedGhost ? 'tok-ghost-guided' : 'tok-ghost'}>
                    {activeGhostText}
                  </span>
                )}
              </>
            )}
            {isGuidedGhost && activeGhostText && (
              <span className="ghost-tab-hint">Tab</span>
            )}
          </div>
          <input
            ref={inputRef}
            className={`term-input-real ${useCustomCursor ? 'cursor-custom' : ''}`}
            type="text"
            value={input}
            onFocus={() => {
              inputFocusedRef.current = true;
              setInputFocused(true);
            }}
            onBlur={() => {
              inputFocusedRef.current = false;
              setInputFocused(false);
            }}
            onChange={(e) => {
              const v = e.target.value;
              const pos = e.target.selectionStart ?? v.length;
              cursorRef.current = pos;
              setInput(v);
              flashTypingNoBlink();
              syncMirrorScroll();
              if (useCustomCursor) {
                const end = e.target.selectionEnd ?? pos;
                const nextHasSel = end !== pos;
                setCustomCursor((prev) => (prev === pos ? prev : pos));
                setHasSelection((prev) => (prev === nextHasSel ? prev : nextHasSel));
              }
              if (!v) {
                analysisReqIdRef.current += 1;
                setAnalysisState(null);
                setShowCompletions(false);
                setCompletionNavActive(false);
              }
            }}
            onScroll={syncMirrorScroll}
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

      {guidance.mismatchFeedback && (
        <div className="term-mismatch-bar" onClick={(e) => e.stopPropagation()}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 7 }}>
            <ArrowRight size={13} style={{ color: 'var(--amber)', flexShrink: 0 }} />
            <RichText text={guidance.mismatchFeedback.message} />
          </div>
          {guidance.tabAcceptValue && (
            <button
              type="button"
              className="ui-btn ui-btn-subtle ui-btn-xs"
              onClick={() => setInputAndFocus(guidance.tabAcceptValue!, guidance.tabAcceptValue!.length)}
            >
              Fill with Tab
            </button>
          )}
        </div>
      )}
    </>
  );
};
