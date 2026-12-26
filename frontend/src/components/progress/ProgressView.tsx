import React from 'react';
import { Flame, Trophy, Target, Award } from 'lucide-react';
import type { ProgressReport } from '../../api/types';

interface Props {
  report: ProgressReport | null;
}

export const ProgressView: React.FC<Props> = ({ report }) => {
  if (!report) {
    return <div className="page-scroll">Loading progress...</div>;
  }
  const { summary } = report;
  const lvlPct = Math.min(100, Math.round((summary.xp_in_level / summary.xp_for_next_level) * 100));
  const goalPct = Math.min(100, Math.round((summary.today_xp / Math.max(1, summary.daily_xp_goal)) * 100));
  const unlockedIds = new Set(report.unlocked_achievements.map((a) => a.id));
  const needsPractice = report.mastery.filter((m) => m.needs_practice);

  return (
    <div className="page-scroll">
      <div className="page-header">
        <div>
          <h1 className="page-title">Learning Progress & Mastery</h1>
          <p className="page-subtitle">
            Track your XP, streaks, command proficiency, and unlocked achievements — stored locally on your machine.
          </p>
        </div>
        <span className="dock-badge" style={{ fontSize: 12, padding: '4px 10px' }}>
          Level {summary.level} · {summary.level_title}
        </span>
      </div>

      {/* Top Metrics */}
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 12, marginBottom: 20 }}>
        <div className="panel-card">
          <div className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
            <Award size={12} /> Total XP
          </div>
          <div style={{ fontSize: 26, fontWeight: 700, marginTop: 4 }}>{summary.xp}</div>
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
          <div style={{ fontSize: 26, fontWeight: 700, marginTop: 4 }}>{summary.today_xp} / {summary.daily_xp_goal}</div>
          <div className="xp-mini-track" style={{ width: '100%', height: 6, marginTop: 8 }}>
            <div className="xp-mini-fill" style={{ width: `${goalPct}%`, background: 'var(--cyan)' }} />
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 4 }}>{goalPct}% completed today</div>
        </div>

        <div className="panel-card">
          <div className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
            <Flame size={12} /> Streak
          </div>
          <div style={{ fontSize: 26, fontWeight: 700, marginTop: 4, color: 'var(--amber)' }}>
            {summary.current_streak} day{summary.current_streak === 1 ? '' : 's'}
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 10 }}>
            Longest streak: {summary.longest_streak} day{summary.longest_streak === 1 ? '' : 's'}
          </div>
        </div>

        <div className="panel-card">
          <div className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
            <Trophy size={12} /> Curriculum
          </div>
          <div style={{ fontSize: 26, fontWeight: 700, marginTop: 4 }}>
            {summary.completed_lessons_count} / 24
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 10 }}>
            {summary.completed_exercises_count} exercises · {summary.completed_challenges_count} challenges
          </div>
        </div>
      </div>

      {needsPractice.length > 0 && (
        <div className="notice-banner" style={{ marginBottom: 18 }}>
          <strong>Needs Practice:</strong>{' '}
          {needsPractice.map((n) => `${n.command} (${n.errors}/${n.executions} errors)`).join(', ')}
        </div>
      )}

      {/* Command Mastery Table */}
      <div className="panel-card" style={{ marginBottom: 20 }}>
        <h2 className="dock-section-title">Command Mastery Matrix</h2>
        {report.mastery.length === 0 ? (
          <p style={{ color: 'var(--text-muted)' }}>Run commands in the terminal to build your mastery telemetry.</p>
        ) : (
          <table className="data-table">
            <thead>
              <tr>
                <th>Command</th>
                <th>Runs</th>
                <th>Successes</th>
                <th>Errors</th>
                <th>Flags Used</th>
                <th>Mastery</th>
              </tr>
            </thead>
            <tbody>
              {report.mastery.map((row) => (
                <tr key={row.command}>
                  <td className="mono" style={{ color: 'var(--tok-cmd)', fontWeight: 600 }}>{row.command}</td>
                  <td>{row.executions}</td>
                  <td style={{ color: 'var(--accent)' }}>{row.successes}</td>
                  <td style={{ color: row.errors > 0 ? 'var(--danger)' : 'var(--text-muted)' }}>{row.errors}</td>
                  <td>{row.flags_count}</td>
                  <td>
                    <span className={`tag ${row.tier === 'mastered' || row.tier === 'proficient' ? 'green' : row.needs_practice ? 'red' : 'amber'}`}>
                      {row.needs_practice ? 'needs practice' : row.tier}
                    </span>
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
