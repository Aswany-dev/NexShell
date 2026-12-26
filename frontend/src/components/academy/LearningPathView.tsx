import React, { useState } from 'react';
import {
  CheckCircle2,
  Clock,
  Lock,
  Play,
  Sparkles,
} from 'lucide-react';
import type { LevelIndex } from '../../api/types';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { ProgressBar } from '../ui/ProgressBar';

interface Props {
  levels: LevelIndex[];
  completedLessons: Set<string>;
  onSelectLesson: (lessonId: string) => void;
}

const STAGE_META: { level: number; stage: string; diff: string; minPrev: number }[] = [
  { level: 1, stage: 'Beginner', diff: 'Beginner', minPrev: 0 },
  { level: 2, stage: 'Explorer', diff: 'Beginner', minPrev: 2 },
  { level: 3, stage: 'Intermediate', diff: 'Intermediate', minPrev: 2 },
  { level: 4, stage: 'Advanced', diff: 'Intermediate', minPrev: 2 },
  { level: 5, stage: 'Expert', diff: 'Advanced', minPrev: 2 },
  { level: 6, stage: 'Master', diff: 'Professional', minPrev: 2 },
];

export const LearningPathView: React.FC<Props> = ({
  levels,
  completedLessons,
  onSelectLesson,
}) => {
  const [unlockedOverride, setUnlockedOverride] = useState<Set<number>>(() => new Set());

  const handleJumpAhead = (levelNum: number) => {
    setUnlockedOverride((prev) => new Set([...prev, levelNum]));
  };

  return (
    <div className="path-timeline" role="list" aria-label="Progressive Linux learning path">
      {STAGE_META.map((meta, idx) => {
        const levelObj = levels.find((l) => l.level === meta.level);
        if (!levelObj) return null;

        const prevLevel = idx > 0 ? levels.find((l) => l.level === STAGE_META[idx - 1].level) : null;
        const prevDoneCount = prevLevel
          ? prevLevel.lesson_summaries.filter((ls) => completedLessons.has(ls.id)).length
          : 0;
        const doneCount = levelObj.lesson_summaries.filter((ls) =>
          completedLessons.has(ls.id),
        ).length;
        const total = levelObj.lesson_summaries.length;
        const pct = Math.round((doneCount / Math.max(1, total)) * 100);
        const isStageDone = total > 0 && doneCount === total;
        const isLocked =
          idx > 0 &&
          doneCount === 0 &&
          prevDoneCount < meta.minPrev &&
          !unlockedOverride.has(meta.level);

        const isCurrent = !isLocked && !isStageDone;

        return (
          <div
            key={meta.level}
            role="listitem"
            className={`path-stage ${isStageDone ? 'is-done' : isCurrent ? 'is-current' : 'is-locked'}`}
          >
            <div className="path-rail" aria-hidden="true">
              <div className="path-node">
                {isStageDone ? (
                  <CheckCircle2 size={15} strokeWidth={2.2} />
                ) : isLocked ? (
                  <Lock size={12} strokeWidth={2} />
                ) : (
                  meta.level
                )}
              </div>
              {idx < STAGE_META.length - 1 && <div className="path-connector" />}
            </div>

            <div className="path-stage-body">
              <div className="path-stage-head">
                <div>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <h2 className="path-stage-title">
                      {meta.stage} — {levelObj.title}
                    </h2>
                    <Badge
                      tone={
                        isStageDone
                          ? 'accent'
                          : isLocked
                            ? 'neutral'
                            : 'info'
                      }
                    >
                      {isStageDone ? 'Completed' : isLocked ? 'Locked' : meta.diff}
                    </Badge>
                  </div>
                  <p className="path-stage-desc">{levelObj.description}</p>
                </div>

                <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                  {isLocked ? (
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                      <span style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                        Complete {meta.minPrev} in {STAGE_META[idx - 1].stage}
                      </span>
                      <Button variant="ghost" size="xs" onClick={() => handleJumpAhead(meta.level)}>
                        Jump ahead
                      </Button>
                    </div>
                  ) : (
                    <div style={{ width: 120, display: 'flex', flexDirection: 'column', gap: 4 }}>
                      <span className="tabular" style={{ fontSize: 11, color: 'var(--text-muted)', textAlign: 'end' }}>
                        {doneCount}/{total} lessons
                      </span>
                      <ProgressBar value={pct} height={4} />
                    </div>
                  )}
                </div>
              </div>

              <div className="path-lesson-grid">
                {levelObj.lesson_summaries.map((ls, lIdx) => {
                  const done = completedLessons.has(ls.id);
                  const nextInStage =
                    !done &&
                    !isLocked &&
                    levelObj.lesson_summaries
                      .slice(0, lIdx)
                      .every((prev) => completedLessons.has(prev.id));

                  return (
                    <button
                      key={ls.id}
                      type="button"
                      className={`path-lesson-card ${done ? 'is-done' : ''} ${isLocked ? 'is-locked' : ''}`}
                      onClick={() => {
                        if (isLocked) handleJumpAhead(meta.level);
                        onSelectLesson(ls.id);
                      }}
                    >
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 8, width: '100%' }}>
                        <span style={{ fontWeight: 600, fontSize: 13, color: 'var(--text-primary)' }}>
                          {ls.title}
                        </span>
                        {done ? (
                          <CheckCircle2 size={15} style={{ color: 'var(--accent)', flexShrink: 0 }} />
                        ) : nextInStage ? (
                          <Sparkles size={14} style={{ color: 'var(--accent)', flexShrink: 0 }} />
                        ) : (
                          <Play size={12} style={{ color: 'var(--text-muted)', flexShrink: 0, marginTop: 2 }} />
                        )}
                      </div>
                      <p style={{ fontSize: 11.5, color: 'var(--text-secondary)', lineHeight: 1.45 }}>
                        {ls.summary}
                      </p>
                      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 4 }} dir="ltr">
                        {ls.commands_covered.slice(0, 4).map((c) => (
                          <code key={c} className="inline-code" style={{ fontSize: 10 }}>
                            {c}
                          </code>
                        ))}
                      </div>
                      <div className="path-lesson-meta tabular">
                        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 3 }}>
                          <Clock size={11} /> {ls.duration_min}m
                        </span>
                        <span>·</span>
                        <span>{ls.exercise_count} labs</span>
                        <span style={{ marginInlineStart: 'auto', color: 'var(--accent)', fontWeight: 600 }}>
                          +{ls.xp_reward} XP
                        </span>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        );
      })}
    </div>
  );
};
