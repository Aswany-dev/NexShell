import React, { useCallback, useEffect, useState } from 'react';
import {
  AlertCircle,
  Brain,
  CheckCircle2,
  Clock,
  Flame,
  Play,
  Sparkles,
  Target,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  ActiveReviewPrompt,
  ProgressSummary,
  RetentionDashboard as RetentionDashboardData,
  UnlockedAchievement,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { EmptyState } from '../ui/EmptyState';
import { MemoryCheckCard, masteryBadgeTone } from './MemoryCheckCard';

interface Props {
  onProgressUpdated: (progress: ProgressSummary, unlocked: UnlockedAchievement[]) => void;
  onStartFirstLesson?: () => void;
}

export const RetentionDashboard: React.FC<Props> = ({
  onProgressUpdated,
  onStartFirstLesson,
}) => {
  const { t } = useI18n();
  const [dashboard, setDashboard] = useState<RetentionDashboardData | null>(null);
  const [activePrompt, setActivePrompt] = useState<ActiveReviewPrompt | null>(null);
  const [loading, setLoading] = useState(true);
  const [starting, setStarting] = useState(false);

  const loadDashboard = useCallback(async () => {
    try {
      const data = await api.getRetentionDashboard();
      setDashboard(data);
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

  if (loading || !dashboard) {
    return (
      <div style={{ color: 'var(--text-muted)', fontSize: 13, padding: 12 }}>
        Loading spaced-repetition dashboard...
      </div>
    );
  }

  if (dashboard.concepts_learned === 0) {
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
            onProgressUpdated(p, unlocked);
          }}
          onContinue={() => void startNextReview()}
          onPostpone={(updatedDash) => {
            setDashboard(updatedDash);
            setActivePrompt(null);
          }}
        />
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
          {dashboard.concepts.map((row) => (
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
                {row.needs_practice && <Badge tone="warning">{t('retention.needsPractice')}</Badge>}
                <Badge tone={masteryBadgeTone(row.mastery)}>{row.mastery}</Badge>
                <span className={`retention-next-pill ${row.due_now ? 'is-due' : ''}`}>
                  <Clock size={11} /> {row.next_review_label}
                </span>
              </div>
            </div>
          ))}
        </div>
      </div>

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
