import React, { useState } from 'react';
import { CheckCircle2, Circle, Lightbulb, RotateCcw, X, Trophy } from 'lucide-react';
import type { ActiveLab, VerificationReport } from '../../api/types';

interface Props {
  lab: ActiveLab;
  verification: VerificationReport | null;
  completedNow: boolean;
  onResetLab: () => void;
  onClose: () => void;
  onOpenLesson: (lessonId: string) => void;
}

export const LessonDock: React.FC<Props> = ({
  lab,
  verification,
  completedNow,
  onResetLab,
  onClose,
  onOpenLesson,
}) => {
  const [hintState, setHintState] = useState<{ itemId: string; count: number }>({
    itemId: lab.item_id,
    count: 0,
  });
  const revealedHints = hintState.itemId === lab.item_id ? hintState.count : 0;
  const setRevealedHints = (updater: (prev: number) => number) => {
    setHintState((prev) => {
      const base = prev.itemId === lab.item_id ? prev.count : 0;
      return { itemId: lab.item_id, count: updater(base) };
    });
  };

  return (
    <aside className="lesson-dock" aria-label="Interactive lab companion">
      <div className="dock-header">
        <div>
          <span className="dock-badge">{lab.is_challenge ? 'Challenge' : 'Exercise'} · +{lab.xp} XP</span>
          <div style={{ fontWeight: 700, marginTop: 4, fontSize: 13 }}>{lab.title}</div>
        </div>
        <button className="icon-btn" onClick={onClose} title="Close lab dock">
          <X size={13} />
        </button>
      </div>

      <div className="dock-body">
        <div>
          <div className="dock-section-title">Task</div>
          <p style={{ lineHeight: 1.5, color: 'var(--text-primary)' }}>{lab.prompt}</p>
        </div>

        <div>
          <div className="dock-section-title">Expected Outcome</div>
          <div className="code-block" style={{ color: 'var(--text-secondary)' }}>
            {lab.expected_output}
          </div>
        </div>

        <div>
          <div className="dock-section-title">Live Verification</div>
          {completedNow || verification?.passed ? (
            <div className="check-item pass" style={{ fontWeight: 600 }}>
              <Trophy size={15} />
              <div>
                <div>Completed! +{lab.xp} XP earned.</div>
                <div style={{ fontWeight: 400, opacity: 0.85, marginTop: 2 }}>
                  Open the lesson to continue to the next task or assessment.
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
                Run commands in the terminal — checks verify automatically on every execution.
              </div>
            )}
          </div>
        </div>

        {lab.hints.length > 0 && (
          <div>
            <div className="dock-section-title">Progressive Hints ({revealedHints}/{lab.hints.length})</div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              {lab.hints.slice(0, revealedHints).map((h, i) => (
                <div key={i} className="hint-box">
                  <strong style={{ color: 'var(--cyan)' }}>Hint {i + 1}:</strong> {h}
                </div>
              ))}
              {revealedHints < lab.hints.length && (
                <button
                  className="icon-btn"
                  onClick={() => setRevealedHints((r) => r + 1)}
                  style={{ alignSelf: 'flex-start' }}
                >
                  <Lightbulb size={13} /> Reveal Hint {revealedHints + 1}
                </button>
              )}
            </div>
          </div>
        )}

        <div style={{ display: 'flex', gap: 8, marginTop: 'auto', paddingTop: 8 }}>
          <button className="icon-btn" onClick={onResetLab} title="Re-apply lab setup files">
            <RotateCcw size={13} /> Reset Lab
          </button>
          <button className="icon-btn" onClick={() => onOpenLesson(lab.lesson_id)} style={{ marginLeft: 'auto' }}>
            View Lesson
          </button>
        </div>
      </div>
    </aside>
  );
};
