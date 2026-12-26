import React from 'react';

interface Props {
  size?: number;
  className?: string;
}

/** Crisp geometric NexShell application emblem designed for small rails through hero views. */
export const BrandMark: React.FC<Props> = ({ size = 24, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 64 64"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
    className={className}
    aria-hidden="true"
  >
    <rect
      x="3"
      y="3"
      width="58"
      height="58"
      rx="15"
      fill="#0f141c"
      stroke="rgba(255,255,255,0.14)"
      strokeWidth="2"
    />
    <rect
      x="7"
      y="7"
      width="50"
      height="50"
      rx="11"
      stroke="var(--accent, #10b981)"
      strokeOpacity="0.28"
      strokeWidth="1.25"
    />
    <path
      d="M19 23.5L29.5 32L19 40.5"
      stroke="var(--accent, #10b981)"
      strokeWidth="4.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <path
      d="M34 40.5H45"
      stroke="#e6edf3"
      strokeWidth="4.5"
      strokeLinecap="round"
    />
  </svg>
);
