import React from 'react';

const ANSI_COLORS: Record<number, string> = {
  30: '#475569',
  31: '#f87171',
  32: '#34d399',
  33: '#fbbf24',
  34: '#60a5fa',
  35: '#c084fc',
  36: '#22d3ee',
  37: '#e2e8f0',
  90: '#64748b',
  91: '#fca5a5',
  92: '#6ee7b7',
  93: '#fde68a',
  94: '#93c5fd',
  95: '#d8b4fe',
  96: '#67e8f9',
  97: '#f8fafc',
};

interface SpanStyle {
  color?: string;
  bold?: boolean;
  dim?: boolean;
  underline?: boolean;
}

/** Parses standard ANSI SGR escape sequences into crisp styled React spans. */
export function renderAnsi(text: string): React.ReactNode[] {
  const esc = String.fromCharCode(0x1b);
  const regex = new RegExp(`${esc}\\[([0-9;]*)m`, 'g');
  const nodes: React.ReactNode[] = [];
  let lastIndex = 0;
  let style: SpanStyle = {};
  let match: RegExpExecArray | null;
  let key = 0;

  while ((match = regex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      const chunk = text.slice(lastIndex, match.index);
      nodes.push(
        <span
          key={key++}
          style={{
            color: style.color,
            fontWeight: style.bold ? 700 : undefined,
            opacity: style.dim ? 0.65 : undefined,
            textDecoration: style.underline ? 'underline' : undefined,
          }}
        >
          {chunk}
        </span>,
      );
    }
    const codes = match[1]
      ? match[1].split(';').map((c) => Number(c || 0))
      : [0];
    for (const code of codes) {
      if (code === 0) {
        style = {};
      } else if (code === 1) {
        style = { ...style, bold: true };
      } else if (code === 2) {
        style = { ...style, dim: true };
      } else if (code === 4) {
        style = { ...style, underline: true };
      } else if (ANSI_COLORS[code]) {
        style = { ...style, color: ANSI_COLORS[code] };
      } else if (code === 39) {
        style = { ...style, color: undefined };
      }
    }
    lastIndex = regex.lastIndex;
  }

  if (lastIndex < text.length) {
    const tail = text.slice(lastIndex);
    nodes.push(
      <span
        key={key}
        style={{
          color: style.color,
          fontWeight: style.bold ? 700 : undefined,
          opacity: style.dim ? 0.65 : undefined,
          textDecoration: style.underline ? 'underline' : undefined,
        }}
      >
        {tail}
      </span>,
    );
  }

  return nodes;
}
