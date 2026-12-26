import React, { useState } from 'react';
import { Play, CheckCircle2, AlertCircle, Trophy, HelpCircle } from 'lucide-react';
import { api } from '../../api/bridge';
import type { AssessmentSubmission, Lesson } from '../../api/types';

interface Props {
  lesson: Lesson;
  completedExercises: Set<string>;
  completedChallenges: Set<string>;
  passedAssessments: Set<string>;
  onStartExercise: (lessonId: string, idx: number) => void;
  onStartChallenge: (lessonId: string) => void;
  onAssessmentSubmitted: (sub: AssessmentSubmission) => void;
}

export const LessonView: React.FC<Props> = ({
  lesson,
  completedExercises,
  completedChallenges,
  passedAssessments,
  onStartExercise,
  onStartChallenge,
  onAssessmentSubmitted,
}) => {
  const [quizState, setQuizState] = useState<{
    lessonId: string;
    answers: number[];
    sub: AssessmentSubmission | null;
  }>(() => ({
    lessonId: lesson.id,
    answers: lesson.assessment.map(() => -1),
    sub: null,
  }));
  const [submitting, setSubmitting] = useState(false);

  const answers =
    quizState.lessonId === lesson.id
      ? quizState.answers
      : lesson.assessment.map(() => -1);
  const sub = quizState.lessonId === lesson.id ? quizState.sub : null;

  const setAnswers = (updater: number[] | ((prev: number[]) => number[])) => {
    setQuizState((prev) => {
      const base =
        prev.lessonId === lesson.id ? prev.answers : lesson.assessment.map(() => -1);
      const nextAnswers = typeof updater === 'function' ? updater(base) : updater;
      return {
        lessonId: lesson.id,
        answers: nextAnswers,
        sub: prev.lessonId === lesson.id ? prev.sub : null,
      };
    });
  };

  const handleSubmit = async () => {
    setSubmitting(true);
    try {
      const res = await api.submitAssessment(lesson.id, answers);
      setQuizState({ lessonId: lesson.id, answers, sub: res });
      onAssessmentSubmitted(res);
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="page-scroll" style={{ maxWidth: 920 }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 6 }}>
        <span className="dock-badge">Level {lesson.level} · Lesson {lesson.order}</span>
        <span className="tag">{lesson.duration_min} min</span>
        <span className="tag green">+{lesson.xp_reward} XP</span>
        {passedAssessments.has(lesson.id) && (
          <span className="tag green">Completed</span>
        )}
      </div>
      <h1 className="page-title">{lesson.title}</h1>
      <p className="page-subtitle" style={{ marginBottom: 18 }}>{lesson.summary}</p>

      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, marginBottom: 20 }}>
        {lesson.commands_covered.map((c) => (
          <span key={c} className="tag">{c}</span>
        ))}
      </div>

      {/* 1. Explanation & 2. Why it exists */}
      <div className="panel-card" style={{ marginBottom: 14 }}>
        <h2 className="dock-section-title">1. Explanation</h2>
        <p style={{ lineHeight: 1.65, color: 'var(--text-primary)' }}>{lesson.explanation}</p>
        <h3 className="dock-section-title" style={{ marginTop: 14 }}>2. Why This Matters</h3>
        <p style={{ lineHeight: 1.6, color: 'var(--text-secondary)' }}>{lesson.why_it_exists}</p>
      </div>

      {/* 3. Syntax & 4. Examples */}
      <div className="panel-card" style={{ marginBottom: 14 }}>
        <h2 className="dock-section-title">3. Syntax</h2>
        <div className="code-block" style={{ color: 'var(--cyan)', marginBottom: 14 }}>
          {lesson.syntax.join('\n')}
        </div>
        <h2 className="dock-section-title">4. Real Examples</h2>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          {lesson.examples.map((ex, i) => (
            <div key={i} className="code-block">
              <div style={{ color: 'var(--tok-cmd)', fontWeight: 600 }}>$ {ex.command}</div>
              {ex.output && <div style={{ color: 'var(--text-secondary)', marginTop: 3 }}>{ex.output}</div>}
              <div style={{ color: 'var(--text-muted)', fontSize: 11, marginTop: 4, fontFamily: 'sans-serif' }}>
                {ex.annotation}
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* 5. Interactive Exercises */}
      <div className="panel-card" style={{ marginBottom: 14 }}>
        <h2 className="dock-section-title">5. Interactive Terminal Exercises</h2>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          {lesson.exercises.map((ex, idx) => {
            const done = completedExercises.has(ex.id);
            return (
              <div
                key={ex.id}
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  gap: 12,
                  padding: '10px 12px',
                  border: `1px solid ${done ? 'rgba(16,185,129,0.4)' : 'var(--border)'}`,
                  borderRadius: 4,
                  background: 'var(--bg-term)',
                }}
              >
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div style={{ fontWeight: 600, display: 'flex', alignItems: 'center', gap: 6 }}>
                    {done && <CheckCircle2 size={14} color="var(--accent)" />}
                    {ex.title}
                    <span className="tag green">+{ex.xp} XP</span>
                  </div>
                  <div style={{ color: 'var(--text-secondary)', fontSize: 12, marginTop: 3 }}>{ex.prompt}</div>
                  {done && (ex.solution_explanation || (ex.solution_commands && ex.solution_commands.length > 0)) && (
                    <details style={{ marginTop: 6, fontSize: 11, color: 'var(--text-muted)' }}>
                      <summary style={{ cursor: 'pointer', color: 'var(--cyan)' }}>Reference Solution</summary>
                      {ex.solution_explanation && (
                        <p style={{ marginTop: 4, lineHeight: 1.5, color: 'var(--text-secondary)' }}>{ex.solution_explanation}</p>
                      )}
                      {ex.solution_commands && ex.solution_commands.length > 0 && (
                        <div className="code-block" style={{ marginTop: 4, fontSize: 11 }}>
                          {ex.solution_commands.map((c) => `$ ${c}`).join('\n')}
                        </div>
                      )}
                    </details>
                  )}
                </div>
                <button className="icon-btn primary" onClick={() => onStartExercise(lesson.id, idx)}>
                  <Play size={12} /> {done ? 'Practice' : 'Launch Lab'}
                </button>
              </div>
            );
          })}
        </div>
      </div>

      {/* 6. Hints, 7. Expected Output, 8. Common Mistakes */}
      <div className="panel-card" style={{ marginBottom: 14 }}>
        <h2 className="dock-section-title">6. Key Hints</h2>
        <ul style={{ paddingLeft: 18, color: 'var(--text-secondary)', lineHeight: 1.6, marginBottom: 14 }}>
          {lesson.hints.map((h, i) => <li key={i}>{h}</li>)}
        </ul>
        <h2 className="dock-section-title">7. Expected Outcome</h2>
        <p style={{ color: 'var(--text-secondary)', marginBottom: 14 }}>{lesson.expected_output}</p>
        <h2 className="dock-section-title">8. Common Mistakes</h2>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          {lesson.common_mistakes.map((m, i) => (
            <div key={i} className="hint-box" style={{ borderLeftColor: 'var(--amber)' }}>
              <div style={{ fontWeight: 600, color: 'var(--amber)' }}>
                <AlertCircle size={12} style={{ verticalAlign: 'middle', marginRight: 4 }} />
                {m.mistake}
              </div>
              <div style={{ marginTop: 2 }}>{m.why}</div>
              <div style={{ marginTop: 2, color: 'var(--accent)' }}>Fix: {m.fix}</div>
            </div>
          ))}
        </div>
      </div>

      {/* 9. Practical Challenge */}
      <div className="panel-card" style={{ marginBottom: 14, borderColor: 'rgba(34,211,238,0.35)' }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12 }}>
          <div style={{ flex: 1, minWidth: 0 }}>
            <h2 className="dock-section-title" style={{ color: 'var(--cyan)' }}>
              <Trophy size={12} style={{ verticalAlign: 'middle', marginRight: 4 }} />
              9. Practical Challenge · +{lesson.challenge.xp} XP
            </h2>
            <div style={{ fontWeight: 700, fontSize: 14, marginBottom: 4 }}>
              {completedChallenges.has(lesson.challenge.id) && (
                <CheckCircle2 size={14} color="var(--accent)" style={{ verticalAlign: 'middle', marginRight: 6 }} />
              )}
              {lesson.challenge.title}
            </div>
            <p style={{ color: 'var(--text-secondary)', lineHeight: 1.5 }}>{lesson.challenge.prompt}</p>
            {completedChallenges.has(lesson.challenge.id) &&
              (lesson.challenge.solution_explanation ||
                (lesson.challenge.solution_commands && lesson.challenge.solution_commands.length > 0)) && (
                <details style={{ marginTop: 8, fontSize: 11, color: 'var(--text-muted)' }}>
                  <summary style={{ cursor: 'pointer', color: 'var(--cyan)' }}>Reference Solution</summary>
                  {lesson.challenge.solution_explanation && (
                    <p style={{ marginTop: 4, lineHeight: 1.5, color: 'var(--text-secondary)' }}>
                      {lesson.challenge.solution_explanation}
                    </p>
                  )}
                  {lesson.challenge.solution_commands && lesson.challenge.solution_commands.length > 0 && (
                    <div className="code-block" style={{ marginTop: 4, fontSize: 11 }}>
                      {lesson.challenge.solution_commands.map((c) => `$ ${c}`).join('\n')}
                    </div>
                  )}
                </details>
              )}
          </div>
          <button className="icon-btn primary" onClick={() => onStartChallenge(lesson.id)}>
            <Play size={12} /> Start Challenge
          </button>
        </div>
      </div>

      {/* 10. Completion Assessment */}
      <div className="panel-card">
        <h2 className="dock-section-title">
          <HelpCircle size={12} style={{ verticalAlign: 'middle', marginRight: 4 }} />
          10. Completion Assessment
        </h2>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          {lesson.assessment.map((q, qi) => (
            <div key={q.id}>
              <div style={{ fontWeight: 600, marginBottom: 6 }}>
                {qi + 1}. {q.question}
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                {q.options.map((opt, oi) => {
                  const selected = answers[qi] === oi;
                  return (
                    <button
                      key={oi}
                      onClick={() =>
                        setAnswers((prev) => prev.map((v, idx) => (idx === qi ? oi : v)))
                      }
                      style={{
                        textAlign: 'left',
                        padding: '7px 10px',
                        borderRadius: 4,
                        border: `1px solid ${selected ? 'var(--accent)' : 'var(--border)'}`,
                        background: selected ? 'var(--accent-dim)' : 'var(--bg-term)',
                        color: selected ? 'var(--text-primary)' : 'var(--text-secondary)',
                      }}
                    >
                      {opt}
                    </button>
                  );
                })}
              </div>
              {sub && (
                <div
                  style={{
                    marginTop: 5,
                    fontSize: 12,
                    color: sub.details[qi] ? 'var(--accent)' : 'var(--danger)',
                  }}
                >
                  {sub.details[qi] ? 'Correct: ' : 'Incorrect: '}
                  {q.explanation}
                </div>
              )}
            </div>
          ))}
          <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
            <button
              className="icon-btn primary"
              disabled={submitting || answers.some((a) => a < 0)}
              onClick={() => void handleSubmit()}
            >
              Submit Assessment
            </button>
            {sub && (
              <span style={{ fontWeight: 600, color: sub.passed ? 'var(--accent)' : 'var(--amber)' }}>
                Score: {sub.score}/{sub.total} {sub.passed ? `— Passed! +${sub.xp_gained} XP` : '— Review feedback and retry.'}
              </span>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
