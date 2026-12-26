import React, { useState } from 'react';
import { CheckCircle2, Circle, Lightbulb, RotateCcw, X, Trophy, ShieldAlert } from 'lucide-react';
import { useI18n } from '../../i18n/context';
import type { ActiveLab, VerificationReport } from '../../api/types';

interface Props {
  lab: ActiveLab;
  verification: VerificationReport | null;
  completedNow: boolean;
  onResetLab: () => void;
  onClose: () => void;
  onOpenLesson: (lessonId: string) => void;
  onOpenChallenges: () => void;
  onHintRevealed: () => void;
}

export const LessonDock: React.FC<Props> = ({
  lab,
  verification,
  completedNow,
  onResetLab,
  onClose,
  onOpenLesson,
  onOpenChallenges,
  onHintRevealed,
}) => {
  const { t, translateDifficulty } = useI18n();
  const [hintState, setHintState] = useState<{ itemId: string; count: number }>({
    itemId: lab.item_id,
    count: lab.hints_revealed || 0,
  });
  const revealedHints = hintState.itemId === lab.item_id ? hintState.count : lab.hints_revealed || 0;
  const handleRevealHint = () => {
    setHintState((prev) => {
      const base = prev.itemId === lab.item_id ? prev.count : lab.hints_revealed || 0;
      return { itemId: lab.item_id, count: Math.min(lab.hints.length, base + 1) };
    });
    onHintRevealed();
  };

  const isPassed = completedNow || Boolean(verification?.passed);
  const badgeLabel = lab.is_scenario
    ? 'Scenario Challenge'
    : lab.is_challenge
      ? 'Challenge'
      : 'Exercise';

  return (
    <aside className="lesson-dock" aria-label="Interactive lab companion">
      <div className="dock-header">
        <div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
            <span className="dock-badge">{badgeLabel} · +{lab.xp} XP</span>
            {lab.difficulty && <span className="tag">{translateDifficulty(lab.difficulty)}</span>}
          </div>
          <div style={{ fontWeight: 700, marginTop: 4, fontSize: 13 }}>{lab.title}</div>
        </div>
        <button className="icon-btn" onClick={onClose} title="Close lab dock">
          <X size={13} />
        </button>
      </div>

      <div className="dock-body">
        {lab.scenario_context && (
          <div className="scenario-callout">
            <div className="dock-section-title" style={{ color: 'var(--amber)', display: 'flex', alignItems: 'center', gap: 4 }}>
              <ShieldAlert size={11} /> {t('dock.scenario')}
            </div>
            <p style={{ lineHeight: 1.5, color: 'var(--text-secondary)', fontSize: 12 }}>
              {lab.scenario_context}
            </p>
          </div>
        )}

        <div>
          <div className="dock-section-title">{t('dock.task')}</div>
          <p style={{ lineHeight: 1.5, color: 'var(--text-primary)' }}>{lab.prompt}</p>
        </div>

        <div>
          <div className="dock-section-title">{t('dock.expected')}</div>
          <div className="code-block" style={{ color: 'var(--text-secondary)' }}>
            {lab.expected_output}
          </div>
        </div>

        <div>
          <div className="dock-section-title">{t('dock.verification')}</div>
          {isPassed ? (
            <div className="check-item pass" style={{ fontWeight: 600 }}>
              <Trophy size={15} style={{ flexShrink: 0, marginTop: 1 }} />
              <div>
                <div>{t('dock.completed', { xp: lab.xp })}</div>
                <div style={{ fontWeight: 400, opacity: 0.85, marginTop: 2 }}>
                  {lab.is_scenario ? t('dock.completedScenarioHint') : t('dock.completedLessonHint')}
                </div>
              </div>
            </div>
          ) : null}

          <div className="check-list" style={{ marginTop: 6 }}>
            {verification ? (
              verification.checks.map((c, idx) => (
                <div key={idx} className={`check-item ${c.passed ? 'pass' : ''}`}>
                  {c.passed ? (
                    <CheckCircle2 size={14} style={{ flexShrink: 0, marginTop: 1 }} />
                  ) : (
                    <Circle size={14} style={{ flexShrink: 0, marginTop: 1, color: 'var(--text-muted)' }} />
                  )}
                  <div>
                    <div style={{ fontWeight: 500 }}>{c.label}</div>
                    <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>{c.detail}</div>
                  </div>
                </div>
              ))
            ) : (
              <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                {t('dock.runPrompt')}
              </div>
            )}
          </div>
        </div>

        {isPassed &&
          (lab.solution_explanation || (lab.solution_commands && lab.solution_commands.length > 0)) && (
            <div className="solution-box">
              <div className="dock-section-title" style={{ color: 'var(--accent)' }}>
                {t('dock.solution')}
              </div>
              {lab.solution_explanation && (
                <p style={{ fontSize: 12, lineHeight: 1.5, color: 'var(--text-secondary)', marginBottom: 6 }}>
                  {lab.solution_explanation}
                </p>
              )}
              {lab.solution_commands && lab.solution_commands.length > 0 && (
                <div className="code-block" style={{ fontSize: 11 }}>
                  {lab.solution_commands.map((c) => `$ ${c}`).join('\n')}
                </div>
              )}
            </div>
          )}

        {lab.hints.length > 0 && (
          <div>
            <div className="dock-section-title">
              {t('dock.hints', { revealed: revealedHints, total: lab.hints.length })}
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              {lab.hints.slice(0, revealedHints).map((h, i) => (
                <div key={i} className="hint-box">
                  <strong style={{ color: 'var(--cyan)' }}>#{i + 1}:</strong> {h}
                </div>
              ))}
              {revealedHints < lab.hints.length && (
                <button
                  className="icon-btn"
                  onClick={handleRevealHint}
                  style={{ alignSelf: 'flex-start' }}
                >
                  <Lightbulb size={13} /> {t('dock.revealHint', { num: revealedHints + 1 })}
                </button>
              )}
            </div>
          </div>
        )}

        <div style={{ display: 'flex', gap: 8, marginTop: 'auto', paddingTop: 8 }}>
          <button className="icon-btn" onClick={onResetLab} title="Re-apply lab setup files">
            <RotateCcw size={13} /> {t('dock.resetLab')}
          </button>
          {lab.is_scenario ? (
            <button className="icon-btn" onClick={onOpenChallenges} style={{ marginInlineStart: 'auto' }}>
              {t('dock.allChallenges')}
            </button>
          ) : (
            <button className="icon-btn" onClick={() => onOpenLesson(lab.lesson_id)} style={{ marginInlineStart: 'auto' }}>
              {t('dock.viewLesson')}
            </button>
          )}
        </div>
      </div>
    </aside>
  );
};
