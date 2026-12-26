import React, { useEffect, useState } from 'react';
import { CheckCircle2 } from 'lucide-react';
import { api } from '../../api/bridge';
import type { AssessmentSubmission, Lesson, LevelIndex } from '../../api/types';
import { LessonView } from './LessonView';

interface Props {
  levels: LevelIndex[];
  initialLessonId: string | null;
  completedLessons: Set<string>;
  completedExercises: Set<string>;
  completedChallenges: Set<string>;
  passedAssessments: Set<string>;
  onStartExercise: (lessonId: string, idx: number) => void;
  onStartChallenge: (lessonId: string) => void;
  onAssessmentSubmitted: (sub: AssessmentSubmission) => void;
}

export const AcademyView: React.FC<Props> = ({
  levels,
  initialLessonId,
  completedLessons,
  completedExercises,
  completedChallenges,
  passedAssessments,
  onStartExercise,
  onStartChallenge,
  onAssessmentSubmitted,
}) => {
  const fallbackId = initialLessonId || levels[0]?.lesson_summaries[0]?.id || 'l1-intro';
  const [selection, setSelection] = useState<{ initial: string | null; id: string }>({
    initial: initialLessonId,
    id: fallbackId,
  });
  const selectedId =
    selection.initial === initialLessonId ? selection.id : fallbackId;
  const setSelectedId = (id: string) => {
    setSelection({ initial: initialLessonId, id });
  };

  const [lessonState, setLessonState] = useState<{ id: string | null; data: Lesson | null }>({
    id: null,
    data: null,
  });
  const lesson = lessonState.id === selectedId ? lessonState.data : null;
  const loading = lessonState.id !== selectedId;

  useEffect(() => {
    let active = true;
    api
      .getLessonDetail(selectedId)
      .then((l) => {
        if (active) setLessonState({ id: selectedId, data: l });
      })
      .catch(() => {
        if (active) setLessonState({ id: selectedId, data: null });
      });
    return () => {
      active = false;
    };
  }, [selectedId]);

  return (
    <div className="academy-layout">
      <aside className="academy-sidebar">
        <div>
          <h2 style={{ fontSize: 15, fontWeight: 700 }}>Linux Academy</h2>
          <p style={{ color: 'var(--text-muted)', fontSize: 12, marginTop: 2 }}>
            6 levels · 24 interactive lessons
          </p>
        </div>

        {levels.map((lvl) => (
          <div key={lvl.level}>
            <div className="level-header">
              Level {lvl.level} — {lvl.title}
            </div>
            {lvl.lesson_summaries.map((ls) => {
              const done = completedLessons.has(ls.id);
              return (
                <button
                  key={ls.id}
                  className={`lesson-nav-btn ${selectedId === ls.id ? 'active' : ''}`}
                  onClick={() => setSelectedId(ls.id)}
                >
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontWeight: 600, fontSize: 12, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {ls.title}
                    </div>
                    <div style={{ fontSize: 10, color: 'var(--text-muted)' }}>
                      {ls.duration_min}m · {ls.exercise_count} labs · +{ls.xp_reward} XP
                    </div>
                  </div>
                  {done && <CheckCircle2 size={14} color="var(--accent)" style={{ flexShrink: 0 }} />}
                </button>
              );
            })}
          </div>
        ))}
      </aside>

      <div className="main-stage">
        {loading || !lesson ? (
          <div style={{ padding: 28, color: 'var(--text-muted)' }}>Loading lesson...</div>
        ) : (
          <LessonView
            lesson={lesson}
            completedExercises={completedExercises}
            completedChallenges={completedChallenges}
            passedAssessments={passedAssessments}
            onStartExercise={onStartExercise}
            onStartChallenge={onStartChallenge}
            onAssessmentSubmitted={onAssessmentSubmitted}
          />
        )}
      </div>
    </div>
  );
};
