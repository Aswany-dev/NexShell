import React, { useEffect, useRef, useState } from 'react';
import {
  AlertCircle,
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  Circle,
  HelpCircle,
  RotateCcw,
  Trophy,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  ActiveLab,
  ActiveReviewPrompt,
  AssessmentSubmission,
  AssistantMode,
  CursorStyle,
  DistroProfile,
  ErrorMode,
  Lesson,
  ProgressSummary,
  TabSnapshot,
  TerminalMode,
  UnlockedAchievement,
  VerificationReport,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { playSound } from '../../utils/soundEngine';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { RichText } from '../ui/RichText';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '../ui/Tabs';
import { HistoryEntry, TerminalPane } from '../terminal/TerminalPane';
import { MemoryCheckCard } from './MemoryCheckCard';

interface Props {
  lesson: Lesson;
  nextLessonId: string | null;
  tab: TabSnapshot;
  distro: DistroProfile;
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
  errorMode: ErrorMode;
  cursorStyle: CursorStyle;
  ghostOpacity: number;
  entries: HistoryEntry[];
  activeLab: ActiveLab | null;
  labCommandsRun: string[];
  verification: VerificationReport | null;
  labCompletedNow: boolean;
  completedExercises: Set<string>;
  completedChallenges: Set<string>;
  passedAssessments: Set<string>;
  retentionReviewsEnabled: boolean;
  onBack: () => void;
  onSelectLesson: (lessonId: string) => void;
  onStartExercise: (lessonId: string, idx: number) => Promise<void>;
  onStartChallenge: (lessonId: string) => Promise<void>;
  onExecute: (cmd: string) => Promise<{ verification: VerificationReport | null } | void>;
  onClearLocal: () => void;
  onToggleErrorMode: () => void;
  onAssistantModeChange: (mode: AssistantMode) => void;
  onAssessmentSubmitted: (sub: AssessmentSubmission) => void;
  onRetentionProgress: (progress: ProgressSummary, unlocked: UnlockedAchievement[]) => void;
}

type StudioPanelTab = 'guide' | 'pitfalls' | 'quiz';

export const InteractiveLessonWorkspace: React.FC<Props> = ({
  lesson,
  nextLessonId,
  tab,
  distro,
  terminalMode,
  assistantMode,
  errorMode,
  cursorStyle,
  ghostOpacity,
  entries,
  activeLab,
  labCommandsRun,
  verification,
  labCompletedNow,
  completedExercises,
  completedChallenges,
  passedAssessments,
  retentionReviewsEnabled,
  onBack,
  onSelectLesson,
  onStartExercise,
  onStartChallenge,
  onExecute,
  onClearLocal,
  onToggleErrorMode,
  onAssistantModeChange,
  onAssessmentSubmitted,
  onRetentionProgress,
}) => {
  const { t } = useI18n();
  const [panelTab, setPanelTab] = useState<StudioPanelTab>('guide');
  const [stepIndex, setStepIndex] = useState<number>(0); // 0..exercises.length-1 = exercise, exercises.length = challenge
  const [quizAnswers, setQuizAnswers] = useState<number[]>(() => lesson.assessment.map(() => -1));
  const [quizSub, setQuizSub] = useState<AssessmentSubmission | null>(null);
  const [submittingQuiz, setSubmittingQuiz] = useState(false);
  const [surpriseReview, setSurpriseReview] = useState<ActiveReviewPrompt | null>(null);
  const checkedLessonRef = useRef<string | null>(null);

  // Auto-activate Exercise 1 on entry so ghost-text command demonstration appears immediately
  useEffect(() => {
    let alive = true;
    const init = async () => {
      if (!alive) return;
      if (lesson.exercises.length > 0) {
        await onStartExercise(lesson.id, 0);
      } else {
        await onStartChallenge(lesson.id);
      }
    };
    void init();
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lesson.id]);

  // Gently check for at most one due surprise review per lesson visit (never interrupts typing)
  useEffect(() => {
    if (!retentionReviewsEnabled) return;
    if (checkedLessonRef.current === lesson.id) return;
    checkedLessonRef.current = lesson.id;
    let alive = true;
    api
      .getDueReview(lesson.id, false)
      .then((prompt) => {
        if (alive) setSurpriseReview(prompt);
      })
      .catch(() => {
        if (alive) setSurpriseReview(null);
      });
    return () => {
      alive = false;
    };
  }, [lesson.id, retentionReviewsEnabled]);

  const isChallengeStep = stepIndex >= lesson.exercises.length;
  const currentExercise = !isChallengeStep ? lesson.exercises[stepIndex] : null;
  const currentItemId = isChallengeStep ? lesson.challenge.id : currentExercise?.id || '';
  const labMatchesStep = activeLab?.item_id === currentItemId;
  const stepDone =
    (isChallengeStep
      ? completedChallenges.has(lesson.challenge.id)
      : Boolean(currentExercise && completedExercises.has(currentExercise.id))) ||
    (labMatchesStep && (labCompletedNow || Boolean(verification?.passed)));

  const activateStep = async (nextIdx: number) => {
    setStepIndex(nextIdx);
    if (nextIdx < lesson.exercises.length) {
      await onStartExercise(lesson.id, nextIdx);
    } else {
      await onStartChallenge(lesson.id);
    }
  };

  const handleNextStep = () => {
    if (stepIndex + 1 <= lesson.exercises.length) {
      void activateStep(stepIndex + 1);
    } else if (!passedAssessments.has(lesson.id)) {
      setPanelTab('quiz');
    } else if (nextLessonId) {
      onSelectLesson(nextLessonId);
    } else {
      onBack();
    }
  };

  const handleSubmitQuiz = async () => {
    setSubmittingQuiz(true);
    try {
      const res = await api.submitAssessment(lesson.id, quizAnswers);
      setQuizSub(res);
      if (res.passed) {
        playSound('lesson-complete');
      } else if (res.score > 0) {
        playSound('answer-correct');
      } else {
        playSound('error');
      }
      onAssessmentSubmitted(res);
    } finally {
      setSubmittingQuiz(false);
    }
  };

  const totalSteps = lesson.exercises.length + 1;
  const activeTaskTitle = isChallengeStep ? lesson.challenge.title : currentExercise?.title || '';
  const activeTaskPrompt = isChallengeStep ? lesson.challenge.prompt : currentExercise?.prompt || '';
  const activeTaskXp = isChallengeStep ? lesson.challenge.xp : currentExercise?.xp || 0;
  const activeExplanation = isChallengeStep
    ? lesson.challenge.solution_explanation
    : currentExercise?.solution_explanation || '';

  return (
    <div className="lesson-studio">
      {/* Area 1: Left Teaching & Step Rail */}
      <aside className="studio-left" aria-label="Lesson guide and steps">
        <div className="studio-head">
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
            <Button variant="ghost" size="xs" onClick={onBack}>
              <ArrowLeft size={13} /> {t('studio.backToPath')}
            </Button>
            <Badge tone="accent">Lv {lesson.level} · +{lesson.xp_reward} XP</Badge>
          </div>
          <h1 className="studio-title">{lesson.title}</h1>
          <p style={{ fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.45 }}>
            {lesson.summary}
          </p>
        </div>

        <div className="studio-steps" role="list" aria-label={t('studio.steps')}>
          <div className="dock-section-title" style={{ paddingInline: 4 }}>
            {t('studio.steps')} ({stepIndex + 1}/{totalSteps})
          </div>
          {lesson.exercises.map((ex, idx) => {
            const done = completedExercises.has(ex.id);
            const active = idx === stepIndex;
            return (
              <button
                key={ex.id}
                type="button"
                className={`studio-step-btn ${active ? 'is-active' : ''} ${done ? 'is-done' : ''}`}
                onClick={() => void activateStep(idx)}
              >
                {done ? (
                  <CheckCircle2 size={14} style={{ color: 'var(--accent)', flexShrink: 0 }} />
                ) : (
                  <Circle size={14} style={{ color: active ? 'var(--accent)' : 'var(--text-muted)', flexShrink: 0 }} />
                )}
                <span style={{ flex: 1, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                  {idx + 1}. {ex.title}
                </span>
                <span style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>+{ex.xp}</span>
              </button>
            );
          })}
          <button
            type="button"
            className={`studio-step-btn ${isChallengeStep ? 'is-active' : ''} ${completedChallenges.has(lesson.challenge.id) ? 'is-done' : ''}`}
            onClick={() => void activateStep(lesson.exercises.length)}
          >
            {completedChallenges.has(lesson.challenge.id) ? (
              <CheckCircle2 size={14} style={{ color: 'var(--accent)', flexShrink: 0 }} />
            ) : (
              <Trophy size={13} style={{ color: 'var(--amber)', flexShrink: 0 }} />
            )}
            <span style={{ flex: 1, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
              {t('studio.challenge')}: {lesson.challenge.title}
            </span>
            <span style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>+{lesson.challenge.xp}</span>
          </button>
        </div>

        <Tabs
          value={panelTab}
          onValueChange={(v) => setPanelTab(v as StudioPanelTab)}
          style={{ display: 'flex', flexDirection: 'column', flex: 1, minHeight: 0 }}
        >
          <div style={{ padding: '10px 14px 0' }}>
            <TabsList style={{ width: '100%' }}>
              <TabsTrigger value="guide" style={{ flex: 1, justifyContent: 'center' }}>
                {t('studio.guide')}
              </TabsTrigger>
              <TabsTrigger value="pitfalls" style={{ flex: 1, justifyContent: 'center' }}>
                {t('studio.pitfalls')}
              </TabsTrigger>
              <TabsTrigger value="quiz" style={{ flex: 1, justifyContent: 'center' }}>
                {t('studio.quiz')}
                {passedAssessments.has(lesson.id) && (
                  <CheckCircle2 size={12} style={{ color: 'var(--accent)' }} />
                )}
              </TabsTrigger>
            </TabsList>
          </div>

          <div className="studio-context-scroll">
            <TabsContent value="guide" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <div>
                <div className="dock-section-title">What you&apos;re learning</div>
                <p style={{ fontSize: 12.5, lineHeight: 1.6, color: 'var(--text-primary)' }}>
                  <RichText text={lesson.explanation} />
                </p>
              </div>
              <div>
                <div className="dock-section-title">Why it matters</div>
                <p style={{ fontSize: 12, lineHeight: 1.55, color: 'var(--text-secondary)' }}>
                  <RichText text={lesson.why_it_exists} />
                </p>
              </div>
              <div>
                <div className="dock-section-title">Syntax</div>
                <div className="code-block" dir="ltr" style={{ color: 'var(--cyan)', fontSize: 11.5 }}>
                  {lesson.syntax.join('\n')}
                </div>
              </div>
              <div>
                <div className="dock-section-title">Quick Examples</div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 7 }}>
                  {lesson.examples.map((ex, i) => (
                    <div key={i} className="code-block" style={{ fontSize: 11.5 }}>
                      <div style={{ color: 'var(--tok-cmd)', fontWeight: 600 }} dir="ltr">$ {ex.command}</div>
                      {ex.output && (
                        <div style={{ color: 'var(--text-secondary)', marginTop: 2 }} dir="ltr">
                          {ex.output}
                        </div>
                      )}
                      <div style={{ color: 'var(--text-muted)', fontSize: 11, fontFamily: 'var(--font-ui)', marginTop: 3 }}>
                        <RichText text={ex.annotation} />
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </TabsContent>

            <TabsContent value="pitfalls" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div className="dock-section-title">Common Mistakes</div>
              {lesson.common_mistakes.map((m, i) => (
                <div key={i} className="hint-box" style={{ borderInlineStartColor: 'var(--amber)' }}>
                  <div style={{ fontWeight: 600, color: 'var(--amber)', display: 'flex', alignItems: 'center', gap: 5 }}>
                    <AlertCircle size={12} /> <RichText text={m.mistake} />
                  </div>
                  <div style={{ marginTop: 3, fontSize: 12 }}><RichText text={m.why} /></div>
                  <div style={{ marginTop: 3, fontSize: 12, color: 'var(--accent)' }}>
                    Fix: <RichText text={m.fix} />
                  </div>
                </div>
              ))}
            </TabsContent>

            <TabsContent value="quiz" style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
              <div className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                <HelpCircle size={12} /> {t('studio.assessment')}
              </div>
              {lesson.assessment.map((q, qi) => (
                <div key={q.id} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                  <div style={{ fontSize: 12.5, fontWeight: 600, lineHeight: 1.45 }}>
                    {qi + 1}. <RichText text={q.question} />
                  </div>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                    {q.options.map((opt, oi) => {
                      const selected = quizAnswers[qi] === oi;
                      return (
                        <button
                          key={oi}
                          type="button"
                          onClick={() =>
                            setQuizAnswers((prev) => prev.map((v, idx) => (idx === qi ? oi : v)))
                          }
                          style={{
                            textAlign: 'start',
                            padding: '7px 10px',
                            borderRadius: 'var(--r-sm)',
                            fontSize: 12,
                            border: `1px solid ${selected ? 'var(--accent)' : 'var(--border)'}`,
                            background: selected ? 'var(--accent-soft)' : 'var(--bg-surface)',
                            color: selected ? 'var(--text-primary)' : 'var(--text-secondary)',
                          }}
                        >
                          <RichText text={opt} />
                        </button>
                      );
                    })}
                  </div>
                  {quizSub && (
                    <div
                      style={{
                        fontSize: 11.5,
                        color: quizSub.details[qi] ? 'var(--accent)' : 'var(--danger)',
                        lineHeight: 1.45,
                      }}
                    >
                      {quizSub.details[qi] ? 'Correct: ' : 'Not quite: '}
                      <RichText text={q.explanation} />
                    </div>
                  )}
                </div>
              ))}

              <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                <Button
                  variant="primary"
                  size="sm"
                  disabled={submittingQuiz || quizAnswers.some((a) => a < 0)}
                  onClick={() => void handleSubmitQuiz()}
                >
                  Check Answers
                </Button>
                {quizSub?.passed && nextLessonId && (
                  <Button variant="secondary" size="sm" onClick={() => onSelectLesson(nextLessonId)}>
                    {t('studio.nextLesson')} <ArrowRight size={13} />
                  </Button>
                )}
              </div>
              {quizSub && (
                <div style={{ fontSize: 12, fontWeight: 600, color: quizSub.passed ? 'var(--accent)' : 'var(--amber)' }}>
                  Score {quizSub.score}/{quizSub.total} —{' '}
                  {quizSub.passed ? `Passed! +${quizSub.xp_gained} XP` : 'Review the notes and try again.'}
                </div>
              )}
            </TabsContent>
          </div>
        </Tabs>
      </aside>

      {/* Area 2 + Area 3: Task Header + Live Interactive Terminal + Verification & Feedback Bar */}
      <section className="studio-right" aria-label="Interactive terminal workspace">
        <div className="studio-task-bar">
          <div className="studio-task-main">
            <div className="studio-task-title">
              <Badge tone={isChallengeStep ? 'warning' : 'accent'}>
                {isChallengeStep ? t('studio.challenge') : `Exercise ${stepIndex + 1}`} · +{activeTaskXp} XP
              </Badge>
              <span>{activeTaskTitle}</span>
              {stepDone && <CheckCircle2 size={14} style={{ color: 'var(--accent)' }} />}
            </div>
            <p className="studio-task-prompt">
              <RichText text={activeTaskPrompt} />
            </p>
          </div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexShrink: 0 }}>
            <SegmentedControl<AssistantMode>
              size="xs"
              layoutGroupId="studio-assist-mode"
              ariaLabel={t('tb.assistanceLabel')}
              value={assistantMode}
              onChange={onAssistantModeChange}
              options={[
                { value: 'guided', label: t('tb.guided') },
                { value: 'subtle', label: t('tb.subtle') },
                { value: 'off', label: t('tb.off') },
              ]}
            />
            <Button
              variant="ghost"
              size="xs"
              iconOnly
              onClick={() => void activateStep(stepIndex)}
              title="Reset lab files"
              aria-label="Reset lab files"
            >
              <RotateCcw size={13} />
            </Button>
          </div>
        </div>

        {retentionReviewsEnabled && surpriseReview && (
          <div className="studio-memory-dock">
            <MemoryCheckCard
              key={surpriseReview.question.id}
              prompt={surpriseReview}
              currentLessonId={lesson.id}
              mode="surprise"
              onCompleted={(p, unlocked) => onRetentionProgress(p, unlocked)}
              onContinue={() => setSurpriseReview(null)}
              onPostpone={() => setSurpriseReview(null)}
            />
          </div>
        )}

        <TerminalPane
          tab={tab}
          distro={distro}
          terminalMode={terminalMode}
          assistantMode={assistantMode}
          errorMode={errorMode}
          cursorStyle={cursorStyle}
          ghostOpacity={ghostOpacity}
          activeLab={labMatchesStep ? activeLab : null}
          labCommandsRun={labMatchesStep ? labCommandsRun : []}
          entries={entries}
          isFocused={true}
          isSplit={false}
          onFocus={() => {}}
          onExecute={onExecute}
          onClearLocal={onClearLocal}
          onOpenLesson={onSelectLesson}
          onToggleErrorMode={onToggleErrorMode}
        />

        {/* Area 3: Integrated Progress & Feedback Bar */}
        <div className="studio-verify-bar">
          <div className="studio-verify-pills">
            {labMatchesStep && verification ? (
              verification.checks.map((c, idx) => (
                <span key={idx} className={`verify-pill ${c.passed ? 'pass' : ''}`}>
                  {c.passed ? <CheckCircle2 size={12} /> : <Circle size={11} />}
                  <RichText text={c.label} />
                </span>
              ))
            ) : (
              <span style={{ color: 'var(--text-muted)', fontSize: 12 }}>
                {t('dock.runPrompt')}
              </span>
            )}
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            {stepDone && activeExplanation && (
              <span style={{ fontSize: 11.5, color: 'var(--accent)', maxWidth: 320, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }} title={activeExplanation}>
                <RichText text={activeExplanation} />
              </span>
            )}
            {stepDone && (
              <Button variant="primary" size="xs" onClick={handleNextStep}>
                {stepIndex + 1 <= lesson.exercises.length
                  ? t('studio.nextStep')
                  : !passedAssessments.has(lesson.id)
                    ? t('studio.quiz')
                    : nextLessonId
                      ? t('studio.nextLesson')
                      : t('studio.backToPath')}
                <ArrowRight size={12} />
              </Button>
            )}
          </div>
        </div>
      </section>
    </div>
  );
};
