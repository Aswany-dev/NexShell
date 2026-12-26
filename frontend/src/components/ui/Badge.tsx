import React from 'react';

export type BadgeTone = 'neutral' | 'accent' | 'info' | 'warning' | 'danger';

interface Props {
  tone?: BadgeTone;
  mono?: boolean;
  className?: string;
  children: React.ReactNode;
  title?: string;
}

export const Badge: React.FC<Props> = ({
  tone = 'neutral',
  mono = false,
  className = '',
  children,
  title,
}) => (
  <span
    className={`ui-badge ui-badge-${tone} ${mono ? 'mono' : ''} ${className}`.trim()}
    title={title}
  >
    {children}
  </span>
);
