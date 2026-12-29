import React from 'react';
import {
  AlertTriangle,
  Archive,
  ArrowRight,
  Award,
  BookOpen,
  Brain,
  Calendar,
  CalendarCheck,
  CheckCircle2,
  Clock,
  Compass,
  Cpu,
  Crown,
  FileCode2,
  Flame,
  FolderPlus,
  FolderTree,
  Gauge,
  GitMerge,
  Layers,
  Lock,
  Network,
  Package,
  Server,
  Shield,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Target,
  Terminal,
  Trophy,
  Wrench,
  Zap,
} from 'lucide-react';
import type { ProgressReport, SkillLevel } from '../../api/types';
import { useI18n } from '../../i18n/context';
import { masteryBadgeTone } from '../academy/MemoryCheckCard';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { EmptyState } from '../ui/EmptyState';
import { ProgressBar } from '../ui/ProgressBar';
import { RichText } from '../ui/RichText';

interface Props {
  report: ProgressReport | null;
  onOpenLesson: (lessonId: string) => void;
  onLaunchScenario: (scenarioId: string) => void;
  onTryCommand: (cmd: string) => void;
  onOpenPlayground: () => void;
  onOpenRetentionReview?: () => void;
  onOpenTroubleshooting?: (scenarioId: string) => void;
  onSelectTitle?: (title: string | null) => void;
}

function formatDuration(secs: number | null): string {
  if (secs === null || secs === undefined) return '—';
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return m > 0 ? `${m}m ${s}s` : `${s}s`;
}

function skillBadgeTone(skill: SkillLevel): 'accent' | 'info' | 'warning' | 'neutral' {
  if (skill === 'mastered') return 'accent';
  if (skill === 'advanced') return 'info';
  if (skill === 'intermediate') return 'warning';
  return 'neutral';
}

function difficultyBadgeTone(diff: string): 'accent' | 'warning' | 'danger' | 'neutral' {
  const d = diff.toLowerCase();
  if (d === 'beginner') return 'accent';
  if (d === 'intermediate') return 'warning';
  if (d === 'advanced' || d === 'professional') return 'danger';
  return 'neutral';
}

function mistakeLabel(cat: string): string {
  switch (cat) {
    case 'permission_denied': return 'Permissions';
    case 'path_not_found': return 'Paths';
    case 'invalid_flag': return 'Flags';
    case 'typo_or_unknown': return 'Typos / PATH';
    case 'syntax_or_quoting': return 'Syntax / Quotes';
    case 'directory_mismatch': return 'File vs Dir';
    case 'service_or_process': return 'Services / PIDs';
    default: return 'General';
  }
}

function AchievementIcon({ icon }: { icon: string }) {
  const props = { size: 15, strokeWidth: 1.75 };
  switch (icon) {
    case 'terminal': return <Terminal {...props} />;
    case 'zap': return <Zap {...props} />;
    case 'flame': return <Flame {...props} />;
    case 'award': return <Award {...props} />;
    case 'git-merge': return <GitMerge {...props} />;
    case 'shield': return <Shield {...props} />;
    case 'shield-check': return <ShieldCheck {...props} />;
    case 'shield-alert': return <ShieldAlert {...props} />;
    case 'lock': return <Lock {...props} />;
    case 'archive': return <Archive {...props} />;
    case 'server': return <Server {...props} />;
    case 'layers': return <Layers {...props} />;
    case 'check-circle': return <CheckCircle2 {...props} />;
    case 'book-open': return <BookOpen {...props} />;
    case 'trophy': return <Trophy {...props} />;
    case 'compass': return <Compass {...props} />;
    case 'calendar': return <Calendar {...props} />;
    case 'calendar-check': return <CalendarCheck {...props} />;
    case 'target': return <Target {...props} />;
    case 'file-code': return <FileCode2 {...props} />;
    case 'sparkles': return <Sparkles {...props} />;
    case 'folder-plus': return <FolderPlus {...props} />;
    case 'folder-tree': return <FolderTree {...props} />;
    case 'cpu': return <Cpu {...props} />;
    case 'network': return <Network {...props} />;
    case 'wrench': return <Wrench {...props} />;
    case 'package': return <Package {...props} />;
    case 'crown': return <Crown {...props} />;
    default: return <Award {...props} />;
  }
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
  onOpenRetentionReview,
  onOpenTroubleshooting,
  onSelectTitle,
}) => {
  const { t } = useI18n();
  const [achCat, setAchCat] = React.useState<string>('all');
  if (!report) {
    return (
      <div className="page-scroll">
        <div className="analytics-wrap" style={{ color: 'var(--text-muted)' }}>
          Loading learning progress...
        </div>
      </div>
    );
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

  const adaptive = report.adaptive_profile;
  const mistakeEntries = adaptive
    ? Object.entries(adaptive.mistake_breakdown).sort((a, b) => b[1] - a[1])
    : [];
  const maxMistakes = mistakeEntries.reduce((acc, [, count]) => Math.max(acc, count), 1);

  const handleRecommendation = (kind: string, targetId: string) => {
    if (kind === 'lesson') onOpenLesson(targetId);
    else if (kind === 'challenge') onLaunchScenario(targetId);
    else if (kind === 'troubleshoot') {
      if (onOpenTroubleshooting) onOpenTroubleshooting(targetId);
      else onLaunchScenario(targetId);
    } else if (kind === 'review') {
      if (onOpenRetentionReview) onOpenRetentionReview();
      else onOpenLesson('l1-intro');
    } else if (kind === 'playground') onOpenPlayground();
    else onTryCommand(targetId);
  };

  return (
    <div className="page-scroll">
      <div className="analytics-wrap">
        <div className="page-header" style={{ marginBottom: 0 }}>
          <div>
            <h1 className="page-title">Progress &amp; Mastery</h1>
            <p className="page-subtitle">
              Practical skill levels, daily learning momentum, command accuracy, and milestones stored locally on your machine.
            </p>
          </div>
          <Badge tone="accent">
            Level {summary.level} · {summary.level_title}
          </Badge>
        </div>

        {/* Single calm horizontal metrics band */}
        <section className="analytics-metrics-band" aria-label="Learning summary metrics">
          <div className="analytics-metric">
            <span className="analytics-metric-label"><Gauge size={12} /> Proficiency</span>
            <span className="analytics-metric-val" style={{ color: 'var(--accent)' }}>
              {report.overall_proficiency_pct}%
            </span>
            <ProgressBar value={report.overall_proficiency_pct} height={3} />
          </div>

          <div className="analytics-metric">
            <span className="analytics-metric-label"><Award size={12} /> Total XP</span>
            <span className="analytics-metric-val">{summary.xp}</span>
            <span className="analytics-metric-sub tabular">
              {lvlPct}% to Lv {summary.level + 1}
            </span>
          </div>

          <div className="analytics-metric">
            <span className="analytics-metric-label"><Target size={12} /> Daily Goal</span>
            <span className="analytics-metric-val">
              {summary.today_xp}<span style={{ fontSize: 13, fontWeight: 500, color: 'var(--text-muted)' }}>/{summary.daily_xp_goal}</span>
            </span>
            <ProgressBar value={goalPct} tone="info" height={3} />
          </div>

          <div className="analytics-metric">
            <span className="analytics-metric-label"><Flame size={12} /> Streak</span>
            <span className="analytics-metric-val" style={{ color: 'var(--amber)' }}>
              {summary.current_streak}d
            </span>
            <span className="analytics-metric-sub tabular">Best: {summary.longest_streak}d</span>
          </div>

          <div className="analytics-metric">
            <span className="analytics-metric-label"><Trophy size={12} /> Lessons</span>
            <span className="analytics-metric-val">
              {summary.completed_lessons_count}<span style={{ fontSize: 13, fontWeight: 500, color: 'var(--text-muted)' }}>/{report.total_lessons}</span>
            </span>
            <span className="analytics-metric-sub tabular">
              {summary.completed_exercises_count} labs · {summary.completed_challenges_count} ch
            </span>
          </div>

          <div className="analytics-metric">
            <span className="analytics-metric-label"><Clock size={12} /> Avg Speed</span>
            <span className="analytics-metric-val">{formatDuration(report.avg_challenge_duration_secs)}</span>
            <span className="analytics-metric-sub tabular">
              {report.challenge_history.length} solved
            </span>
          </div>
        </section>

        {/* Smart Learning Retention Summary */}
        {report.retention && (
          <section className="panel-card">
            <div className="analytics-section-head">
              <h2 className="analytics-section-title">
                <Brain size={14} style={{ color: 'var(--accent)' }} /> Smart Learning Retention
              </h2>
              {onOpenRetentionReview && (
                <Button variant="secondary" size="xs" onClick={onOpenRetentionReview}>
                  Open Memory Review <ArrowRight size={12} />
                </Button>
              )}
            </div>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 16, fontSize: 12.5, color: 'var(--text-secondary)', marginBottom: report.retention.concepts.length > 0 ? 12 : 0 }}>
              <span>
                <strong style={{ color: 'var(--text-primary)' }}>{report.retention.concepts_learned}</strong>/{report.retention.total_concepts} concepts learned
              </span>
              <span>
                <strong style={{ color: report.retention.due_count > 0 ? 'var(--amber)' : 'var(--accent)' }}>
                  {report.retention.due_count}
                </strong>{' '}
                due now
              </span>
              <span>
                <strong style={{ color: 'var(--text-primary)' }}>{report.retention.needs_practice_count}</strong> need extra practice
              </span>
              <span>
                <strong style={{ color: 'var(--text-primary)' }}>{report.retention.review_streak}</strong> review streak
                {report.retention.total_reviews > 0 && ` (${report.retention.accuracy_pct}% recall)`}
              </span>
            </div>
            {report.retention.concepts.length > 0 && (
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                {report.retention.concepts.slice(0, 4).map((c) => (
                  <div
                    key={c.concept_id}
                    style={{
                      display: 'inline-flex',
                      alignItems: 'center',
                      gap: 6,
                      padding: '5px 9px',
                      borderRadius: 'var(--r-sm)',
                      background: 'var(--bg-surface)',
                      border: '1px solid var(--border-subtle)',
                      fontSize: 11.5,
                    }}
                  >
                    <code className="mono" dir="ltr" style={{ color: 'var(--tok-cmd)', fontWeight: 600 }}>
                      {c.command}
                    </code>
                    <Badge tone={masteryBadgeTone(c.mastery)}>{c.mastery}</Badge>
                    <span style={{ color: 'var(--text-muted)' }}>{c.next_review_label}</span>
                  </div>
                ))}
              </div>
            )}
          </section>
        )}

        {/* Recommended Next Steps (Adaptive when available) */}
        {((adaptive?.recommendations.length ?? 0) > 0 || report.recommendations.length > 0) && (
          <section>
            <div className="analytics-section-head">
              <h2 className="analytics-section-title">
                <Sparkles size={14} style={{ color: 'var(--accent)' }} /> Recommended Next Steps
              </h2>
              {adaptive && (
                <Badge tone={adaptive.tier === 'supportive' ? 'warning' : adaptive.tier === 'stretch' ? 'accent' : 'info'}>
                  {adaptive.tier === 'supportive'
                    ? 'Supportive'
                    : adaptive.tier === 'stretch'
                      ? 'Stretch'
                      : 'Balanced'}{' '}
                  · {adaptive.confidence_pct}% conf
                </Badge>
              )}
            </div>
            <div className="rec-list">
              {(adaptive && adaptive.recommendations.length > 0
                ? adaptive.recommendations
                : report.recommendations.map((r) => ({ ...r, is_reinforcement: false }))
              ).map((rec, idx) => (
                <div key={`${rec.kind}-${rec.target_id}-${idx}`} className="rec-item">
                  <div>
                    <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                      <Badge tone={rec.kind === 'command' || rec.kind === 'troubleshoot' ? 'warning' : 'neutral'}>
                        {rec.kind}
                      </Badge>
                      {rec.is_reinforcement && <Badge tone="info">Reinforcement</Badge>}
                    </div>
                    <div style={{ fontWeight: 600, fontSize: 13.5, marginTop: 8 }}>{rec.title}</div>
                    <p style={{ fontSize: 12, color: 'var(--text-secondary)', marginTop: 3, lineHeight: 1.45 }}>
                      <RichText text={rec.reason} />
                    </p>
                  </div>
                  <Button
                    variant={idx === 0 ? 'primary' : 'secondary'}
                    size="xs"
                    style={{ alignSelf: 'flex-start' }}
                    onClick={() => handleRecommendation(rec.kind, rec.target_id)}
                  >
                    {rec.action_label} <ArrowRight size={12} />
                  </Button>
                </div>
              ))}
            </div>
          </section>
        )}

        {/* Mistake Patterns Breakdown */}
        {mistakeEntries.length > 0 && (
          <section className="panel-card">
            <div className="analytics-section-head">
              <h2 className="analytics-section-title">
                <AlertTriangle size={14} style={{ color: 'var(--amber)' }} /> Mistake Patterns
              </h2>
              {adaptive && adaptive.learning_minutes > 0 && (
                <span className="tabular" style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                  {adaptive.learning_minutes}m lab time
                </span>
              )}
            </div>
            <div className="adapt-mistake-bars">
              {mistakeEntries.map(([cat, count]) => (
                <div key={cat} className="adapt-mistake-row">
                  <span style={{ color: 'var(--text-secondary)' }}>{mistakeLabel(cat)}</span>
                  <div className="adapt-mistake-track">
                    <div
                      className="adapt-mistake-fill"
                      style={{ width: `${Math.max(8, Math.round((count / maxMistakes) * 100))}%` }}
                    />
                  </div>
                  <span className="mono" style={{ textAlign: 'end', color: 'var(--text-primary)' }}>
                    {count}
                  </span>
                </div>
              ))}
            </div>
          </section>
        )}

        {/* Weak Areas Callout */}
        {report.weak_commands.length > 0 && (
          <div className="notice-banner weak-banner">
            <AlertTriangle size={15} style={{ color: 'var(--danger)', flexShrink: 0 }} />
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
              <strong>Worth practicing:</strong>
              {report.weak_commands.map((w) => (
                <button
                  type="button"
                  key={w.command}
                  className="ui-badge ui-badge-danger mono"
                  onClick={() => onTryCommand(`${w.command} `)}
                  title="Practice command in terminal"
                >
                  {w.command} ({w.accuracy_pct}%)
                </button>
              ))}
            </div>
          </div>
        )}

        {/* 14-Day Activity Chart */}
        <section className="panel-card">
          <div className="analytics-section-head">
            <h2 className="analytics-section-title">Daily Learning Activity (14 Days)</h2>
            <span className="tabular" style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
              Goal: {summary.daily_xp_goal} XP/day
            </span>
          </div>
          <div className="activity-chart">
            {last14.map((d) => {
              const xp = report.daily_log[d.key] || 0;
              const hPct = xp > 0 ? Math.max(8, Math.round((xp / maxDayXp) * 100)) : 3;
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
        </section>

        {/* User Profile & Earned Titles (Phase 11) */}
        {report.titles && report.titles.length > 0 && (
          <section className="panel-card ach-profile-card">
            <div className="analytics-section-head">
              <h2 className="analytics-section-title">
                <Crown size={14} style={{ color: 'var(--amber)' }} /> {t('ach.profileTitles')}
              </h2>
              {onSelectTitle && summary.active_title && summary.active_title !== summary.level_title && (
                <Button variant="ghost" size="xs" onClick={() => onSelectTitle(null)}>
                  {t('ach.useRankTitle')}
                </Button>
              )}
            </div>
            <div className="ach-active-banner">
              <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                {t('ach.activeTitle')}
              </span>
              <Badge tone="accent">
                <Crown size={11} /> {summary.active_title || summary.level_title}
              </Badge>
            </div>
            <div className="ach-title-grid">
              {report.titles.map((ti) => (
                <button
                  key={ti.title}
                  type="button"
                  disabled={!ti.unlocked || !onSelectTitle}
                  className={`ach-title-chip ${ti.unlocked ? 'is-unlocked' : 'is-locked'} ${ti.selected ? 'is-selected' : ''}`}
                  title={ti.unlocked ? ti.source_achievement_title : `${t('ach.titleLockedHint')}: ${ti.condition}`}
                  onClick={() => {
                    if (ti.unlocked && onSelectTitle) onSelectTitle(ti.title);
                  }}
                >
                  {ti.unlocked ? <Crown size={12} /> : <Lock size={11} />}
                  <span>{ti.title}</span>
                </button>
              ))}
            </div>
          </section>
        )}

        {/* Achievements */}
        <section>
          <div className="analytics-section-head">
            <h2 className="analytics-section-title">
              <Trophy size={14} style={{ color: 'var(--accent)' }} /> Achievements
            </h2>
            <span className="tabular" style={{ fontSize: 12, color: 'var(--text-muted)' }}>
              {summary.achievements_count} / {summary.total_achievements} unlocked
            </span>
          </div>
          <div className="ach-filter-row" role="tablist" aria-label="Achievement categories">
            {(['all', 'terminal', 'filesystem', 'system', 'academy', 'mastery'] as const).map((cat) => (
              <button
                key={cat}
                type="button"
                role="tab"
                aria-selected={achCat === cat}
                className={`sw-chip ${achCat === cat ? 'is-active' : ''}`}
                onClick={() => setAchCat(cat)}
              >
                {t(`ach.cat.${cat}`)}
              </button>
            ))}
          </div>
          <div className="achievement-grid">
            {report.all_achievements
              .filter((ach) => achCat === 'all' || (ach.category ?? 'terminal') === achCat)
              .map((ach) => {
                const unlocked = unlockedIds.has(ach.id);
                return (
                  <div
                    key={ach.id}
                    className={`achievement-tile ${unlocked ? 'is-unlocked' : 'is-locked'}`}
                  >
                    <div className="achievement-icon" aria-hidden="true">
                      <AchievementIcon icon={ach.icon} />
                    </div>
                    <div style={{ flex: 1, minWidth: 0 }}>
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                        <span style={{ fontWeight: 600, fontSize: 12.5 }}>{ach.title}</span>
                        <Badge tone={unlocked ? 'accent' : 'neutral'}>+{ach.xp_bonus} XP</Badge>
                      </div>
                      <div style={{ fontSize: 11.5, color: 'var(--text-secondary)', marginTop: 3, lineHeight: 1.4 }}>
                        <RichText text={ach.description} />
                      </div>
                      {ach.condition && (
                        <div className="ach-cond">
                          <RichText text={ach.condition} />
                        </div>
                      )}
                      {ach.unlocks_title && (
                        <div className="ach-title-tag">
                          <Crown size={10} /> {t('ach.unlocksTitle', { title: ach.unlocks_title })}
                        </div>
                      )}
                    </div>
                  </div>
                );
              })}
          </div>
        </section>

        {/* Command Mastery Matrix */}
        <section className="panel-card">
          <div className="analytics-section-head">
            <h2 className="analytics-section-title">Command Mastery</h2>
            <span style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
              Driven by exercises &amp; real accuracy
            </span>
          </div>
          {report.mastery.length === 0 ? (
            <EmptyState
              compact
              icon={<Terminal size={18} />}
              title="No command history yet"
              description="Run commands in the terminal or start a lesson to track practical skill mastery."
            />
          ) : (
            <div style={{ overflowX: 'auto' }}>
              <table className="data-table tabular">
                <thead>
                  <tr>
                    <th>Command</th>
                    <th>Runs</th>
                    <th>Accuracy</th>
                    <th>Flags</th>
                    <th>Labs (Ex/Ch)</th>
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
                      <td>
                        <Badge tone={row.needs_practice ? 'danger' : skillBadgeTone(row.skill_level)}>
                          {row.skill_level}
                        </Badge>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>

        {/* 12 Learning Tracks Progress */}
        <section>
          <div className="analytics-section-head">
            <h2 className="analytics-section-title">
              <Compass size={14} /> Learning Tracks Progress
            </h2>
          </div>
          <div className="track-progress-grid">
            {report.track_progress.map((tr) => (
              <div key={tr.id} className="track-prog-card">
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6, marginBottom: 7 }}>
                  <span style={{ fontWeight: 600, fontSize: 12 }}>
                    {tr.order}. {tr.title}
                  </span>
                  <Badge tone={difficultyBadgeTone(tr.difficulty)}>{tr.difficulty}</Badge>
                </div>
                <ProgressBar value={tr.pct} height={4} />
                <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 11, color: 'var(--text-muted)', marginTop: 6 }} className="tabular">
                  <span>
                    {tr.completed_lessons}/{tr.total_lessons} lessons
                    {tr.total_challenges > 0 && ` · ${tr.completed_challenges}/${tr.total_challenges} ch`}
                  </span>
                  <span className="mono">{tr.pct}%</span>
                </div>
              </div>
            ))}
          </div>
        </section>

        {/* Challenge History */}
        <section className="panel-card">
          <div className="analytics-section-head">
            <h2 className="analytics-section-title">Challenge History ({report.challenge_history.length})</h2>
          </div>
          {report.challenge_history.length === 0 ? (
            <EmptyState
              compact
              icon={<ShieldCheck size={18} />}
              title="No completed challenges yet"
              description="Solve a lesson challenge or realistic troubleshooting scenario to record your speed and XP."
            />
          ) : (
            <table className="data-table tabular">
              <thead>
                <tr>
                  <th>Challenge</th>
                  <th>Difficulty</th>
                  <th>Duration</th>
                  <th>XP</th>
                  <th>Completed</th>
                </tr>
              </thead>
              <tbody>
                {report.challenge_history.map((c, idx) => (
                  <tr key={`${c.id}-${idx}`}>
                    <td style={{ fontWeight: 600 }}>{c.title}</td>
                    <td><Badge tone={difficultyBadgeTone(c.difficulty)}>{c.difficulty}</Badge></td>
                    <td className="mono">{formatDuration(c.duration_secs)}</td>
                    <td style={{ color: 'var(--accent)', fontWeight: 600 }}>+{c.xp_earned}</td>
                    <td className="mono" style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      {c.completed_at.slice(0, 10)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </section>
      </div>
    </div>
  );
};
