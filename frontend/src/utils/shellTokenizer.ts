import type { HighlightedToken } from '../api/types';

export const MAX_HIGHLIGHT_LENGTH = 2000;

const OPERATORS = new Set(['|', '||', '&&', ';', '>', '>>', '<', '2>', '2>>', '&>', '&>>']);

function isOperatorStart(ch: string): boolean {
  return ch === '|' || ch === '&' || ch === ';' || ch === '>' || ch === '<' || ch === '2';
}

function readOperator(line: string, i: number): string | null {
  const three = line.slice(i, i + 3);
  if (OPERATORS.has(three)) return three;
  const two = line.slice(i, i + 2);
  if (OPERATORS.has(two)) return two;
  const one = line[i];
  if (OPERATORS.has(one)) return one;
  return null;
}

/**
 * Lossless single-pass O(n) shell tokenizer for immediate 0ms syntax highlighting.
 * Always guarantees `tokens.map(t => t.text).join('') === line` so visible characters
 * never drift from or lag behind the underlying `<input>` value.
 */
export function tokenizeShellInput(line: string): HighlightedToken[] {
  if (!line) return [];
  if (line.length > MAX_HIGHLIGHT_LENGTH) {
    return [{ text: line, kind: 'argument' }];
  }

  const tokens: HighlightedToken[] = [];
  const len = line.length;
  let i = 0;
  let expectCommand = true;
  let sawSudo = false;

  while (i < len) {
    const ch = line[i];

    // Whitespace
    if (ch === ' ' || ch === '\t') {
      const start = i;
      while (i < len && (line[i] === ' ' || line[i] === '\t')) i += 1;
      tokens.push({ text: line.slice(start, i), kind: 'whitespace' });
      continue;
    }

    // Comment to end of line
    if (ch === '#' && (i === 0 || line[i - 1] === ' ' || line[i - 1] === '\t' || line[i - 1] === ';')) {
      tokens.push({ text: line.slice(i), kind: 'comment' });
      break;
    }

    // Redirections and logical operators
    if (isOperatorStart(ch)) {
      const prevBoundary = i === 0 || line[i - 1] === ' ' || line[i - 1] === '\t' || line[i - 1] === ';' || line[i - 1] === '|' || line[i - 1] === '&';
      const op = readOperator(line, i);
      if (op && (ch !== '2' || prevBoundary)) {
        tokens.push({ text: op, kind: 'operator' });
        i += op.length;
        if (op === '|' || op === '||' || op === '&&' || op === ';') {
          expectCommand = true;
          sawSudo = false;
        }
        continue;
      }
    }

    // Quoted string literal
    if (ch === "'" || ch === '"') {
      const quote = ch;
      const start = i;
      i += 1;
      while (i < len) {
        const c = line[i];
        if (quote === '"' && c === '\\' && i + 1 < len) {
          i += 2;
          continue;
        }
        if (c === quote) {
          i += 1;
          break;
        }
        i += 1;
      }
      tokens.push({ text: line.slice(start, i), kind: 'string' });
      expectCommand = false;
      continue;
    }

    // Variable expansion
    if (ch === '$') {
      const start = i;
      i += 1;
      if (i < len && line[i] === '{') {
        i += 1;
        while (i < len && line[i] !== '}') i += 1;
        if (i < len && line[i] === '}') i += 1;
      } else {
        while (i < len && /[A-Za-z0-9_?@#*]/.test(line[i])) i += 1;
      }
      tokens.push({ text: line.slice(start, i), kind: 'variable' });
      expectCommand = false;
      continue;
    }

    // Regular word token (preserving exact characters including backslash escapes)
    const start = i;
    while (i < len) {
      const c = line[i];
      if (c === ' ' || c === '\t' || c === "'" || c === '"' || c === '$') break;
      if (c === '|' || c === '&' || c === ';' || c === '>' || c === '<') break;
      if (c === '\\' && i + 1 < len) {
        i += 2;
        continue;
      }
      i += 1;
    }
    if (i === start) {
      i += 1;
    }
    const text = line.slice(start, i);

    if (expectCommand) {
      if (/^[A-Za-z_][A-Za-z0-9_]*=/.test(text)) {
        tokens.push({ text, kind: 'variable' });
      } else if (text === 'sudo' && !sawSudo) {
        tokens.push({ text, kind: 'command' });
        sawSudo = true;
      } else {
        tokens.push({ text, kind: 'command' });
        expectCommand = false;
      }
    } else if (text.startsWith('-') && text.length > 1) {
      tokens.push({ text, kind: 'flag' });
    } else if (
      text.startsWith('/') ||
      text.startsWith('./') ||
      text.startsWith('../') ||
      text.startsWith('~') ||
      text.includes('/')
    ) {
      tokens.push({ text, kind: 'path' });
    } else {
      tokens.push({ text, kind: 'argument' });
    }
  }

  return tokens;
}

/**
 * Checks whether a token array from the backend exactly reconstructs `input`
 * without allocating a concatenated copy.
 */
export function tokensMatchInput(tokens: HighlightedToken[] | undefined, input: string): boolean {
  if (!tokens) return false;
  if (input.length === 0) return tokens.length === 0;
  let offset = 0;
  for (let i = 0; i < tokens.length; i += 1) {
    const text = tokens[i].text;
    if (!input.startsWith(text, offset)) return false;
    offset += text.length;
  }
  return offset === input.length;
}

export interface SplitTokensAtCursor {
  before: HighlightedToken[];
  atChar: string | null;
  atKind: string | null;
  after: HighlightedToken[];
}

/**
 * Splits a lossless token list around a UTF-16 cursor offset so custom block/underline
 * carets preserve syntax highlighting across every token on the line.
 */
export function splitTokensAtCursor(
  tokens: HighlightedToken[],
  cursor: number,
): SplitTokensAtCursor {
  const before: HighlightedToken[] = [];
  const after: HighlightedToken[] = [];
  let atChar: string | null = null;
  let atKind: string | null = null;
  let offset = 0;
  const clamped = Math.max(0, cursor);

  for (let i = 0; i < tokens.length; i += 1) {
    const tok = tokens[i];
    const tokStart = offset;
    const tokEnd = offset + tok.text.length;
    offset = tokEnd;

    if (atChar !== null) {
      after.push(tok);
      continue;
    }

    if (tokEnd <= clamped) {
      before.push(tok);
      continue;
    }

    const localIdx = clamped - tokStart;
    if (localIdx > 0) {
      before.push({ text: tok.text.slice(0, localIdx), kind: tok.kind });
    }
    atChar = tok.text[localIdx] ?? null;
    atKind = tok.kind;
    if (localIdx + 1 < tok.text.length) {
      after.push({ text: tok.text.slice(localIdx + 1), kind: tok.kind });
    }
  }

  return { before, atChar, atKind, after };
}
