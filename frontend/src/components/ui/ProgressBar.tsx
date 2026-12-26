import React from 'react';

interface Props {
  value: number;
  max?: number;
  tone?: 'accent' | 'info' | 'warning';
  height?: number;
  className?: string;
  ariaLabel?: string;
}

export const ProgressBar: React.FC<Props> = ({
  value,
  max = 100,
  tone = 'accent',
  height = 5,
  className = '',
  ariaLabel,
}) => {
  const pct = Math.max(0, Math.min(100, (value / Math.max(1, max)) * 100));
  return (
    <div
      className={`ui-progress-track ${className}`.trim()}
      style={{ height }}
      role={ariaLabel ? 'progressbar' : undefined}
      aria-label={ariaLabel}
      aria-valuemin={0}
      aria-valuemax={max}
      aria-valuenow={Math.round(value)}
    >
      <div
        className={`ui-progress-fill ui-progress-${tone}`}
        style={{ width: `${pct}%` }}
      />
    </div>
  );
};
