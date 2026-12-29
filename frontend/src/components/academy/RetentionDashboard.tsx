import React, { useCallback, useEffect, useState } from 'react';
import {
  AlertCircle,
  Brain,
  CheckCircle2,
  Clock,
  Compass,
  Flame,
  Gauge,
  Play,
  Sparkles,
  Target,
  Terminal,
  TrendingUp,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  ActiveReviewPrompt,
  AdaptiveProfile,
  AdaptiveTier,
  ProgressSummary,
  RetentionDashboard as RetentionDashboardData,
  UnlockedAchievement,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { EmptyState } from '../ui/EmptyState';
import { RichText } from '../ui/RichText';
import { MemoryCheckCard, masteryBadgeTone } from './MemoryCheckCard';

interface Props {
  onProgressUpdated: (progress: ProgressSummary, unlocked: UnlockedAchievement[]) => void;
  onStartFirstLesson?: () => void;
  onOpenLesson?: (lessonId: string) => void;
  onTryCommand?: (cmd: string) => void;
  onStartTroubleshooting?: (scenarioId: string) => void;
  onLaunchScenario?: (scenarioId: string) => void;
}

function tierTone(tier: AdaptiveTier): 'warning' | 'info' | 'accent' {
  if (tier === 'supportive') return 'warning';
  if (tier === 'stretch') return 'accent';
  return 'info';
}

export const RetentionDashboard: React.FC<Props> = ({
  onProgressUpdated,
  onStartFirstLesson,
  onOpenLesson,
  onTryCommand,
}) => {
  const { t } = useI18n();
  const [dashboard, setDashboard] = useState<RetentionDashboardData | null>(null);
  const [adaptive, setAdaptive] = useState<AdaptiveProfile | null>(null);
  const [activePrompt, setActivePrompt] = useState<ActiveReviewPrompt | null>(null);
  const [loading, setLoading] = useState(true);
  const [starting, setStarting] = useState(false);

  const loadDashboard = useCallback(async () => {
    try {
      const [data, profile] = await Promise.all([
        api.getRetentionDashboard(),
        api.getAdaptiveProfile().catch(() => null),
      ]);
      setDashboard(data);
      setAdaptive(profile);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadDashboard();
  }, [loadDashboard]);

  const startNextReview = async () => {
    setStarting(true);
    try {
      const next = await api.getDueReview(null, true);
      setActivePrompt(next);
    } finally {
      setStarting(false);
    }
  };

  const tierLabel = (tier: AdaptiveTier) => {
    if (tier === 'supportive') return t('adapt.tierSupportive');
    if (tier === 'stretch') return t('adapt.tierStretch');
    return t('adapt.tierBalanced');
  };

  const categoryLabel = (cat: string) => {
    switch (cat) {
      case 'permission_denied': return t('adapt.cat.permission_denied');
      case 'path_not_found': return t('adapt.cat.path_not_found');
      case 'invalid_flag': return t('adapt.cat.invalid_flag');
      case 'typo_or_unknown': return t('adapt.cat.typo_or_unknown');
      case 'syntax_or_quoting': return t('adapt.cat.syntax_or_quoting');
      case 'directory_mismatch': return t('adapt.cat.directory_mismatch');
      case 'service_or_process': return t('adapt.cat.service_or_process');
      default: return t('adapt.cat.other');
    }
  };

  if (loading || !dashboard) {
    return (
      <div style={{ color: 'var(--text-muted)', fontSize: 13, padding: 12 }}>
        Loading spaced-repetition dashboard...
      </div>
    );
  }

  const hasAdaptiveSignals = Boolean(
    adaptive &&
      (adaptive.struggle_spots.length > 0 || Object.keys(adaptive.mistake_breakdown).length > 0),
  );

  if (dashboard.concepts_learned === 0 && !hasAdaptiveSignals) {
    return (
      <EmptyState
        icon={<Brain size={24} />}
        title={t('retention.emptyTitle')}
        description={t('retention.emptyBody')}
        action={
          onStartFirstLesson ? (
            <Button variant="primary" size="sm" onClick={onStartFirstLesson}>
              <Play size={13} /> Open Learning Path
            </Button>
          ) : undefined
        }
      />
    );
  }

  return (
    <div className="retention-view">
      {/* Adaptive Learning Coach Banner */}
      {adaptive && (
        <div className="panel-card adapt-coach-card">
          <div className="adapt-coach-head">
            <div style={{ display: 'flex', flexDirection: 'column', gap: 5, flex: 1, minWidth: 220 }}>
              <div className="adapt-coach-title-row">
                <TrendingUp size={15} style={{ color: 'var(--accent)' }} />
                <h2 style={{ fontSize: 14.5, fontWeight: 700, margin: 0 }}>
                  {t('adapt.coachTitle')}
                </h2>
                <Badge tone={tierTone(adaptive.tier)}>{tierLabel(adaptive.tier)}</Badge>
              </div>
              <p style={{ fontSize: 12.5, color: 'var(--text-secondary)', margin: 0, lineHeight: 1.45 }}>
                {adaptive.coaching_banner}
              </p>
            </div>
          </div>
          <div className="adapt-coach-metrics">
            <div className="adapt-metric">
              <span className="adapt-metric-label"><Gauge size={11} /> {t('adapt.confidence')}</span>
              <span className="adapt-metric-val mono">{adaptive.confidence_pct}%</span>
            </div>
            <div className="adapt-metric">
              <span className="adapt-metric-label"><Compass size={11} /> {t('adapt.pace')}</span>
              <span className="adapt-metric-val">{adaptive.recommended_difficulty}</span>
            </div>
            <div className="adapt-metric">
              <span className="adapt-metric-label"><Sparkles size={11} /> {t('adapt.scaffolding')}</span>
              <span className="adapt-metric-val" style={{ textTransform: 'capitalize' }}>
                {adaptive.scaffolding_level}
              </span>
            </div>
            <div className="adapt-metric">
              <span className="adapt-metric-label"><Clock size={11} /> {t('adapt.studyTime')}</span>
              <span className="adapt-metric-val mono">
                {t('adapt.minutes', { min: adaptive.learning_minutes })}
              </span>
            </div>
          </div>
        </div>
      )}

      {/* Header action bar */}
      <div className="retention-hero panel-card">
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <Brain size={16} style={{ color: 'var(--accent)' }} />
            <h2 style={{ fontSize: 15, fontWeight: 700, margin: 0 }}>
              {t('retention.practiceTitle')}
            </h2>
            {dashboard.due_count > 0 ? (
              <Badge tone="warning">{dashboard.due_count} {t('retention.dueNow')}</Badge>
            ) : (
              <Badge tone="accent">Up to date</Badge>
            )}
          </div>
          <p style={{ fontSize: 12.5, color: 'var(--text-secondary)', margin: 0 }}>
            {dashboard.due_count > 0
              ? `Revisit ${dashboard.due_count} Linux concept${dashboard.due_count === 1 ? '' : 's'} scheduled by your adaptive spaced-repetition cadence (${dashboard.schedule_days.map((d) => (d === 0 ? 'Next lesson' : `${d}d`)).join(' → ')}).`
              : t('retention.allCaughtUp')}
          </p>
        </div>

        <Button
          variant="primary"
          size="sm"
          disabled={starting}
          onClick={() => void startNextReview()}
        >
          <Sparkles size={13} /> {t('retention.startReview')}
        </Button>
      </div>

      {/* Inline review session when started */}
      {activePrompt && (
        <MemoryCheckCard
          key={activePrompt.question.id}
          prompt={activePrompt}
          currentLessonId={null}
          mode="practice"
          onCompleted={(p, unlocked, updatedDash) => {
            setDashboard(updatedDash);
            void api.getAdaptiveProfile().then(setAdaptive).catch(() => {});
            onProgressUpdated(p, unlocked);
          }}
          onContinue={() => void startNextReview()}
          onPostpone={(updatedDash) => {
            setDashboard(updatedDash);
            setActivePrompt(null);
          }}
        />
      )}

      {/* Struggle Spots & Reinforcement Cards */}
      {adaptive && adaptive.struggle_spots.length > 0 && (
        <div className="panel-card">
          <div className="retention-section-head">
            <div>
              <h3 className="dock-section-title" style={{ margin: 0 }}>
                {t('adapt.struggleTitle')}
              </h3>
              <p style={{ fontSize: 11.5, color: 'var(--text-muted)', margin: '2px 0 0' }}>
                {t('adapt.struggleSub')}
              </p>
            </div>
          </div>
          <div className="adapt-struggle-list">
            {adaptive.struggle_spots.map((spot) => (
              <div key={`${spot.command}-${spot.category}`} className="adapt-struggle-row">
                <div className="adapt-struggle-main">
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <code className="retention-cmd-pill mono" dir="ltr">
                      {spot.command}
                    </code>
                    <Badge tone="warning">{categoryLabel(spot.category)}</Badge>
                    <span style={{ fontSize: 11, color: 'var(--text-muted)' }} className="mono">
                      {spot.error_count} err · {spot.accuracy_pct}% acc
                    </span>
                  </div>
                  <div style={{ fontSize: 12, color: 'var(--text-primary)' }}>
                    {spot.plain_explanation}
                  </div>
                  <div style={{ fontSize: 11.5, color: 'var(--text-secondary)' }}>
                    <RichText text={spot.reinforcement_tip} />
                  </div>
                </div>
                <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                  {spot.lesson_id && onOpenLesson && (
                    <Button variant="secondary" size="xs" onClick={() => onOpenLesson(spot.lesson_id!)}>
                      {t('adapt.revisitLesson')}
                    </Button>
                  )}
                  {onTryCommand && (
                    <Button variant="ghost" size="xs" onClick={() => onTryCommand(spot.practice_command)}>
                      <Terminal size={12} /> {t('adapt.practiceCmd')}
                    </Button>
                  )}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* 4 KPI Summary Cards */}
      <div className="retention-kpi-grid">
        <div className="panel-card retention-kpi">
          <div className="retention-kpi-label">
            <Brain size={13} style={{ color: 'var(--accent)' }} /> {t('retention.conceptsLearned')}
          </div>
          <div className="retention-kpi-val mono">
            {dashboard.concepts_learned}
            <span className="retention-kpi-sub"> / {dashboard.total_concepts}</span>
          </div>
        </div>

        <div className="panel-card retention-kpi">
          <div className="retention-kpi-label">
            <Clock size={13} style={{ color: 'var(--amber)' }} /> {t('retention.dueNow')}
          </div>
          <div className="retention-kpi-val mono">{dashboard.due_count}</div>
        </div>

        <div className="panel-card retention-kpi">
          <div className="retention-kpi-label">
            <AlertCircle size={13} style={{ color: 'var(--amber)' }} /> {t('retention.needsPractice')}
          </div>
          <div className="retention-kpi-val mono">{dashboard.needs_practice_count}</div>
        </div>

        <div className="panel-card retention-kpi">
          <div className="retention-kpi-label">
            <Flame size={13} style={{ color: 'var(--accent)' }} /> {t('retention.reviewStreak')}
          </div>
          <div className="retention-kpi-val mono">
            {dashboard.review_streak}
            <span className="retention-kpi-sub">
              {' '}· {dashboard.total_reviews > 0 ? `${dashboard.accuracy_pct}%` : '—'} {t('retention.accuracy')}
            </span>
          </div>
        </div>
      </div>

      {/* Concept Mastery List */}
      {dashboard.concepts.length > 0 && (
        <div className="panel-card">
          <div className="retention-section-head">
            <h3 className="dock-section-title" style={{ margin: 0 }}>
              {t('retention.conceptList')} ({dashboard.concepts.length})
            </h3>
            <span style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
              {dashboard.mastered_count} mastered
            </span>
          </div>

          <div className="retention-concept-list">
            {dashboard.concepts.map((row) => {
              const urgency = row.urgency_score ?? 0;
              return (
                <div key={row.concept_id} className="retention-concept-row">
                  <div className="retention-concept-main">
                    <code className="retention-cmd-pill mono" dir="ltr">
                      {row.command}
                    </code>
                    <div>
                      <div className="retention-concept-title">{row.title}</div>
                      <div className="retention-concept-meta">
                        <CheckCircle2 size={11} style={{ color: 'var(--accent)' }} /> {row.correct_reviews} correct ·{' '}
                        {row.incorrect_reviews} missed
                      </div>
                    </div>
                  </div>

                  <div className="retention-concept-right">
                    {urgency >= 0.7 ? (
                      <span className="adapt-urgency-pill is-high">
                        {t('adapt.urgencyHigh')} · {Math.round(urgency * 100)}%
                      </span>
                    ) : urgency >= 0.45 ? (
                      <span className="adapt-urgency-pill is-med">
                        {t('adapt.urgencyMed')} · {Math.round(urgency * 100)}%
                      </span>
                    ) : null}
                    {row.needs_practice && <Badge tone="warning">{t('retention.needsPractice')}</Badge>}
                    <Badge tone={masteryBadgeTone(row.mastery)}>{row.mastery}</Badge>
                    <span className={`retention-next-pill ${row.due_now ? 'is-due' : ''}`}>
                      <Clock size={11} /> {row.next_review_label}
                    </span>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* Recent Review History */}
      {dashboard.recent_history.length > 0 && (
        <div className="panel-card">
          <div className="retention-section-head">
            <h3 className="dock-section-title" style={{ margin: 0 }}>
              <Target size={12} style={{ verticalAlign: 'middle', marginInlineEnd: 5 }} />
              {t('retention.recentHistory')}
            </h3>
          </div>
          <div className="retention-history-list">
            {dashboard.recent_history.slice(0, 8).map((rec, idx) => (
              <div key={`${rec.timestamp}-${idx}`} className="retention-history-row">
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <Badge tone={rec.correct ? 'accent' : 'warning'}>
                    {rec.correct ? 'Recalled' : 'Refreshed'}
                  </Badge>
                  <code className="mono" dir="ltr" style={{ fontSize: 12 }}>
                    {rec.command}
                  </code>
                  {rec.hesitant && <Badge tone="neutral">Hint used</Badge>}
                </div>
                <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                  {rec.xp_earned > 0 ? `+${rec.xp_earned} XP` : 'Scheduled soon'}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
