export type BashTokenKind =
  | 'plain'
  | 'comment'
  | 'shebang'
  | 'keyword'
  | 'string'
  | 'variable'
  | 'builtin'
  | 'operator'
  | 'number';

export interface BashToken {
  kind: BashTokenKind;
  text: string;
}

export interface BashLintIssue {
  line: number;
  severity: 'error' | 'warning';
  message: string;
}

const KEYWORDS = new Set([
  'if',
  'then',
  'elif',
  'else',
  'fi',
  'for',
  'while',
  'until',
  'do',
  'done',
  'in',
  'case',
  'esac',
  'function',
  'local',
  'return',
  'exit',
  'export',
]);

const BUILTINS = new Set([
  'echo',
  'printf',
  'read',
  'test',
  'cd',
  'pwd',
  'ls',
  'cat',
  'grep',
  'sed',
  'awk',
  'wc',
  'sort',
  'uniq',
  'head',
  'tail',
  'mkdir',
  'cp',
  'mv',
  'rm',
  'touch',
  'chmod',
  'chown',
  'tar',
  'source',
  'shift',
]);

/** Tokenizes a single Bash line into React-safe spans without using dangerouslySetInnerHTML. */
export function tokenizeBashLine(line: string): BashToken[] {
  if (line.startsWith('#!')) {
    return [{ kind: 'shebang', text: line }];
  }
  const tokens: BashToken[] = [];
  let i = 0;
  const len = line.length;

  while (i < len) {
    const ch = line[i];

    // Comment
    if (ch === '#' && (i === 0 || /\s|;/.test(line[i - 1]))) {
      tokens.push({ kind: 'comment', text: line.slice(i) });
      break;
    }

    // Single-quoted literal string
    if (ch === "'") {
      let end = i + 1;
      while (end < len && line[end] !== "'") end += 1;
      if (end < len) end += 1;
      tokens.push({ kind: 'string', text: line.slice(i, end) });
      i = end;
      continue;
    }

    // Double-quoted string (highlight inner $VARS separately)
    if (ch === '"') {
      let buf = '"';
      i += 1;
      while (i < len) {
        const c = line[i];
        if (c === '\\' && i + 1 < len) {
          buf += line.slice(i, i + 2);
          i += 2;
          continue;
        }
        if (c === '$') {
          if (buf) {
            tokens.push({ kind: 'string', text: buf });
            buf = '';
          }
          const vEnd = scanVar(line, i);
          tokens.push({ kind: 'variable', text: line.slice(i, vEnd) });
          i = vEnd;
          continue;
        }
        buf += c;
        i += 1;
        if (c === '"') break;
      }
      if (buf) tokens.push({ kind: 'string', text: buf });
      continue;
    }

    // Variable expansion
    if (ch === '$') {
      const vEnd = scanVar(line, i);
      tokens.push({ kind: 'variable', text: line.slice(i, vEnd) });
      i = vEnd;
      continue;
    }

    // Operators / redirections / brackets
    if ('|&;<>()[]{}'.includes(ch)) {
      let end = i + 1;
      if (
        end < len &&
        ((ch === '|' && line[end] === '|') ||
          (ch === '&' && line[end] === '&') ||
          (ch === '>' && line[end] === '>'))
      ) {
        end += 1;
      }
      tokens.push({ kind: 'operator', text: line.slice(i, end) });
      i = end;
      continue;
    }

    // Whitespace
    if (/\s/.test(ch)) {
      let end = i + 1;
      while (end < len && /\s/.test(line[end])) end += 1;
      tokens.push({ kind: 'plain', text: line.slice(i, end) });
      i = end;
      continue;
    }

    // Word / identifier / number
    let end = i + 1;
    while (end < len && !/[\s|&;<>()[\]{}"'$]/.test(line[end])) {
      end += 1;
    }
    const word = line.slice(i, end);
    if (/^\d+$/.test(word)) {
      tokens.push({ kind: 'number', text: word });
    } else if (KEYWORDS.has(word)) {
      tokens.push({ kind: 'keyword', text: word });
    } else if (BUILTINS.has(word)) {
      tokens.push({ kind: 'builtin', text: word });
    } else if (word.includes('=') && /^[A-Za-z_][A-Za-z0-9_]*=/.test(word)) {
      const eq = word.indexOf('=');
      tokens.push({ kind: 'variable', text: word.slice(0, eq) });
      tokens.push({ kind: 'operator', text: '=' });
      if (eq + 1 < word.length) {
        tokens.push({ kind: 'plain', text: word.slice(eq + 1) });
      }
    } else {
      tokens.push({ kind: 'plain', text: word });
    }
    i = end;
  }

  return tokens;
}

function scanVar(line: string, start: number): number {
  let i = start + 1;
  if (i >= line.length) return i;
  if (line[i] === '{') {
    i += 1;
    while (i < line.length && line[i] !== '}') i += 1;
    return i < line.length ? i + 1 : i;
  }
  if ('?$#@!*0123456789-'.includes(line[i])) {
    return i + 1;
  }
  while (i < line.length && /[A-Za-z0-9_]/.test(line[i])) i += 1;
  return i;
}

/** Lightweight static linter catching common beginner Bash errors in real time. */
export function lintBashScript(code: string): BashLintIssue[] {
  const issues: BashLintIssue[] = [];
  const lines = code.split('\n');

  if (lines.length > 0 && lines[0].trim().length > 0 && !lines[0].trim().startsWith('#!')) {
    issues.push({
      line: 1,
      severity: 'warning',
      message: 'Missing shebang (add #!/bin/bash on line 1).',
    });
  }

  let ifDepth = 0;
  let loopDepth = 0;
  let caseDepth = 0;

  for (let idx = 0; idx < lines.length; idx += 1) {
    const lineNo = idx + 1;
    const raw = lines[idx];
    const trimmed = raw.trim();
    if (!trimmed || trimmed.startsWith('#')) continue;

    // Assignment with spaces around '=' e.g. FOO = bar
    if (/^[A-Za-z_][A-Za-z0-9_]*\s+=\s*\S/.test(trimmed) || /^[A-Za-z_][A-Za-z0-9_]*=\s+\S/.test(trimmed)) {
      issues.push({
        line: lineNo,
        severity: 'error',
        message: 'Spaces are not allowed around "=" in Bash variable assignments.',
      });
    }

    // Missing spaces inside [ ... ]
    if (/(?:^|\s)\[[^\s\]]/.test(trimmed) || /[^\s[]\](?:;|$|\s)/.test(trimmed)) {
      if (!trimmed.includes('[[')) {
        issues.push({
          line: lineNo,
          severity: 'error',
          message: 'Add spaces inside test brackets: [ condition ].',
        });
      }
    }

    // Unclosed quote check on single line (ignoring escaped quotes)
    let quote: string | null = null;
    for (let c = 0; c < raw.length; c += 1) {
      const ch = raw[c];
      if (quote === '"') {
        if (ch === '\\') {
          c += 1;
        } else if (ch === '"') {
          quote = null;
        }
      } else if (quote === "'") {
        if (ch === "'") quote = null;
      } else if (ch === '#') {
        if (c === 0 || /\s|;/.test(raw[c - 1])) break;
      } else if (ch === '"' || ch === "'") {
        quote = ch;
      }
    }
    if (quote !== null) {
      issues.push({
        line: lineNo,
        severity: 'error',
        message: `Unclosed quote (${quote}) on this line.`,
      });
    }

    // Track basic block balance
    const stripped = trimmed.replace(/"(?:\\.|[^"\\])*"|'[^']*'/g, '').split('#')[0];
    if (/\bif\b/.test(stripped)) ifDepth += 1;
    if (/\bfi\b/.test(stripped)) ifDepth -= 1;
    if (/\b(?:for|while|until)\b/.test(stripped)) loopDepth += 1;
    if (/\bdone\b/.test(stripped)) loopDepth -= 1;
    if (/\bcase\b/.test(stripped)) caseDepth += 1;
    if (/\besac\b/.test(stripped)) caseDepth -= 1;
  }

  if (ifDepth !== 0) {
    issues.push({
      line: lines.length,
      severity: 'error',
      message: ifDepth > 0 ? 'Unclosed "if" block (missing "fi").' : 'Unexpected "fi" without matching "if".',
    });
  }
  if (loopDepth !== 0) {
    issues.push({
      line: lines.length,
      severity: 'error',
      message: loopDepth > 0 ? 'Unclosed loop block (missing "done").' : 'Unexpected "done" without matching loop.',
    });
  }
  if (caseDepth !== 0) {
    issues.push({
      line: lines.length,
      severity: 'error',
      message: caseDepth > 0 ? 'Unclosed "case" block (missing "esac").' : 'Unexpected "esac" without matching "case".',
    });
  }

  return issues;
}
