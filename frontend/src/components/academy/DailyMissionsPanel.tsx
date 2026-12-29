import React, { useEffect, useState } from 'react';
import {
  CalendarCheck,
  CheckCircle2,
  Clock,
  Flame,
  Lightbulb,
  Play,
  Zap,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type { DailyMissionsSnapshot } from '../../api/types';
import { useI18n } from '../../i18n/context';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { RichText } from '../ui/RichText';

interface Props {
  compact?: boolean;
  onStartMission: (missionId: string) => void;
  refreshKey?: number;
}

function diffTone(diff: string): 'accent' | 'warning' | 'danger' | 'neutral' {
  const d = diff.toLowerCase();
  if (d === 'beginner') return 'accent';
  if (d === 'intermediate') return 'warning';
  if (d === 'advanced') return 'danger';
  return 'neutral';
}

export const DailyMissionsPanel: React.FC<Props> = ({
  compact = false,
  onStartMission,
  refreshKey = 0,
}) => {
  const { t, translateDifficulty } = useI18n();
  const [snapshot, setSnapshot] = useState<DailyMissionsSnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await api.getDailyMissions();
        if (!cancelled) {
          setSnapshot(data);
          setError(null);
        }
      } catch (err) {
        if (!cancelled) setError(String(err));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [refreshKey]);

  if (error) {
    return (
      <section className="dm-panel" aria-label={t('mission.title')}>
        <div className="dm-empty">{error}</div>
      </section>
    );
  }

  if (!snapshot) {
    return (
      <section className="dm-panel" aria-label={t('mission.title')}>
        <div className="dm-empty">{t('mission.loading')}</div>
      </section>
    );
  }

  return (
    <section
      className={`dm-panel ${compact ? 'is-compact' : ''}`}
      aria-label={t('mission.title')}
    >
      <div className="dm-header">
        <div>
          <div className="dm-title">
            <CalendarCheck size={compact ? 15 : 17} />
            <span>{t('mission.title')}</span>
            <Badge tone="neutral">{snapshot.date}</Badge>
          </div>
          {!compact && <p className="dm-subtitle">{t('mission.subtitle')}</p>}
        </div>

        <div className="dm-stats tabular">
          <Badge tone={snapshot.completed_today_count === snapshot.missions.length ? 'accent' : 'neutral'}>
            {snapshot.completed_today_count}/{snapshot.missions.length} {t('mission.today')}
          </Badge>
          <Badge tone="warning">
            <Flame size={11} /> {snapshot.mission_streak}d {t('mission.streak')}
          </Badge>
        </div>
      </div>

      <div className={`dm-grid ${compact ? 'is-compact' : ''}`}>
        {snapshot.missions.map((m) => (
          <article
            key={m.id}
            className={`dm-card ${m.completed_today ? 'is-done' : ''}`}
          >
            <div className="dm-card-top">
              <div className="dm-card-badges">
                <Badge tone={diffTone(m.difficulty)}>
                  {translateDifficulty(m.difficulty)}
                </Badge>
                <Badge tone="neutral">{m.category}</Badge>
              </div>
              <span className="dm-xp tabular">
                +{m.xp} XP
              </span>
            </div>

            <div className="dm-card-title">
              {m.completed_today && <CheckCircle2 size={14} className="dm-done-icon" />}
              <span>{m.title}</span>
            </div>

            <p className="dm-card-prompt">
              <RichText text={compact ? m.scenario_context : m.prompt} />
            </p>

            {m.needs_intro_brief && !m.completed_today && (
              <div className="dm-brief">
                <Lightbulb size={12} />
                <span>
                  <strong>{t('mission.primer')}:</strong>{' '}
                  <RichText text={m.concept_brief} />
                </span>
              </div>
            )}

            <div className="dm-card-foot">
              <span className="dm-speed tabular">
                <Clock size={11} /> ≤ {m.target_secs}s · <Zap size={11} /> +{m.bonus_xp} XP
              </span>
              <Button
                variant={m.completed_today ? 'secondary' : 'primary'}
                size="xs"
                onClick={() => onStartMission(m.id)}
              >
                <Play size={11} />
                {m.completed_today ? t('mission.replay') : t('mission.start')}
              </Button>
            </div>
          </article>
        ))}
      </div>
    </section>
  );
};
