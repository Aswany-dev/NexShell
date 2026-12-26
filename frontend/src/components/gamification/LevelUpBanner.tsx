import React, { useEffect } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { ArrowUpRight, Award, X } from 'lucide-react';
import { useI18n } from '../../i18n/context';

export interface LevelUpEvent {
  id: number;
  level: number;
  levelTitle: string;
  xpEarned: number;
  totalXp: number;
  unlockedHint: string;
}

interface Props {
  event: LevelUpEvent | null;
  onDismiss: () => void;
  onOpenProgress: () => void;
}

export const LevelUpBanner: React.FC<Props> = ({ event, onDismiss, onOpenProgress }) => {
  const { t } = useI18n();

  useEffect(() => {
    if (!event) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onDismiss();
    };
    window.addEventListener('keydown', onKey);
    const timer = window.setTimeout(onDismiss, 6500);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.clearTimeout(timer);
    };
  }, [event, onDismiss]);

  return (
    <div className="levelup-anchor">
      <AnimatePresence>
        {event && (
          <motion.div
            key={event.id}
            initial={{ opacity: 0, y: -16, scale: 0.97 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -12, scale: 0.97 }}
            transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
            className="levelup-banner"
            role="status"
            aria-live="polite"
          >
            <div className="levelup-badge" aria-hidden="true">
              <Award size={18} strokeWidth={1.8} />
            </div>
            <div className="levelup-body">
              <div className="levelup-kicker">
                {t('levelup.title')} · {event.xpEarned > 0 ? `+${event.xpEarned} XP` : `${event.totalXp} XP`}
              </div>
              <div className="levelup-heading">
                Level {event.level} — <span>{event.levelTitle}</span>
              </div>
              <div className="levelup-sub">{event.unlockedHint}</div>
            </div>
            <div className="levelup-actions">
              <button
                type="button"
                className="ui-btn ui-btn-subtle ui-btn-xs"
                onClick={() => {
                  onDismiss();
                  onOpenProgress();
                }}
              >
                {t('levelup.viewProgress')} <ArrowUpRight size={12} />
              </button>
              <button
                type="button"
                className="ui-icon-close"
                onClick={onDismiss}
                aria-label="Dismiss level-up notification"
              >
                <X size={14} />
              </button>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
};
