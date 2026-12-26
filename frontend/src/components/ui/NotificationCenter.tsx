import React from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { Award, CheckCircle2, AlertTriangle, Info, Sparkles, X } from 'lucide-react';

export type NotificationKind =
  | 'info'
  | 'success'
  | 'warning'
  | 'error'
  | 'achievement'
  | 'milestone';

export interface AppNotification {
  id: number;
  kind: NotificationKind;
  title: string;
  description?: string;
  badge?: string;
}

interface Props {
  items: AppNotification[];
  onDismiss: (id: number) => void;
}

function NotificationIcon({ kind }: { kind: NotificationKind }) {
  switch (kind) {
    case 'achievement':
      return <Award size={15} strokeWidth={1.75} />;
    case 'milestone':
      return <Sparkles size={15} strokeWidth={1.75} />;
    case 'success':
      return <CheckCircle2 size={15} strokeWidth={1.75} />;
    case 'warning':
    case 'error':
      return <AlertTriangle size={15} strokeWidth={1.75} />;
    default:
      return <Info size={15} strokeWidth={1.75} />;
  }
}

export const NotificationCenter: React.FC<Props> = ({ items, onDismiss }) => (
  <div className="toast-stack" role="status" aria-live="polite" aria-label="Notifications">
    <AnimatePresence initial={false}>
      {items.map((n) => (
        <motion.div
          key={n.id}
          initial={{ opacity: 0, y: 12, scale: 0.98 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: 8, scale: 0.97 }}
          transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
          className={`ui-toast ui-toast-${n.kind}`}
        >
          <span className="ui-toast-icon" aria-hidden="true">
            <NotificationIcon kind={n.kind} />
          </span>
          <div className="ui-toast-content">
            <div className="ui-toast-title-row">
              <span className="ui-toast-title">{n.title}</span>
              {n.badge && <span className="ui-badge ui-badge-accent">{n.badge}</span>}
            </div>
            {n.description && <div className="ui-toast-desc">{n.description}</div>}
          </div>
          <button
            type="button"
            className="ui-toast-close"
            onClick={() => onDismiss(n.id)}
            aria-label="Dismiss notification"
          >
            <X size={13} />
          </button>
        </motion.div>
      ))}
    </AnimatePresence>
  </div>
);
