import React, { useEffect, useState } from 'react';
import { CheckCircle2, Play, ShieldAlert, Trophy, Compass, Layers } from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  AssessmentSubmission,
  ChallengeScenario,
  LearningTrackIndex,
  Lesson,
  LevelIndex,
} from '../../api/types';
import { LessonView } from './LessonView';

export type AcademyMode = 'tracks' | 'levels' | 'challenges';

interface Props {
  levels: LevelIndex[];
  tracks: LearningTrackIndex[];
  scenarios: ChallengeScenario[];
  initialLessonId: string | null;
  initialMode?: AcademyMode;
  completedLessons: Set<string>;
  completedExercises: Set<string>;
  completedChallenges: Set<string>;
  passedAssessments: Set<string>;
  onStartExercise: (lessonId: string, idx: number) => void;
  onStartChallenge: (lessonId: string) => void;
  onStartScenario: (scenarioId: string) => void;
  onAssessmentSubmitted: (sub: AssessmentSubmission) => void;
}

function difficultyTagClass(diff: string): string {
  const d = diff.toLowerCase();
  if (d === 'beginner') return 'green';
  if (d === 'intermediate') return 'amber';
  if (d === 'advanced' || d === 'professional') return 'red';
  return '';
}

export const AcademyView: React.FC<Props> = ({
  levels,
  tracks,
  scenarios,
  initialLessonId,
  initialMode = 'tracks',
  completedLessons,
  completedExercises,
  completedChallenges,
  passedAssessments,
  onStartExercise,
  onStartChallenge,
  onStartScenario,
  onAssessmentSubmitted,
}) => {
  const fallbackId =
    initialLessonId ||
    tracks[0]?.lesson_summaries[0]?.id ||
    levels[0]?.lesson_summaries[0]?.id ||
    'l1-intro';

  const [modeState, setModeState] = useState<{
    initial: AcademyMode;
    value: AcademyMode;
  }>({ initial: initialMode, value: initialMode });
  const mode = modeState.initial === initialMode ? modeState.value : initialMode;
  const setMode = (value: AcademyMode) => setModeState({ initial: initialMode, value });

  const [diffFilter, setDiffFilter] = useState<string>('All');
  const [selection, setSelection] = useState<{ initial: string | null; id: string }>({
    initial: initialLessonId,
    id: fallbackId,
  });
  const selectedId = selection.initial === initialLessonId ? selection.id : fallbackId;
  const setSelectedId = (id: string) => {
    setSelection({ initial: initialLessonId, id });
  };

  const [lessonState, setLessonState] = useState<{ id: string | null; data: Lesson | null }>({
    id: null,
    data: null,
  });
  const lesson = lessonState.id === selectedId ? lessonState.data : null;
  const loading = mode !== 'challenges' && lessonState.id !== selectedId;

  useEffect(() => {
    if (mode === 'challenges') return;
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
  }, [selectedId, mode]);

  const totalUniqueLessons = new Set<string>();
  for (const t of tracks) {
    for (const l of t.lesson_summaries) totalUniqueLessons.add(l.id);
  }
  const lessonCount = totalUniqueLessons.size || levels.reduce((acc, l) => acc + l.lesson_count, 0);

  const scenarioMap = new Map(scenarios.map((s) => [s.id, s]));
  const filteredScenarios =
    diffFilter === 'All'
      ? scenarios
      : scenarios.filter((s) => s.difficulty.toLowerCase() === diffFilter.toLowerCase());

  return (
    <div className="academy-layout">
      <aside className="academy-sidebar">
        <div>
          <h2 style={{ fontSize: 15, fontWeight: 700 }}>Linux Academy</h2>
          <p style={{ color: 'var(--text-muted)', fontSize: 12, marginTop: 2 }}>
            {tracks.length} tracks · {lessonCount} lessons · {scenarios.length} challenges
          </p>
        </div>

        <div className="academy-mode-tabs" role="tablist" aria-label="Academy browsing mode">
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'tracks'}
            className={`academy-mode-btn ${mode === 'tracks' ? 'active' : ''}`}
            onClick={() => setMode('tracks')}
          >
            <Compass size={12} /> Tracks
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'levels'}
            className={`academy-mode-btn ${mode === 'levels' ? 'active' : ''}`}
            onClick={() => setMode('levels')}
          >
            <Layers size={12} /> Levels
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'challenges'}
            className={`academy-mode-btn ${mode === 'challenges' ? 'active' : ''}`}
            onClick={() => setMode('challenges')}
          >
            <Trophy size={12} /> Challenges
          </button>
        </div>

        {mode === 'tracks' &&
          tracks.map((track) => {
            const doneL = track.lesson_summaries.filter((l) => completedLessons.has(l.id)).length;
            const doneC = track.challenge_ids.filter((id) => completedChallenges.has(id)).length;
            const totalItems = Math.max(1, track.lesson_summaries.length + track.challenge_ids.length);
            const pct = Math.round(((doneL + doneC) / totalItems) * 100);
            return (
              <div key={track.id} className="track-nav-card">
                <div className="track-nav-head">
                  <span className="level-header" style={{ marginBottom: 0 }}>
                    {track.order}. {track.title}
                  </span>
                  <span className={`tag ${difficultyTagClass(track.difficulty)}`}>
                    {track.difficulty}
                  </span>
                </div>
                <div style={{ fontSize: 11, color: 'var(--text-muted)', lineHeight: 1.4 }}>
                  {track.description}
                </div>
                <div className="xp-mini-track" style={{ width: '100%', height: 4, marginTop: 4 }}>
                  <div className="xp-mini-fill" style={{ width: `${pct}%` }} />
                </div>
                <div style={{ fontSize: 10, color: 'var(--text-muted)' }}>
                  {doneL}/{track.lesson_summaries.length} lessons
                  {track.challenge_ids.length > 0 && ` · ${doneC}/${track.challenge_ids.length} challenges`}
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
                  {track.lesson_summaries.map((ls) => {
                    const done = completedLessons.has(ls.id);
                    return (
                      <button
                        type="button"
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
                  {track.challenge_ids.map((cid) => {
                    const sc = scenarioMap.get(cid);
                    if (!sc) return null;
                    const done = completedChallenges.has(sc.id);
                    return (
                      <button
                        type="button"
                        key={cid}
                        className="lesson-nav-btn challenge-link-btn"
                        onClick={() => onStartScenario(sc.id)}
                        title="Launch realistic challenge scenario in terminal"
                      >
                        <div style={{ minWidth: 0, display: 'flex', alignItems: 'center', gap: 6 }}>
                          <ShieldAlert size={12} color="var(--amber)" style={{ flexShrink: 0 }} />
                          <span style={{ fontSize: 11, fontWeight: 600, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                            #{sc.number} {sc.title}
                          </span>
                        </div>
                        {done ? (
                          <CheckCircle2 size={13} color="var(--accent)" style={{ flexShrink: 0 }} />
                        ) : (
                          <Play size={11} color="var(--cyan)" style={{ flexShrink: 0 }} />
                        )}
                      </button>
                    );
                  })}
                </div>
              </div>
            );
          })}

        {mode === 'levels' &&
          levels.map((lvl) => (
            <div key={lvl.level}>
              <div className="level-header">
                Level {lvl.level} — {lvl.title}
              </div>
              {lvl.lesson_summaries.map((ls) => {
                const done = completedLessons.has(ls.id);
                return (
                  <button
                    type="button"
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

        {mode === 'challenges' && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            <div className="level-header">Realistic Lab Scenarios ({scenarios.length})</div>
            {scenarios.map((sc) => {
              const done = completedChallenges.has(sc.id);
              return (
                <button
                  type="button"
                  key={sc.id}
                  className="lesson-nav-btn"
                  onClick={() => onStartScenario(sc.id)}
                >
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontWeight: 600, fontSize: 12, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      #{sc.number} {sc.title}
                    </div>
                    <div style={{ fontSize: 10, color: 'var(--text-muted)' }}>
                      {sc.difficulty} · ~{sc.estimated_min}m · +{sc.xp} XP
                    </div>
                  </div>
                  {done ? (
                    <CheckCircle2 size={14} color="var(--accent)" style={{ flexShrink: 0 }} />
                  ) : (
                    <Play size={12} color="var(--cyan)" style={{ flexShrink: 0 }} />
                  )}
                </button>
              );
            })}
          </div>
        )}
      </aside>

      <div className="main-stage">
        {mode === 'challenges' ? (
          <div className="page-scroll">
            <div className="page-header">
              <div>
                <h1 className="page-title">Realistic Linux Challenges</h1>
                <p className="page-subtitle">
                  Diagnose real-world scenarios directly inside the virtual terminal. Multiple valid command sequences are accepted.
                </p>
              </div>
              <div style={{ display: 'flex', gap: 6 }}>
                {['All', 'Beginner', 'Intermediate', 'Advanced'].map((d) => (
                  <button
                    type="button"
                    key={d}
                    className={`icon-btn ${diffFilter === d ? 'primary' : ''}`}
                    onClick={() => setDiffFilter(d)}
                  >
                    {d}
                  </button>
                ))}
              </div>
            </div>

            <div className="challenge-grid">
              {filteredScenarios.map((sc) => {
                const done = completedChallenges.has(sc.id);
                return (
                  <article
                    key={sc.id}
                    className={`panel-card challenge-card ${done ? 'completed' : ''}`}
                  >
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, marginBottom: 8 }}>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                        <span className="dock-badge">Challenge #{sc.number}</span>
                        <span className={`tag ${difficultyTagClass(sc.difficulty)}`}>{sc.difficulty}</span>
                        <span className="tag">~{sc.estimated_min} min</span>
                        <span className="tag green">+{sc.xp} XP</span>
                      </div>
                      {done && (
                        <span className="tag green" style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                          <CheckCircle2 size={11} /> Solved
                        </span>
                      )}
                    </div>
                    <h2 style={{ fontSize: 16, fontWeight: 700, marginBottom: 6 }}>{sc.title}</h2>
                    <div className="scenario-callout" style={{ marginBottom: 10 }}>
                      <p style={{ fontSize: 12, lineHeight: 1.5, color: 'var(--text-secondary)' }}>
                        {sc.scenario}
                      </p>
                    </div>
                    <p style={{ fontSize: 12.5, lineHeight: 1.55, color: 'var(--text-primary)', marginBottom: 12 }}>
                      {sc.prompt}
                    </p>
                    <div style={{ display: 'flex', flexWrap: 'wrap', gap: 5, marginBottom: 14 }}>
                      {sc.commands_covered.map((cmd) => (
                        <span key={cmd} className="tag">{cmd}</span>
                      ))}
                    </div>
                    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, marginTop: 'auto' }}>
                      <span style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                        {sc.hints.length} progressive hint{sc.hints.length === 1 ? '' : 's'}
                      </span>
                      <button
                        type="button"
                        className="icon-btn primary"
                        onClick={() => onStartScenario(sc.id)}
                      >
                        <Play size={12} /> {done ? 'Replay Challenge' : 'Launch Challenge in Terminal'}
                      </button>
                    </div>
                  </article>
                );
              })}
            </div>
          </div>
        ) : loading || !lesson ? (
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
