import React from 'react';

const ANSI_COLORS: Record<number, string> = {
  30: 'var(--ansi-black)',
  31: 'var(--ansi-red)',
  32: 'var(--ansi-green)',
  33: 'var(--ansi-yellow)',
  34: 'var(--ansi-blue)',
  35: 'var(--ansi-magenta)',
  36: 'var(--ansi-cyan)',
  37: 'var(--ansi-white)',
  90: 'var(--ansi-bright-black)',
  91: 'var(--ansi-bright-red)',
  92: 'var(--ansi-bright-green)',
  93: 'var(--ansi-bright-yellow)',
  94: 'var(--ansi-bright-blue)',
  95: 'var(--ansi-bright-magenta)',
  96: 'var(--ansi-bright-cyan)',
  97: 'var(--ansi-bright-white)',
};

interface SpanStyle {
  color?: string;
  bold?: boolean;
  dim?: boolean;
  underline?: boolean;
}

/** Parses standard ANSI SGR escape sequences into theme-aware styled React spans. */
export function renderAnsi(text: string): React.ReactNode[] {
  if (!text) return [];
  const esc = String.fromCharCode(0x1b);
  if (text.indexOf(`${esc}[`) === -1) {
    return [text];
  }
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
