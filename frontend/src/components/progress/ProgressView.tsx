import React from 'react';
import {
  Flame,
  Trophy,
  Target,
  Award,
  Gauge,
  Clock,
  Sparkles,
  AlertTriangle,
  ArrowRight,
  Compass,
} from 'lucide-react';
import type { ProgressReport, SkillLevel } from '../../api/types';

interface Props {
  report: ProgressReport | null;
  onOpenLesson: (lessonId: string) => void;
  onLaunchScenario: (scenarioId: string) => void;
  onTryCommand: (cmd: string) => void;
  onOpenPlayground: () => void;
}

function formatDuration(secs: number | null): string {
  if (secs === null || secs === undefined) return '—';
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return m > 0 ? `${m}m ${s}s` : `${s}s`;
}

function skillTagClass(skill: SkillLevel): string {
  if (skill === 'mastered') return 'green';
  if (skill === 'advanced') return 'cyan';
  if (skill === 'intermediate') return 'amber';
  return '';
}

function difficultyTagClass(diff: string): string {
  const d = diff.toLowerCase();
  if (d === 'beginner') return 'green';
  if (d === 'intermediate') return 'amber';
  if (d === 'advanced' || d === 'professional') return 'red';
  return '';
}

function getLast14Days(): { key: string; label: string }[] {
  const days: { key: string; label: string }[] = [];
  const today = new Date();
  for (let i = 13; i >= 0; i -= 1) {
    const d = new Date(today);
    d.setDate(today.getDate() - i);
    const yyyy = d.getFullYear();
    const mm = String(d.getMonth() + 1).padStart(2, '0');
    const dd = String(d.getDate()).padStart(2, '0');
    days.push({
      key: `${yyyy}-${mm}-${dd}`,
      label: `${d.getMonth() + 1}/${d.getDate()}`,
    });
  }
  return days;
}

export const ProgressView: React.FC<Props> = ({
  report,
  onOpenLesson,
  onLaunchScenario,
  onTryCommand,
  onOpenPlayground,
}) => {
  if (!report) {
    return <div className="page-scroll">Loading progress...</div>;
  }

  const { summary } = report;
  const lvlPct = Math.min(100, Math.round((summary.xp_in_level / Math.max(1, summary.xp_for_next_level)) * 100));
  const goalPct = Math.min(100, Math.round((summary.today_xp / Math.max(1, summary.daily_xp_goal)) * 100));
  const unlockedIds = new Set(report.unlocked_achievements.map((a) => a.id));

  const last14 = getLast14Days();
  const maxDayXp = Math.max(
    summary.daily_xp_goal || 100,
    ...last14.map((d) => report.daily_log[d.key] || 0),
  );

  const handleRecommendation = (kind: string, targetId: string) => {
    if (kind === 'lesson') onOpenLesson(targetId);
    else if (kind === 'challenge') onLaunchScenario(targetId);
    else if (kind === 'playground') onOpenPlayground();
    else onTryCommand(targetId);
  };

  return (
    <div className="page-scroll">
      <div className="page-header">
        <div>
          <h1 className="page-title">Learning Analytics & Mastery</h1>
          <p className="page-subtitle">
            Practical-exercise-driven skill levels, challenge telemetry, daily activity, and personalized recommendations — stored locally.
          </p>
        </div>
        <span className="dock-badge" style={{ fontSize: 12, padding: '4px 10px' }}>
          Level {summary.level} · {summary.level_title}
        </span>
      </div>

      {/* 6 KPI Cards */}
      <div className="analytics-kpi-grid" style={{ marginBottom: 18 }}>
        <div className="panel-card">
          <div className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
            <Gauge size={12} /> Overall Proficiency
          </div>
          <div style={{ fontSize: 25, fontWeight: 700, marginTop: 4, color: 'var(--accent)' }}>
            {report.overall_proficiency_pct}%
          </div>
          <div className="xp-mini-track" style={{ width: '100%', height: 6, marginTop: 8 }}>
            <div className="xp-mini-fill" style={{ width: `${report.overall_proficiency_pct}%` }} />
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 4 }}>
            Weighted: lessons, labs, mastery & accuracy
          </div>
        </div>

        <div className="panel-card">
          <div className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
            <Award size={12} /> Total XP
          </div>
          <div style={{ fontSize: 25, fontWeight: 700, marginTop: 4 }}>{summary.xp}</div>
          <div className="xp-mini-track" style={{ width: '100%', height: 6, marginTop: 8 }}>
            <div className="xp-mini-fill" style={{ width: `${lvlPct}%` }} />
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 4 }}>
            {summary.xp_in_level} / {summary.xp_for_next_level} XP to Level {summary.level + 1}
          </div>
        </div>

        <div className="panel-card">
          <div className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
            <Target size={12} /> Daily Goal
          </div>
          <div style={{ fontSize: 25, fontWeight: 700, marginTop: 4 }}>
            {summary.today_xp} / {summary.daily_xp_goal}
          </div>
          <div className="xp-mini-track" style={{ width: '100%', height: 6, marginTop: 8 }}>
            <div className="xp-mini-fill" style={{ width: `${goalPct}%`, background: 'var(--cyan)' }} />
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 4 }}>
            {goalPct}% completed today
          </div>
        </div>

        <div className="panel-card">
          <div className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
            <Flame size={12} /> Streak
          </div>
          <div style={{ fontSize: 25, fontWeight: 700, marginTop: 4, color: 'var(--amber)' }}>
            {summary.current_streak}d
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 10 }}>
            Longest streak: {summary.longest_streak} day{summary.longest_streak === 1 ? '' : 's'}
          </div>
        </div>

        <div className="panel-card">
          <div className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
            <Trophy size={12} /> Curriculum
          </div>
          <div style={{ fontSize: 25, fontWeight: 700, marginTop: 4 }}>
            {summary.completed_lessons_count} / {report.total_lessons}
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 10 }}>
            {summary.completed_exercises_count} exercises · {summary.completed_challenges_count} challenges
          </div>
        </div>

        <div className="panel-card">
          <div className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
            <Clock size={12} /> Challenge Speed
          </div>
          <div style={{ fontSize: 25, fontWeight: 700, marginTop: 4 }}>
            {formatDuration(report.avg_challenge_duration_secs)}
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 10 }}>
            {report.total_hints_used} hint{report.total_hints_used === 1 ? '' : 's'} revealed · {report.challenge_history.length} solved
          </div>
        </div>
      </div>

      {/* Actionable Recommendations */}
      {report.recommendations.length > 0 && (
        <div className="panel-card" style={{ marginBottom: 18 }}>
          <h2 className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
            <Sparkles size={12} color="var(--cyan)" /> Recommended Next Steps
          </h2>
          <div className="rec-grid">
            {report.recommendations.map((rec, idx) => (
              <div key={`${rec.kind}-${rec.target_id}-${idx}`} className="rec-card">
                <div>
                  <span className="tag" style={{ marginBottom: 4 }}>{rec.kind}</span>
                  <div style={{ fontWeight: 700, fontSize: 13 }}>{rec.title}</div>
                  <p style={{ fontSize: 11.5, color: 'var(--text-secondary)', marginTop: 4, lineHeight: 1.45 }}>
                    {rec.reason}
                  </p>
                </div>
                <button
                  type="button"
                  className="icon-btn primary"
                  style={{ alignSelf: 'flex-start', marginTop: 8 }}
                  onClick={() => handleRecommendation(rec.kind, rec.target_id)}
                >
                  {rec.action_label} <ArrowRight size={11} />
                </button>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Weak Areas Banner */}
      {report.weak_commands.length > 0 && (
        <div className="notice-banner weak-banner" style={{ marginBottom: 18 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
            <AlertTriangle size={14} color="var(--amber)" />
            <strong>Weak Areas:</strong>
            {report.weak_commands.map((w) => (
              <button
                type="button"
                key={w.command}
                className="tag red"
                style={{ cursor: 'pointer' }}
                onClick={() => onTryCommand(`${w.command} `)}
                title="Try command in terminal"
              >
                {w.command} ({w.accuracy_pct}% acc · {w.hints_used} hints)
              </button>
            ))}
          </div>
        </div>
      )}

      {/* 14-Day Daily Activity Chart */}
      <div className="panel-card" style={{ marginBottom: 18 }}>
        <h2 className="dock-section-title">Daily Learning Activity (Last 14 Days)</h2>
        <div className="activity-chart">
          {last14.map((d) => {
            const xp = report.daily_log[d.key] || 0;
            const hPct = xp > 0 ? Math.max(8, Math.round((xp / maxDayXp) * 100)) : 2;
            return (
              <div key={d.key} className="activity-col" title={`${d.key}: ${xp} XP`}>
                <div className="activity-val mono">{xp > 0 ? xp : ''}</div>
                <div className="activity-bar-wrap">
                  <div
                    className={`activity-bar ${xp > 0 ? 'has-xp' : ''}`}
                    style={{ height: `${hPct}%` }}
                  />
                </div>
                <div className="activity-lbl mono">{d.label}</div>
              </div>
            );
          })}
        </div>
      </div>

      {/* 12 Learning Tracks Progress */}
      <div className="panel-card" style={{ marginBottom: 18 }}>
        <h2 className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
          <Compass size={12} /> 12 Learning Tracks Progress
        </h2>
        <div className="track-progress-grid">
          {report.track_progress.map((t) => (
            <div key={t.id} className="track-prog-card">
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                <span style={{ fontWeight: 600, fontSize: 12 }}>
                  {t.order}. {t.title}
                </span>
                <span className={`tag ${difficultyTagClass(t.difficulty)}`}>{t.difficulty}</span>
              </div>
              <div className="xp-mini-track" style={{ width: '100%', height: 5, marginTop: 6 }}>
                <div className="xp-mini-fill" style={{ width: `${t.pct}%` }} />
              </div>
              <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 10.5, color: 'var(--text-muted)', marginTop: 4 }}>
                <span>
                  {t.completed_lessons}/{t.total_lessons} lessons
                  {t.total_challenges > 0 && ` · ${t.completed_challenges}/${t.total_challenges} ch`}
                </span>
                <span className="mono">{t.pct}%</span>
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Command Mastery Matrix */}
      <div className="panel-card" style={{ marginBottom: 18 }}>
        <h2 className="dock-section-title">Command Mastery Matrix (Practical Skill Levels)</h2>
        {report.mastery.length === 0 ? (
          <p style={{ color: 'var(--text-muted)' }}>Run commands and complete exercises in the terminal to build practical skill telemetry.</p>
        ) : (
          <table className="data-table">
            <thead>
              <tr>
                <th>Command</th>
                <th>Runs</th>
                <th>Accuracy</th>
                <th>Flags</th>
                <th>Labs (Ex/Ch)</th>
                <th>Hints</th>
                <th>Skill Level</th>
              </tr>
            </thead>
            <tbody>
              {report.mastery.map((row) => (
                <tr key={row.command}>
                  <td className="mono" style={{ color: 'var(--tok-cmd)', fontWeight: 600 }}>{row.command}</td>
                  <td>{row.executions}</td>
                  <td style={{ color: row.accuracy_pct >= 75 ? 'var(--accent)' : row.accuracy_pct >= 50 ? 'var(--amber)' : 'var(--danger)' }}>
                    {row.accuracy_pct}%
                  </td>
                  <td>{row.flags_count}</td>
                  <td className="mono">{row.exercises_passed}/{row.challenges_passed}</td>
                  <td style={{ color: row.hints_used > 0 ? 'var(--amber)' : 'var(--text-muted)' }}>
                    {row.hints_used}
                  </td>
                  <td>
                    <span className={`tag ${row.needs_practice ? 'red' : skillTagClass(row.skill_level)}`}>
                      {row.skill_level}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {/* Challenge History */}
      <div className="panel-card" style={{ marginBottom: 18 }}>
        <h2 className="dock-section-title">Challenge History ({report.challenge_history.length})</h2>
        {report.challenge_history.length === 0 ? (
          <p style={{ color: 'var(--text-muted)', fontSize: 12 }}>
            Complete a lesson challenge or realistic scenario to log completion time, hints used, and XP earned.
          </p>
        ) : (
          <table className="data-table">
            <thead>
              <tr>
                <th>Challenge</th>
                <th>Difficulty</th>
                <th>Duration</th>
                <th>Hints</th>
                <th>XP</th>
                <th>Completed</th>
              </tr>
            </thead>
            <tbody>
              {report.challenge_history.map((c, idx) => (
                <tr key={`${c.id}-${idx}`}>
                  <td style={{ fontWeight: 600 }}>{c.title}</td>
                  <td><span className={`tag ${difficultyTagClass(c.difficulty)}`}>{c.difficulty}</span></td>
                  <td className="mono">{formatDuration(c.duration_secs)}</td>
                  <td>{c.hints_used}</td>
                  <td style={{ color: 'var(--accent)' }}>+{c.xp_earned}</td>
                  <td className="mono" style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                    {c.completed_at.slice(0, 10)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {/* Achievements */}
      <div className="panel-card">
        <h2 className="dock-section-title">
          Achievements ({summary.achievements_count} / {summary.total_achievements})
        </h2>
        <div className="panel-grid">
          {report.all_achievements.map((ach) => {
            const unlocked = unlockedIds.has(ach.id);
            return (
              <div
                key={ach.id}
                style={{
                  padding: '10px 12px',
                  borderRadius: 4,
                  border: `1px solid ${unlocked ? 'rgba(16,185,129,0.5)' : 'var(--border)'}`,
                  background: unlocked ? 'var(--accent-dim)' : 'var(--bg-term)',
                  opacity: unlocked ? 1 : 0.55,
                }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                  <span style={{ fontWeight: 700, color: unlocked ? 'var(--accent)' : 'var(--text-primary)' }}>
                    {ach.title}
                  </span>
                  <span className={`tag ${unlocked ? 'green' : ''}`}>+{ach.xp_bonus} XP</span>
                </div>
                <div style={{ fontSize: 12, color: 'var(--text-secondary)', marginTop: 4 }}>{ach.description}</div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
};
