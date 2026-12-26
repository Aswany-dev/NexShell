import React from 'react';

interface Props {
  icon: React.ReactNode;
  title: string;
  description: string;
  action?: React.ReactNode;
  compact?: boolean;
}

export const EmptyState: React.FC<Props> = ({
  icon,
  title,
  description,
  action,
  compact = false,
}) => (
  <div className={`ui-empty-state ${compact ? 'is-compact' : ''}`}>
    <div className="ui-empty-icon" aria-hidden="true">
      {icon}
    </div>
    <div className="ui-empty-title">{title}</div>
    <p className="ui-empty-desc">{description}</p>
    {action && <div className="ui-empty-action">{action}</div>}
  </div>
);
