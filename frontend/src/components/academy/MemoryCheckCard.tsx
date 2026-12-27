import React, { useState } from 'react';
import {
  ArrowRight,
  Brain,
  CheckCircle2,
  Clock,
  HelpCircle,
  Lightbulb,
  Play,
  Sparkles,
  Terminal,
  X,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  ActiveReviewPrompt,
  ConceptMastery,
  ProgressSummary,
  RetentionDashboard,
  ReviewMiniTaskResult,
  ReviewQuestionType,
  ReviewSubmissionResult,
  UnlockedAchievement,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { playSound } from '../../utils/soundEngine';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { RichText } from '../ui/RichText';

interface Props {
  prompt: ActiveReviewPrompt;
  currentLessonId: string | null;
  mode: 'surprise' | 'practice';
  onCompleted: (
    progress: ProgressSummary,
    unlocked: UnlockedAchievement[],
    dashboard: RetentionDashboard,
  ) => void;
  onContinue: () => void;
  onPostpone: (dashboard: RetentionDashboard) => void;
}

function questionTypeLabel(qtype: ReviewQuestionType): string {
  switch (qtype) {
    case 'multiple_choice':
      return 'Concept Check';
    case 'command_identification':
      return 'Command ID';
    case 'predict_output':
      return 'Predict Output';
    case 'find_mistake':
      return 'Find the Mistake';
    case 'practical_mini_task':
      return 'Mini Task';
  }
}

export function masteryBadgeTone(
  mastery: ConceptMastery,
): 'accent' | 'info' | 'warning' | 'neutral' {
  switch (mastery) {
    case 'mastered':
      return 'accent';
    case 'proficient':
      return 'info';
    case 'developing':
      return 'warning';
    default:
      return 'neutral';
  }
}

export const MemoryCheckCard: React.FC<Props> = ({
  prompt,
  currentLessonId,
  mode,
  onCompleted,
  onContinue,
  onPostpone,
}) => {
  const { t } = useI18n();
  const { question } = prompt;
  const isMiniTask = question.question_type === 'practical_mini_task';

  const [selectedIdx, setSelectedIdx] = useState<number | null>(null);
  const [showReminder, setShowReminder] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [submission, setSubmission] = useState<ReviewSubmissionResult | null>(null);

  // Practical mini-task local runner state (runs in isolated scratch shell)
  const [miniCommand, setMiniCommand] = useState('');
  const [miniResult, setMiniResult] = useState<ReviewMiniTaskResult | null>(null);

  const handleSelectOption = async (idx: number) => {
    if (submission || submitting) return;
    setSelectedIdx(idx);
    setSubmitting(true);
    try {
      const res = await api.submitReviewAnswer(question.id, idx, showReminder);
      setSubmission(res);
      if (res.outcome.correct) playSound('answer-correct');
      onCompleted(res.progress, res.unlocked_achievements, res.dashboard);
    } finally {
      setSubmitting(false);
    }
  };

  const handleRunMiniTask = async (recordFailure = false) => {
    if (submission || submitting) return;
    const cmd = miniCommand.trim();
    if (!cmd && !recordFailure) return;
    setSubmitting(true);
    try {
      const res = await api.verifyReviewMiniTask(
        question.id,
        cmd,
        showReminder,
        recordFailure,
      );
      setMiniResult(res);
      if (res.submission) {
        setSubmission(res.submission);
        if (res.passed) playSound('answer-correct');
        onCompleted(
          res.submission.progress,
          res.submission.unlocked_achievements,
          res.submission.dashboard,
        );
      }
    } finally {
      setSubmitting(false);
    }
  };

  const handlePostpone = async () => {
    try {
      const dash = await api.postponeReview(question.concept_id, currentLessonId);
      onPostpone(dash);
    } catch {
      onContinue();
    }
  };

  const outcome = submission?.outcome || null;

  return (
    <section
      className="memory-check-card"
      role="region"
      aria-label={mode === 'surprise' ? t('retention.quickCheck') : t('retention.practiceTitle')}
    >
      <div className="memory-check-head">
        <div className="memory-check-badges">
          <span className="memory-check-pill">
            <Brain size={13} />
            {mode === 'surprise' ? t('retention.quickCheck') : t('retention.practiceTitle')}
          </span>
          <Badge tone="info">
            <span className="mono" dir="ltr">
              {question.command}
            </span>
          </Badge>
          <Badge tone={masteryBadgeTone(outcome?.new_mastery || prompt.mastery)}>
            {outcome?.new_mastery || prompt.mastery}
          </Badge>
          <span className="memory-check-type">{questionTypeLabel(question.question_type)}</span>
        </div>

        {!outcome && (
          <Button
            variant="ghost"
            size="xs"
            onClick={() => void handlePostpone()}
            title={t('retention.later')}
          >
            <Clock size={12} /> {t('retention.later')}
            <X size={12} />
          </Button>
        )}
      </div>

      <div className="memory-check-sub">
        <span>{mode === 'surprise' ? t('retention.fromEarlier') : prompt.concept_title}</span>
        {prompt.needs_practice && (
          <Badge tone="warning">{t('retention.needsPractice')}</Badge>
        )}
      </div>

      <p className="memory-check-prompt">
        <RichText text={question.prompt} />
      </p>

      {question.code_snippet && (
        <pre className="memory-check-code mono" dir="ltr">
          {question.code_snippet}
        </pre>
      )}

      {!outcome && !showReminder && (
        <div style={{ marginTop: 8 }}>
          <button
            type="button"
            className="memory-reminder-toggle"
            onClick={() => setShowReminder(true)}
          >
            <HelpCircle size={12} /> {t('retention.needReminder')}
          </button>
        </div>
      )}

      {showReminder && !outcome && (
        <div className="memory-reminder-box">
          <Lightbulb size={13} style={{ color: 'var(--amber)', flexShrink: 0, marginTop: 2 }} />
          <span>
            <RichText text={question.reminder} />
          </span>
        </div>
      )}

      {!isMiniTask ? (
        <div className="memory-options-grid" role="list">
          {question.options.map((opt, idx) => {
            const letter = String.fromCharCode(65 + idx);
            const isSelected = selectedIdx === idx;
            const isCorrectOpt = outcome !== null && question.correct_index === idx;
            const isWrongSelection = outcome !== null && isSelected && !outcome.correct;
            const cls = [
              'memory-option',
              isSelected ? 'is-selected' : '',
              isCorrectOpt ? 'is-correct' : '',
              isWrongSelection ? 'is-wrong' : '',
            ]
              .filter(Boolean)
              .join(' ');
            return (
              <button
                key={idx}
                type="button"
                className={cls}
                disabled={Boolean(outcome) || submitting}
                onClick={() => void handleSelectOption(idx)}
              >
                <span className="memory-option-letter mono">{letter}</span>
                <span className="memory-option-text">
                  <RichText text={opt} />
                </span>
              </button>
            );
          })}
        </div>
      ) : (
        <div className="memory-mini-runner">
          <form
            className="memory-mini-form"
            dir="ltr"
            onSubmit={(e) => {
              e.preventDefault();
              void handleRunMiniTask(false);
            }}
          >
            <span className="memory-mini-prompt mono">
              <Terminal size={12} /> $
            </span>
            <input
              type="text"
              className="memory-mini-input mono"
              dir="ltr"
              disabled={Boolean(outcome) || submitting}
              value={miniCommand}
              onChange={(e) => setMiniCommand(e.target.value)}
              placeholder={`Type your ${question.command} command...`}
              aria-label={`Run simulated ${question.command} command`}
            />
            {!outcome && (
              <Button
                type="submit"
                variant="primary"
                size="xs"
                disabled={submitting || !miniCommand.trim()}
              >
                <Play size={11} /> {t('retention.runCheck')}
              </Button>
            )}
          </form>

          {miniResult && !outcome && (
            <div className="memory-mini-retry">
              {(miniResult.stdout || miniResult.stderr) && (
                <pre className="memory-check-code mono" dir="ltr">
                  {miniResult.stdout}
                  {miniResult.stderr}
                </pre>
              )}
              <div className="memory-mini-retry-row">
                <span>{t('retention.tryAgain')}</span>
                <Button
                  variant="ghost"
                  size="xs"
                  disabled={submitting}
                  onClick={() => void handleRunMiniTask(true)}
                >
                  {t('retention.showAnswer')}
                </Button>
              </div>
            </div>
          )}
        </div>
      )}

      {outcome && (
        <div className={`memory-feedback ${outcome.correct ? 'is-correct' : 'is-refresh'}`}>
          <div className="memory-feedback-head">
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, fontWeight: 600 }}>
              {outcome.correct ? (
                <CheckCircle2 size={14} style={{ color: 'var(--accent)' }} />
              ) : (
                <Lightbulb size={14} style={{ color: 'var(--amber)' }} />
              )}
              <span>
                {outcome.correct ? t('retention.correctTitle') : t('retention.incorrectTitle')}
              </span>
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
              {outcome.xp_earned > 0 && (
                <Badge tone="accent">
                  <Sparkles size={10} /> +{outcome.xp_earned} XP
                </Badge>
              )}
              <Badge tone="neutral">
                {t('retention.nextScheduled')}: {outcome.next_review_label}
              </Badge>
            </div>
          </div>

          <p className="memory-feedback-body">
            <RichText text={outcome.explanation} />
          </p>

          <div className="memory-feedback-example">
            <span style={{ color: 'var(--text-muted)', fontSize: 11.5 }}>Example:</span>
            <code className="mono" dir="ltr">
              {outcome.example_command}
            </code>
          </div>

          <div className="memory-feedback-actions">
            <Button variant="primary" size="xs" onClick={onContinue}>
              {mode === 'surprise' ? t('retention.continueLesson') : t('retention.nextReview')}
              <ArrowRight size={12} />
            </Button>
          </div>
        </div>
      )}
    </section>
  );
};
