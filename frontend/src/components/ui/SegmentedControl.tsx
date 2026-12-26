import React from 'react';
import { motion } from 'motion/react';

export interface SegmentOption<T extends string> {
  value: T;
  label: React.ReactNode;
  title?: string;
}

interface Props<T extends string> {
  value: T;
  options: SegmentOption<T>[];
  onChange: (value: T) => void;
  ariaLabel: string;
  layoutGroupId: string;
  size?: 'xs' | 'sm';
  className?: string;
}

export function SegmentedControl<T extends string>({
  value,
  options,
  onChange,
  ariaLabel,
  layoutGroupId,
  size = 'sm',
  className = '',
}: Props<T>) {
  return (
    <div
      className={`ui-segment ui-segment-${size} ${className}`.trim()}
      role="group"
      aria-label={ariaLabel}
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            className={`ui-segment-btn ${active ? 'is-active' : ''}`}
            aria-pressed={active}
            title={opt.title}
            onClick={() => onChange(opt.value)}
          >
            {active && (
              <motion.span
                layoutId={layoutGroupId}
                className="ui-segment-indicator"
                transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
              />
            )}
            <span className="ui-segment-label">{opt.label}</span>
          </button>
        );
      })}
    </div>
  );
}
