import React, { useState } from 'react';
import {
  CheckCircle2,
  Circle,
  Lightbulb,
  RotateCcw,
  ShieldAlert,
  Trophy,
  X,
} from 'lucide-react';
import { useI18n } from '../../i18n/context';
import type { ActiveLab, AssistantMode, VerificationReport } from '../../api/types';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { RichText } from '../ui/RichText';
import { SegmentedControl } from '../ui/SegmentedControl';

interface Props {
  lab: ActiveLab;
  verification: VerificationReport | null;
  completedNow: boolean;
  assistantMode: AssistantMode;
  onAssistantModeChange: (mode: AssistantMode) => void;
  onResetLab: () => void;
  onRestoreExitLab?: () => void;
  onClose: () => void;
  onOpenLesson: (lessonId: string) => void;
  onOpenChallenges: () => void;
  onHintRevealed: () => void;
}

export const LessonDock: React.FC<Props> = ({
  lab,
  verification,
  completedNow,
  assistantMode,
  onAssistantModeChange,
  onResetLab,
  onRestoreExitLab,
  onClose,
  onOpenLesson,
  onOpenChallenges,
  onHintRevealed,
}) => {
  const { t, translateDifficulty } = useI18n();
  const [extraTipsShown, setExtraTipsShown] = useState<{ itemId: string; count: number }>({
    itemId: lab.item_id,
    count: lab.hints_revealed || 0,
  });
  const revealedTips =
    extraTipsShown.itemId === lab.item_id ? extraTipsShown.count : lab.hints_revealed || 0;

  const handleShowTip = () => {
    setExtraTipsShown((prev) => {
      const base = prev.itemId === lab.item_id ? prev.count : lab.hints_revealed || 0;
      return { itemId: lab.item_id, count: Math.min(lab.hints.length, base + 1) };
    });
    onHintRevealed();
  };

  const isTs = Boolean(lab.is_troubleshooting);
  const isDaily = Boolean(lab.is_daily_mission);
  const isPassed = completedNow || Boolean(verification?.passed);
  const badgeLabel = isDaily
    ? t('mission.badge')
    : isTs
      ? t('ts.badge')
      : lab.is_scenario
        ? 'Challenge'
        : lab.is_challenge
          ? 'Lesson Challenge'
          : 'Exercise';

  return (
    <aside className="lesson-dock" aria-label="Interactive lab companion">
      <div className="dock-header">
        <div style={{ minWidth: 0 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
            <Badge tone={isTs ? 'warning' : 'accent'}>{badgeLabel} · +{lab.xp} XP</Badge>
            {lab.difficulty && <Badge>{translateDifficulty(lab.difficulty)}</Badge>}
            {isDaily && lab.target_secs && (
              <Badge tone="info">{t('mission.speedTarget', { secs: String(lab.target_secs) })}</Badge>
            )}
            {(isTs || isDaily) && lab.category && <Badge>{lab.category}</Badge>}
          </div>
          <div style={{ fontWeight: 650, marginTop: 6, fontSize: 13.5 }}>{lab.title}</div>
        </div>
        <button type="button" className="ui-icon-close" onClick={onClose} aria-label="Close lab dock">
          <X size={15} />
        </button>
      </div>

      <div className="dock-body">
        {!isTs && (
          <div>
            <div className="dock-section-title">{t('tb.assistanceLabel')}</div>
            <SegmentedControl<AssistantMode>
              size="xs"
              layoutGroupId="dock-assist-mode"
              ariaLabel={t('tb.assistanceLabel')}
              value={assistantMode}
              onChange={onAssistantModeChange}
              options={[
                { value: 'guided', label: t('tb.guided') },
                { value: 'subtle', label: t('tb.subtle') },
                { value: 'off', label: t('tb.off') },
              ]}
            />
          </div>
        )}

        {lab.scenario_context && (
          <div className="scenario-callout">
            <div className="dock-section-title" style={{ color: 'var(--amber)', display: 'flex', alignItems: 'center', gap: 5 }}>
              <ShieldAlert size={12} /> {isTs ? t('ts.symptoms') : t('dock.scenario')}
            </div>
            <p style={{ lineHeight: 1.5, color: 'var(--text-secondary)', fontSize: 12 }}>
              <RichText text={lab.scenario_context} />
            </p>
          </div>
        )}

        {isDaily && lab.concept_brief && (
          <div className="dm-brief">
            <Lightbulb size={12} />
            <span>
              <strong>{t('mission.primer')}:</strong>{' '}
              <RichText text={lab.concept_brief} />
            </span>
          </div>
        )}

        <div>
          <div className="dock-section-title">{t('dock.task')}</div>
          <p style={{ lineHeight: 1.55, color: 'var(--text-primary)', fontSize: 12.5 }}>
            <RichText text={lab.prompt} />
          </p>
        </div>

        {isTs && !isPassed && (
          <div className="hint-box">
            <div style={{ fontSize: 11.5, color: 'var(--text-secondary)', lineHeight: 1.45 }}>
              {t('ts.noSpoilerNote')}
            </div>
          </div>
        )}

        {!isTs && assistantMode === 'guided' && lab.solution_commands.length > 0 && !isPassed && (
          <div className="hint-box">
            <div style={{ display: 'flex', alignItems: 'center', gap: 5, fontWeight: 600, color: 'var(--accent)', marginBottom: 4 }}>
              <Lightbulb size={12} /> Live ghost guidance is active
            </div>
            <div style={{ fontSize: 11.5, color: 'var(--text-secondary)' }}>
              Look right inside the terminal input line — type along with the faint command suggestion, or press <kbd className="ui-kbd">Tab</kbd> to fill step by step.
            </div>
          </div>
        )}

        <div>
          <div className="dock-section-title">{t('dock.expected')}</div>
          <div
            className="code-block"
            dir="ltr"
            style={{ color: 'var(--text-secondary)', fontSize: 11.5, textAlign: 'left', unicodeBidi: 'isolate' }}
          >
            <RichText text={lab.expected_output} />
          </div>
        </div>

        <div>
          <div className="dock-section-title">{t('dock.verification')}</div>
          {isPassed && (
            <div className="check-item pass" style={{ fontWeight: 600, marginBottom: 8 }}>
              <Trophy size={15} style={{ flexShrink: 0, marginTop: 1 }} />
              <div>
                <div>{isTs ? t('ts.completeTitle') : t('dock.completed', { xp: lab.xp })}</div>
                <div style={{ fontWeight: 400, opacity: 0.85, marginTop: 2, fontSize: 11.5 }}>
                  {isTs
                    ? t('ts.completedHint')
                    : lab.is_scenario
                      ? t('dock.completedScenarioHint')
                      : t('dock.completedLessonHint')}
                </div>
              </div>
            </div>
          )}

          <div className="check-list">
            {verification ? (
              verification.checks.map((c, idx) => (
                <div key={idx} className={`check-item ${c.passed ? 'pass' : ''}`}>
                  {c.passed ? (
                    <CheckCircle2 size={14} style={{ flexShrink: 0, marginTop: 1 }} />
                  ) : (
                    <Circle size={14} style={{ flexShrink: 0, marginTop: 1, color: 'var(--text-muted)' }} />
                  )}
                  <div>
                    <div style={{ fontWeight: 500 }}><RichText text={c.label} /></div>
                    <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>{c.detail}</div>
                  </div>
                </div>
              ))
            ) : (
              <div style={{ fontSize: 12, color: 'var(--text-muted)', lineHeight: 1.5 }}>
                {t('dock.runPrompt')}
              </div>
            )}
          </div>
        </div>

        {isPassed && isTs && (lab.root_cause || lab.why_solution_works) && (
          <div className="solution-box ts-debrief-box">
            {lab.root_cause && (
              <div style={{ marginBottom: 8 }}>
                <div className="dock-section-title" style={{ color: 'var(--amber)' }}>
                  {lab.lesson_id === 'incident' ? t('inc.whatWentWrong') : t('ts.rootCause')}
                </div>
                <p style={{ fontSize: 12, lineHeight: 1.5, color: 'var(--text-secondary)' }}>
                  <RichText text={lab.root_cause} />
                </p>
              </div>
            )}
            {lab.how_diagnosed && (
              <div style={{ marginBottom: 8 }}>
                <div className="dock-section-title" style={{ color: 'var(--blue, var(--cyan))' }}>
                  {t('inc.howDiagnosed')}
                </div>
                <p style={{ fontSize: 12, lineHeight: 1.5, color: 'var(--text-secondary)' }}>
                  <RichText text={lab.how_diagnosed} />
                </p>
              </div>
            )}
            {lab.why_solution_works && (
              <div style={{ marginBottom: 8 }}>
                <div className="dock-section-title" style={{ color: 'var(--accent)' }}>
                  {lab.lesson_id === 'incident' ? t('inc.whatFixedIt') : t('ts.whyWorks')}
                </div>
                <p style={{ fontSize: 12, lineHeight: 1.5, color: 'var(--text-secondary)' }}>
                  <RichText text={lab.why_solution_works} />
                </p>
              </div>
            )}
            {lab.prevention_tip && (
              <div style={{ marginBottom: lab.solution_commands.length > 0 ? 8 : 0 }}>
                <div className="dock-section-title" style={{ color: 'var(--cyan)' }}>
                  {t('ts.prevention')}
                </div>
                <p style={{ fontSize: 12, lineHeight: 1.5, color: 'var(--text-secondary)' }}>
                  <RichText text={lab.prevention_tip} />
                </p>
              </div>
            )}
            {lab.solution_commands.length > 0 && (
              <div className="code-block" style={{ fontSize: 11 }} dir="ltr">
                {lab.solution_commands.map((c) => `$ ${c}`).join('\n')}
              </div>
            )}
          </div>
        )}

        {isPassed && !isTs &&
          (lab.solution_explanation || lab.solution_commands.length > 0) && (
            <div className="solution-box">
              <div className="dock-section-title" style={{ color: 'var(--accent)' }}>
                {t('dock.solution')}
              </div>
              {lab.solution_explanation && (
                <p style={{ fontSize: 12, lineHeight: 1.5, color: 'var(--text-secondary)', marginBottom: 6 }}>
                  <RichText text={lab.solution_explanation} />
                </p>
              )}
              {lab.solution_commands.length > 0 && (
                <div className="code-block" style={{ fontSize: 11 }} dir="ltr">
                  {lab.solution_commands.map((c) => `$ ${c}`).join('\n')}
                </div>
              )}
            </div>
          )}

        {(isTs || assistantMode !== 'guided') && lab.hints.length > 0 && (
          <div>
            <div className="dock-section-title">
              {t('dock.hints', { revealed: revealedTips, total: lab.hints.length })}
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              {lab.hints.slice(0, revealedTips).map((h, i) => (
                <div key={i} className="hint-box">
                  <strong style={{ color: 'var(--cyan)' }}>Tip #{i + 1}:</strong> <RichText text={h} />
                </div>
              ))}
              {revealedTips < lab.hints.length && (
                <Button variant="ghost" size="xs" onClick={handleShowTip} style={{ alignSelf: 'flex-start' }}>
                  <Lightbulb size={12} /> {t('dock.revealHint')}
                </Button>
              )}
            </div>
          </div>
        )}

        <div style={{ display: 'flex', gap: 8, marginTop: 'auto', paddingTop: 10, flexWrap: 'wrap' }}>
          <Button variant="secondary" size="xs" onClick={onResetLab}>
            <RotateCcw size={12} /> {isTs ? t('ts.resetFault') : t('dock.resetLab')}
          </Button>
          {isTs && onRestoreExitLab ? (
            <Button variant="ghost" size="xs" onClick={onRestoreExitLab} style={{ marginInlineStart: 'auto' }}>
              {t('ts.restoreExit')}
            </Button>
          ) : lab.is_scenario ? (
            <Button variant="ghost" size="xs" onClick={onOpenChallenges} style={{ marginInlineStart: 'auto' }}>
              {t('dock.allChallenges')}
            </Button>
          ) : (
            <Button variant="ghost" size="xs" onClick={() => onOpenLesson(lab.lesson_id)} style={{ marginInlineStart: 'auto' }}>
              {t('dock.viewLesson')}
            </Button>
          )}
        </div>
      </div>
    </aside>
  );
};
