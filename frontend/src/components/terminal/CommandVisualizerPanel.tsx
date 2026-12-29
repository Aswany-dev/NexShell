import React, { useEffect, useMemo, useState } from 'react';
import {
  AlertCircle,
  ArrowRight,
  ChevronLeft,
  ChevronRight,
  Cpu,
  FileInput,
  FileOutput,
  Pause,
  Play,
  RotateCcw,
  SkipForward,
  Terminal,
  Workflow,
  X,
} from 'lucide-react';
import type {
  CommandExecutionTrace,
  PipelineStageTrace,
  PipelineTrace,
  SimProcess,
} from '../../api/types';
import { useI18n } from '../../i18n/context';

interface Props {
  traces: CommandExecutionTrace[];
  onRunExample: (cmd: string) => void;
  onClose: () => void;
  reducedMotion: boolean;
}

interface FlatStage {
  pipeline: PipelineTrace;
  stage: PipelineStageTrace;
  flatIndex: number;
  isFirstInPipeline: boolean;
  isLastInPipeline: boolean;
}

const EXAMPLE_PIPELINES = [
  'cat /etc/os-release | grep NAME | sort',
  'ls -la /etc > /tmp/etc.txt && wc -l < /tmp/etc.txt',
  'false && echo skipped || echo recovered',
];

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  return `${(n / 1024).toFixed(1)} KB`;
}

function buildProcessTree(procs: SimProcess[]): Array<{ proc: SimProcess; depth: number }> {
  const byParent = new Map<number, SimProcess[]>();
  const pidSet = new Set(procs.map((p) => p.pid));
  for (const p of procs) {
    const parent = pidSet.has(p.ppid) && p.ppid !== p.pid ? p.ppid : 0;
    const list = byParent.get(parent) ?? [];
    list.push(p);
    byParent.set(parent, list);
  }
  const out: Array<{ proc: SimProcess; depth: number }> = [];
  const visit = (parent: number, depth: number) => {
    const children = byParent.get(parent) ?? [];
    children.sort((a, b) => a.pid - b.pid);
    for (const c of children) {
      out.push({ proc: c, depth });
      visit(c.pid, depth + 1);
    }
  };
  visit(0, 0);
  return out;
}

export const CommandVisualizerPanel: React.FC<Props> = ({
  traces,
  onRunExample,
  onClose,
  reducedMotion,
}) => {
  const { t } = useI18n();
  const [selectedTraceIdx, setSelectedTraceIdx] = useState<number>(-1);
  const [lastTraceCount, setLastTraceCount] = useState<number>(traces.length);
  const [mode, setMode] = useState<'simplified' | 'detailed'>('simplified');
  const [activeFlatIdx, setActiveFlatIdx] = useState<number>(0);
  const [playing, setPlaying] = useState<boolean>(false);

  // Follow the latest trace whenever a new command executes (render-time sync, zero cascading effect)
  const traceCount = traces.length;
  if (traceCount !== lastTraceCount) {
    setLastTraceCount(traceCount);
    setSelectedTraceIdx(traceCount > 0 ? traceCount - 1 : -1);
    setActiveFlatIdx(0);
    setPlaying(false);
  }

  const activeTrace: CommandExecutionTrace | null = useMemo(() => {
    if (traceCount === 0) return null;
    if (selectedTraceIdx < 0 || selectedTraceIdx >= traceCount) {
      return traces[traceCount - 1];
    }
    return traces[selectedTraceIdx];
  }, [traces, traceCount, selectedTraceIdx]);

  const flatStages: FlatStage[] = useMemo(() => {
    if (!activeTrace) return [];
    const list: FlatStage[] = [];
    for (const p of activeTrace.pipelines) {
      p.stages.forEach((s, i) => {
        list.push({
          pipeline: p,
          stage: s,
          flatIndex: list.length,
          isFirstInPipeline: i === 0,
          isLastInPipeline: i === p.stages.length - 1,
        });
      });
    }
    return list;
  }, [activeTrace]);

  const clampedIdx =
    flatStages.length === 0 ? 0 : Math.min(Math.max(activeFlatIdx, 0), flatStages.length - 1);
  const selectedFlat = flatStages[clampedIdx] ?? null;

  useEffect(() => {
    if (!playing || flatStages.length <= 1) return;
    const timer = window.setTimeout(() => {
      if (clampedIdx >= flatStages.length - 1) {
        setPlaying(false);
        return;
      }
      const next = Math.min(clampedIdx + 1, flatStages.length - 1);
      setActiveFlatIdx(next);
      if (next >= flatStages.length - 1) {
        setPlaying(false);
      }
    }, 1100);
    return () => window.clearTimeout(timer);
  }, [playing, clampedIdx, flatStages.length]);

  const procTree = useMemo(
    () => (activeTrace?.process_snapshot?.length ? buildProcessTree(activeTrace.process_snapshot) : []),
    [activeTrace],
  );

  const stageOffsetMap = useMemo(() => {
    const map = new Map<string, number>();
    for (const fs of flatStages) {
      map.set(`${fs.pipeline.index}:${fs.stage.stage_index}`, fs.flatIndex);
    }
    return map;
  }, [flatStages]);

  return (
    <section
      className={`cv-panel ${reducedMotion ? 'cv-reduced-motion' : ''}`}
      aria-label={t('vis.title')}
    >
      <div className="cv-header">
        <div className="cv-title-wrap">
          <Workflow size={14} strokeWidth={1.7} />
          <span className="cv-title">{t('vis.title')}</span>
          {activeTrace && (
            <code className="cv-raw-cmd mono" dir="ltr" title={activeTrace.raw_input}>
              {activeTrace.raw_input}
            </code>
          )}
        </div>

        <div className="cv-header-controls">
          {traces.length > 1 && (
            <select
              className="cv-history-select mono"
              dir="ltr"
              value={selectedTraceIdx < 0 ? traces.length - 1 : selectedTraceIdx}
              aria-label={t('vis.recentCmds')}
              onChange={(e) => {
                setPlaying(false);
                setSelectedTraceIdx(Number(e.target.value));
                setActiveFlatIdx(0);
              }}
            >
              {traces.map((tr, idx) => (
                <option key={`${idx}-${tr.raw_input}`} value={idx}>
                  {idx + 1}. {tr.raw_input.slice(0, 36)}
                  {tr.raw_input.length > 36 ? '…' : ''}
                </option>
              ))}
            </select>
          )}

          <div className="cv-mode-toggle" role="group" aria-label={t('vis.modeLabel')}>
            <button
              type="button"
              className={`cv-seg-btn ${mode === 'simplified' ? 'active' : ''}`}
              onClick={() => setMode('simplified')}
            >
              {t('vis.simplified')}
            </button>
            <button
              type="button"
              className={`cv-seg-btn ${mode === 'detailed' ? 'active' : ''}`}
              onClick={() => setMode('detailed')}
            >
              {t('vis.detailed')}
            </button>
          </div>

          {flatStages.length > 0 && (
            <div className="cv-playback">
              <button
                type="button"
                className="cv-icon-btn"
                title={t('vis.reset')}
                onClick={() => {
                  setPlaying(false);
                  setActiveFlatIdx(0);
                }}
              >
                <RotateCcw size={12} />
              </button>
              <button
                type="button"
                className="cv-icon-btn"
                title={t('vis.stepBack')}
                disabled={clampedIdx === 0}
                onClick={() => {
                  setPlaying(false);
                  setActiveFlatIdx((i) => Math.max(0, i - 1));
                }}
              >
                <ChevronLeft size={13} />
              </button>
              <button
                type="button"
                className="cv-icon-btn cv-play-btn"
                title={playing ? t('vis.pause') : t('vis.play')}
                disabled={flatStages.length <= 1}
                onClick={() => {
                  if (clampedIdx >= flatStages.length - 1) {
                    setActiveFlatIdx(0);
                    setPlaying(true);
                  } else {
                    setPlaying((p) => !p);
                  }
                }}
              >
                {playing ? <Pause size={12} /> : <Play size={12} />}
              </button>
              <button
                type="button"
                className="cv-icon-btn"
                title={t('vis.stepForward')}
                disabled={clampedIdx >= flatStages.length - 1}
                onClick={() => {
                  setPlaying(false);
                  setActiveFlatIdx((i) => Math.min(flatStages.length - 1, i + 1));
                }}
              >
                <ChevronRight size={13} />
              </button>
            </div>
          )}

          <button
            type="button"
            className="cv-icon-btn"
            title={t('vis.close')}
            aria-label={t('vis.close')}
            onClick={onClose}
          >
            <X size={13} />
          </button>
        </div>
      </div>

      {!activeTrace ? (
        <div className="cv-empty">
          <div className="cv-empty-copy">{t('vis.empty')}</div>
          <div className="cv-examples">
            {EXAMPLE_PIPELINES.map((cmd) => (
              <button
                key={cmd}
                type="button"
                className="cv-example-btn mono"
                dir="ltr"
                onClick={() => onRunExample(cmd)}
              >
                <Terminal size={11} /> {cmd}
              </button>
            ))}
          </div>
        </div>
      ) : (
        <div className="cv-body">
          <div className="cv-diagram-scroll" dir="ltr">
            {activeTrace.pipelines.map((pipeline, pIdx) => {
              const firstStage = pipeline.stages[0];
              const lastStage = pipeline.stages[pipeline.stages.length - 1];
              const inputReads =
                firstStage?.file_events.filter((e) => e.kind === 'read') ?? [];
              const outputRedirects =
                lastStage?.redirections.filter(
                  (r) => r.kind === '>' || r.kind === '>>' || r.kind === '&>' || r.kind === '&>>',
                ) ?? [];

              return (
                <React.Fragment key={pipeline.index}>
                  <div className={`cv-pipeline-group ${pipeline.skipped ? 'is-skipped' : ''}`}>
                    {pipeline.skipped && (
                      <div className="cv-skip-banner">
                        <SkipForward size={11} />
                        <span>{pipeline.skip_reason || t('vis.skipped')}</span>
                      </div>
                    )}
                    <div className="cv-pipeline-row">
                      {!pipeline.skipped && inputReads.length > 0 && (
                        <>
                          <div className="cv-endpoint cv-endpoint-in" title={inputReads.map((e) => e.path).join(', ')}>
                            <FileInput size={12} />
                            <span className="mono">{inputReads[0].path.split('/').pop() || inputReads[0].path}</span>
                            {inputReads.length > 1 && <span className="cv-badge-dim">+{inputReads.length - 1}</span>}
                          </div>
                          <div className="cv-connector">
                            <ArrowRight size={12} />
                          </div>
                        </>
                      )}

                      {pipeline.stages.map((stage, sIdx) => {
                        const flatIdx = stageOffsetMap.get(`${pipeline.index}:${stage.stage_index}`) ?? 0;
                        const isSelected = flatIdx === clampedIdx;
                        const isLast = sIdx === pipeline.stages.length - 1;
                        const exitClass =
                          stage.exit_code < 0
                            ? 'exit-skip'
                            : stage.exit_code === 0
                              ? 'exit-ok'
                              : 'exit-err';
                        return (
                          <React.Fragment key={`${pipeline.index}-${stage.stage_index}`}>
                            <button
                              type="button"
                              className={`cv-stage-card ${isSelected ? 'is-active' : ''} ${pipeline.skipped ? 'is-skipped' : ''}`}
                              onClick={() => {
                                setPlaying(false);
                                setActiveFlatIdx(flatIdx);
                              }}
                            >
                              <div className="cv-stage-top">
                                <span className="cv-stage-cmd mono">{stage.command}</span>
                                <span className={`cv-exit-pill mono ${exitClass}`}>
                                  {stage.exit_code < 0 ? 'SKIP' : `exit ${stage.exit_code}`}
                                </span>
                              </div>
                              {stage.args.length > 0 && (
                                <div className="cv-stage-args mono">
                                  {stage.args.join(' ').slice(0, 32)}
                                  {stage.args.join(' ').length > 32 ? '…' : ''}
                                </div>
                              )}
                              <div className="cv-stage-meta mono">
                                <span>{formatBytes(stage.stdout_bytes)}</span>
                                {stage.stderr_bytes > 0 && (
                                  <span className="cv-stderr-tag">
                                    err {formatBytes(stage.stderr_bytes)}
                                  </span>
                                )}
                                {stage.file_events.length > 0 && (
                                  <span>{stage.file_events.length} fs</span>
                                )}
                                {stage.process_events.length > 0 && (
                                  <span>{stage.process_events.length} proc</span>
                                )}
                              </div>
                            </button>

                            {!isLast && (
                              <div className={`cv-connector cv-pipe ${isSelected && playing ? 'is-flowing' : ''}`}>
                                <span className="cv-pipe-label mono">
                                  | {formatBytes(stage.stdout_bytes)} · {stage.stdout_lines}L
                                </span>
                                <ArrowRight size={13} />
                              </div>
                            )}
                          </React.Fragment>
                        );
                      })}

                      {!pipeline.skipped && (
                        <>
                          <div className="cv-connector">
                            <ArrowRight size={12} />
                          </div>
                          {outputRedirects.length > 0 ? (
                            <div
                              className="cv-endpoint cv-endpoint-out"
                              title={outputRedirects.map((r) => `${r.kind} ${r.target}`).join(', ')}
                            >
                              <FileOutput size={12} />
                              <span className="mono">
                                {outputRedirects[0].kind}{' '}
                                {outputRedirects[0].target.split('/').pop() || outputRedirects[0].target}
                              </span>
                            </div>
                          ) : (
                            <div className="cv-endpoint cv-endpoint-term">
                              <Terminal size={12} />
                              <span>{t('vis.terminalOut')}</span>
                            </div>
                          )}
                        </>
                      )}
                    </div>
                  </div>

                  {pIdx < activeTrace.pipelines.length - 1 && pipeline.list_op !== 'end' && (
                    <div className="cv-list-op mono">{pipeline.list_op}</div>
                  )}
                </React.Fragment>
              );
            })}
          </div>

          {selectedFlat && (
            <div className="cv-inspector">
              <div className="cv-insp-main">
                <div className="cv-insp-head">
                  <span className="mono cv-insp-cmd" dir="ltr">
                    {selectedFlat.stage.command} {selectedFlat.stage.args.join(' ')}
                  </span>
                  <span className="cv-insp-step mono">
                    {t('vis.stage')} {clampedIdx + 1}/{flatStages.length}
                  </span>
                </div>
                <p className="cv-insp-explain">{selectedFlat.stage.explanation}</p>

                {selectedFlat.stage.redirections.length > 0 && (
                  <div className="cv-badges-row">
                    {selectedFlat.stage.redirections.map((r, idx) => (
                      <span
                        key={idx}
                        className={`cv-chip mono ${r.error ? 'is-err' : ''}`}
                        dir="ltr"
                      >
                        {r.error && <AlertCircle size={10} />}
                        {r.kind} {r.target} ({formatBytes(r.bytes)})
                        {r.error ? ` — ${r.error}` : ''}
                      </span>
                    ))}
                  </div>
                )}

                {selectedFlat.stage.file_events.length > 0 && (
                  <div className="cv-badges-row">
                    {selectedFlat.stage.file_events.map((ev, idx) => (
                      <span key={idx} className={`cv-chip cv-fs-${ev.kind} mono`} dir="ltr">
                        {ev.kind}: {ev.path}
                        {ev.detail ? ` (${ev.detail})` : ''}
                      </span>
                    ))}
                  </div>
                )}

                {selectedFlat.stage.process_events.length > 0 && (
                  <div className="cv-badges-row">
                    {selectedFlat.stage.process_events.map((pe, idx) => (
                      <span key={idx} className="cv-chip cv-proc-chip mono" dir="ltr">
                        <Cpu size={10} /> {pe.action} PID {pe.pid} (ppid {pe.ppid}) {pe.command}
                      </span>
                    ))}
                  </div>
                )}
              </div>

              {mode === 'detailed' && (
                <div className="cv-streams-grid" dir="ltr">
                  <div className="cv-stream-box">
                    <div className="cv-stream-head">
                      <span>stdin</span>
                      <span className="mono">
                        {formatBytes(selectedFlat.stage.stdin_bytes)} · {selectedFlat.stage.stdin_lines}L
                      </span>
                    </div>
                    <pre className="cv-stream-pre mono">
                      {selectedFlat.stage.stdin_preview || '(empty)'}
                    </pre>
                  </div>
                  <div className="cv-stream-box">
                    <div className="cv-stream-head">
                      <span>stdout</span>
                      <span className="mono">
                        {formatBytes(selectedFlat.stage.stdout_bytes)} · {selectedFlat.stage.stdout_lines}L
                      </span>
                    </div>
                    <pre className="cv-stream-pre mono">
                      {selectedFlat.stage.stdout_preview || '(empty)'}
                    </pre>
                  </div>
                  <div className="cv-stream-box is-stderr">
                    <div className="cv-stream-head">
                      <span>stderr</span>
                      <span className="mono">{formatBytes(selectedFlat.stage.stderr_bytes)}</span>
                    </div>
                    <pre className="cv-stream-pre mono">
                      {selectedFlat.stage.stderr_preview || '(empty)'}
                    </pre>
                  </div>
                </div>
              )}

              {mode === 'detailed' && procTree.length > 0 && (
                <div className="cv-proc-tree" dir="ltr">
                  <div className="cv-stream-head">
                    <span>
                      <Cpu size={11} /> {t('vis.processTree')}
                    </span>
                    <span className="mono">{procTree.length} procs</span>
                  </div>
                  <div className="cv-proc-tree-list mono">
                    {procTree.slice(0, 12).map(({ proc, depth }) => (
                      <div key={proc.pid} style={{ paddingLeft: depth * 14 }}>
                        <span className="cv-badge-dim">PID {proc.pid}</span> {proc.user}{' '}
                        {proc.command}
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </section>
  );
};
