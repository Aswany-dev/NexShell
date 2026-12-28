import type { ActiveLab, AssistantMode, TerminalMode } from '../api/types';

export interface MismatchFeedback {
  severity: 'typo' | 'hint';
  message: string;
  expectedToken?: string;
}

export interface TokenGloss {
  token: string;
  role: 'command' | 'flag' | 'operator' | 'path' | 'argument' | 'privilege';
  meaning: string;
}

export interface CommandConceptGuide {
  command: string;
  tokens: TokenGloss[];
  whyUseIt: string;
}

export interface GuidanceState {
  targetCommand: string | null;
  stepIndex: number;
  totalSteps: number;
  /** Characters to render transparently immediately after the user's current input. */
  ghostSuffix: string | null;
  /** Next token chunk inserted when user presses Tab (never executes!). */
  tabAcceptValue: string | null;
  /** Syntax skeleton shown in Assisted mode. */
  syntaxSkeleton: string | null;
  isGuidedGhost: boolean;
  mismatchFeedback: MismatchFeedback | null;
  conceptGuide: CommandConceptGuide | null;
}

const COMMAND_GLOSS: Record<string, { short: string; why: string }> = {
  sudo: { short: 'Run as superuser (root)', why: 'Grants elevated permissions for system files, services, and packages.' },
  mkdir: { short: 'Make Directory', why: 'Creates a new folder inside the current location (or nested paths with -p).' },
  cd: { short: 'Change Directory', why: 'Moves your shell session to another folder using an absolute (/...) or relative path.' },
  pwd: { short: 'Print Working Directory', why: 'Shows the exact absolute path of the folder you are currently inside.' },
  ls: { short: 'List Directory Contents', why: 'Inspects files and folders here; add -l for details and -a for hidden dotfiles.' },
  touch: { short: 'Create Empty File', why: 'Creates a new empty file immediately or updates an existing file timestamp.' },
  cat: { short: 'Concatenate & Print File', why: 'Reads and displays the full contents of a text file inside the terminal.' },
  echo: { short: 'Print Text or Variable', why: 'Displays text or writes content into files when paired with redirection (> or >>).' },
  cp: { short: 'Copy Files or Folders', why: 'Duplicates files without removing the original; use -r for folders.' },
  mv: { short: 'Move or Rename', why: 'Moves items to a new location or renames them in place.' },
  rm: { short: 'Remove Files or Folders', why: 'Deletes files permanently (use -r carefully for directories).' },
  chmod: { short: 'Change File Mode', why: 'Controls Read (4), Write (2), and Execute (1) permissions for owner, group, and others.' },
  chown: { short: 'Change Owner', why: 'Updates which user and group own a file or directory.' },
  grep: { short: 'Search Text Pattern', why: 'Filters lines matching a search pattern from a file or piped command output.' },
  find: { short: 'Search Filesystem', why: 'Locates files and directories recursively by name, type, size, or permissions.' },
  head: { short: 'View Top Lines', why: 'Prints the first lines of a file without flooding your screen.' },
  tail: { short: 'View Last Lines', why: 'Reads the latest lines at the end of logs and text files.' },
  wc: { short: 'Word & Line Count', why: 'Counts lines (-l), words (-w), or bytes (-c) in files or piped output.' },
  sort: { short: 'Sort Lines', why: 'Orders lines alphabetically or numerically (-n), often before uniq.' },
  uniq: { short: 'Filter Duplicate Lines', why: 'Collapses or counts (-c) repeated adjacent lines in sorted input.' },
  cut: { short: 'Extract Columns', why: 'Slices delimited text fields (like CSV or /etc/passwd) by separator (-d) and field (-f).' },
  sed: { short: 'Stream Editor', why: 'Finds and replaces text patterns across files or streams.' },
  awk: { short: 'Column Processor', why: 'Parses structured rows and prints or computes fields like $1 and $9.' },
  tr: { short: 'Translate Characters', why: 'Converts or deletes characters read from standard input.' },
  xargs: { short: 'Build Arguments', why: 'Turns piped stdin tokens into command arguments for another tool.' },
  tee: { short: 'Split Output', why: 'Shows stdout on screen while simultaneously saving it to a file.' },
  diff: { short: 'Compare Files', why: 'Highlights exact differences between two files (use -u for unified patches).' },
  whoami: { short: 'Print Current User', why: 'Confirms which Linux account you are currently logged in as.' },
  hostname: { short: 'Print Host Name', why: 'Verifies which machine you are connected to before making changes.' },
  date: { short: 'Show System Date', why: 'Prints or formats the current system date and clock.' },
  id: { short: 'Print User IDs', why: 'Displays numeric UID, GID, and group memberships.' },
  man: { short: 'Manual Page', why: 'Reads built-in offline documentation and flags for any command.' },
  ln: { short: 'Create Link', why: 'Creates a symbolic shortcut (-s) pointing to another file or directory.' },
  readlink: { short: 'Resolve Symlink', why: 'Shows the real destination path behind a symbolic link.' },
  file: { short: 'Detect File Type', why: 'Inspects file contents to identify scripts, text, or binaries.' },
  tree: { short: 'Directory Tree', why: 'Visualizes nested folders and files as an indented hierarchy.' },
  ps: { short: 'Process Status', why: 'Lists active running processes with PID, user, CPU, and memory.' },
  top: { short: 'Live Task Overview', why: 'Summarizes active processes, CPU, and memory utilization.' },
  kill: { short: 'Send Process Signal', why: 'Stops or signals a running process by PID (SIGTERM by default).' },
  systemctl: { short: 'Systemd Service Control', why: 'Starts, stops, enables, or inspects background system services.' },
  journalctl: { short: 'View Service Logs', why: 'Reads structured daemon logs filtered by unit (-u).' },
  df: { short: 'Disk Free Space', why: 'Checks mounted filesystem capacity and remaining free space.' },
  du: { short: 'Disk Usage', why: 'Measures how much space a file or directory consumes.' },
  tar: { short: 'Archive Files', why: 'Bundles (-c), extracts (-x), or lists (-t) compressed .tar.gz archives.' },
  gzip: { short: 'Compress File', why: 'Compresses a file in place into a smaller .gz archive.' },
  apt: { short: 'Package Manager (Debian/Ubuntu)', why: 'Searches, installs, updates, and removes software packages.' },
  pacman: { short: 'Package Manager (Arch)', why: 'Installs, searches, and queries software packages on Arch Linux.' },
  dnf: { short: 'Package Manager (Fedora)', why: 'Installs, searches, and manages RPM packages on Fedora.' },
  ss: { short: 'Socket Statistics', why: 'Lists listening TCP/UDP network ports and connections.' },
  curl: { short: 'HTTP Request Client', why: 'Fetches API responses or inspects HTTP headers (-I).' },
  ssh: { short: 'Secure Shell', why: 'Connects securely to a remote Linux host over the network.' },
  nmap: { short: 'Lab Port Scanner', why: 'Discovers open TCP ports on authorized simulated lab targets.' },
  export: { short: 'Export Env Variable', why: 'Shares an environment variable with commands and scripts launched next.' },
  alias: { short: 'Create Command Shortcut', why: 'Defines a shorter reusable name for a frequently typed command.' },
  bash: { short: 'Run Bash Script', why: 'Interprets and executes shell script files line by line.' },
  which: { short: 'Locate Command', why: 'Shows the executable path the shell runs for a command name.' },
  test: { short: 'Evaluate Condition', why: 'Checks file existence or values to drive conditional && / || logic.' },
};

const FLAG_GLOSS: Record<string, Record<string, string>> = {
  mkdir: { '-p': 'Create missing parent folders automatically' },
  ls: { '-l': 'Long detailed view', '-a': 'Include hidden dotfiles', '-la': 'Long view + hidden dotfiles', '-lh': 'Long view + readable sizes', '-h': 'Human-readable sizes' },
  cp: { '-r': 'Copy directories recursively' },
  rm: { '-r': 'Delete directories recursively', '-rf': 'Force recursive deletion', '-f': 'Ignore missing files' },
  ln: { '-s': 'Create a symbolic (soft) link' },
  tail: { '-n': 'Number of trailing lines to show' },
  head: { '-n': 'Number of leading lines to show' },
  wc: { '-l': 'Count lines' },
  tar: { '-czf': 'Create gzip archive file', '-xzf': 'Extract gzip archive file', '-tzf': 'List archive contents', '-C': 'Target extraction directory' },
  df: { '-h': 'Human-readable GB/MB units' },
  du: { '-sh': 'Single total in readable units' },
  sort: { '-rn': 'Sort numerically, highest first' },
  uniq: { '-c': 'Count repeated lines' },
  grep: { '-i': 'Case-insensitive match', '-r': 'Recursive folder search', '-rn': 'Recursive + line numbers', '-oE': 'Print only regex matches' },
  cut: { '-d:': 'Split fields on colon', '-d,': 'Split fields on comma', '-f1': 'Select first column' },
  diff: { '-u': 'Unified readable patch format' },
  sed: { '-i': 'Edit the file in place' },
  awk: { '-F,': 'Use comma as field separator' },
  ss: { '-tuln': 'Listening TCP/UDP numeric ports' },
  curl: { '-I': 'Fetch HTTP response headers only' },
  journalctl: { '-u': 'Filter by systemd unit name' },
  kill: { '-l': 'List available signal names', '-9': 'Force kill (SIGKILL)' },
  find: { '-name': 'Match filename pattern', '-type': 'Filter file (f) or dir (d)', '-perm': 'Match permission mode', '-empty': 'Match zero-byte files' },
  chmod: { '+x': 'Add execute permission' },
  xargs: { '-n': 'Max arguments per command call' },
};

function tokenizeShellPreview(cmd: string): string[] {
  const out: string[] = [];
  let cur = '';
  let quote: string | null = null;
  for (let i = 0; i < cmd.length; i += 1) {
    const ch = cmd[i];
    if (quote) {
      cur += ch;
      if (ch === quote) quote = null;
    } else if (ch === '"' || ch === "'") {
      quote = ch;
      cur += ch;
    } else if (/\s/.test(ch)) {
      if (cur) {
        out.push(cur);
        cur = '';
      }
    } else if (ch === '|' || ch === ';' || ch === '>' || ch === '<' || (ch === '&' && cmd[i + 1] === '&')) {
      if (cur) {
        out.push(cur);
        cur = '';
      }
      if ((ch === '>' || ch === '|' || ch === '&') && cmd[i + 1] === ch) {
        out.push(ch + ch);
        i += 1;
      } else {
        out.push(ch);
      }
    } else {
      cur += ch;
    }
  }
  if (cur) out.push(cur);
  return out;
}

function levenshtein(a: string, b: string): number {
  if (a === b) return 0;
  const m = a.length;
  const n = b.length;
  if (m === 0) return n;
  if (n === 0) return m;
  if (Math.abs(m - n) > 2 || m > 64 || n > 64) return 99;
  const dp = Array.from({ length: m + 1 }, () => new Array<number>(n + 1).fill(0));
  for (let i = 0; i <= m; i += 1) dp[i][0] = i;
  for (let j = 0; j <= n; j += 1) dp[0][j] = j;
  for (let i = 1; i <= m; i += 1) {
    for (let j = 1; j <= n; j += 1) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      dp[i][j] = Math.min(dp[i - 1][j] + 1, dp[i][j - 1] + 1, dp[i - 1][j - 1] + cost);
    }
  }
  return dp[m][n];
}

function buildSyntaxSkeleton(cmd: string): string {
  const toks = tokenizeShellPreview(cmd);
  if (toks.length === 0) return cmd;
  return toks
    .map((tok, i) => {
      if (i === 0 || tok === 'sudo' || tok === '|' || tok === '&&' || tok === '||' || tok === '>' || tok === '>>' || tok === '2>') {
        return tok;
      }
      if (tok.startsWith('-') || tok.startsWith('+')) return tok;
      if (tok.startsWith('/') || tok.startsWith('~/') || tok.startsWith('~')) return '<path>';
      if (/^\d{3,4}$/.test(tok)) return '<mode>';
      if (/^https?:\/\//.test(tok)) return '<url>';
      return '<value>';
    })
    .join(' ');
}

export function explainCommandContext(cmd: string): CommandConceptGuide | null {
  const trimmed = cmd.trim();
  if (!trimmed) return null;
  const toks = tokenizeShellPreview(trimmed);
  if (toks.length === 0) return null;

  const hasPipe = toks.includes('|');
  const hasRedirect = toks.some((t) => t === '>' || t === '>>' || t === '2>');
  let currentCmd = toks[0];
  let primaryCmd = currentCmd === 'sudo' && toks[1] ? toks[1] : currentCmd;
  let posArgIdx = 0;

  const tokens: TokenGloss[] = toks.slice(0, 7).map((tok, idx) => {
    if (tok === '|') {
      currentCmd = '';
      posArgIdx = 0;
      return { token: '|', role: 'operator', meaning: 'Pipe stdout into next command' };
    }
    if (tok === '&&') {
      currentCmd = '';
      posArgIdx = 0;
      return { token: '&&', role: 'operator', meaning: 'Run next if previous succeeds' };
    }
    if (tok === '||') {
      currentCmd = '';
      posArgIdx = 0;
      return { token: '||', role: 'operator', meaning: 'Run next if previous fails' };
    }
    if (tok === '>') return { token: '>', role: 'operator', meaning: 'Write output to file (overwrite)' };
    if (tok === '>>') return { token: '>>', role: 'operator', meaning: 'Append output to file' };
    if (tok === '2>') return { token: '2>', role: 'operator', meaning: 'Redirect errors to file' };
    if (tok === 'sudo') return { token: 'sudo', role: 'privilege', meaning: 'Run with admin (root) access' };

    if (!currentCmd || idx === 0 || (idx === 1 && toks[0] === 'sudo')) {
      currentCmd = tok;
      if (idx === 0 || (idx === 1 && toks[0] === 'sudo')) primaryCmd = tok;
      const g = COMMAND_GLOSS[tok];
      return { token: tok, role: 'command', meaning: g ? g.short : 'Shell command' };
    }

    if ((tok.startsWith('-') && tok.length > 1) || tok === '+x') {
      const fMap = FLAG_GLOSS[currentCmd] || {};
      const keyMatch = fMap[tok] || fMap[tok.slice(0, 2)] || 'Option flag';
      return { token: tok, role: 'flag', meaning: keyMatch };
    }

    posArgIdx += 1;
    if (currentCmd === 'mkdir') {
      return { token: tok, role: 'path', meaning: 'Name/path of new directory' };
    }
    if (currentCmd === 'cd') {
      return {
        token: tok,
        role: 'path',
        meaning: tok.startsWith('/') ? 'Absolute path (from root /)' : 'Relative path (from here)',
      };
    }
    if (currentCmd === 'chmod' && posArgIdx === 1) {
      if (/^[0-7]{3}$/.test(tok)) {
        return { token: tok, role: 'argument', meaning: `Octal mode (${tok[0]} user · ${tok[1]} group · ${tok[2]} other)` };
      }
      return { token: tok, role: 'argument', meaning: 'Permission rule to apply' };
    }
    if (currentCmd === 'grep' && posArgIdx === 1) {
      return { token: tok, role: 'argument', meaning: 'Search pattern to match' };
    }
    if (currentCmd === 'grep' && posArgIdx >= 2) {
      return { token: tok, role: 'path', meaning: 'Target file to search' };
    }
    if (tok.startsWith('/') || tok.startsWith('~/') || tok.includes('/')) {
      return { token: tok, role: 'path', meaning: tok.startsWith('/') ? 'Absolute path' : 'Target path' };
    }
    return { token: tok, role: 'argument', meaning: posArgIdx === 1 ? 'Target argument' : 'Output/extra argument' };
  });

  let whyUseIt = COMMAND_GLOSS[primaryCmd]?.why || 'Runs this command inside your isolated virtual Linux system.';
  if (hasPipe) {
    whyUseIt = `The pipe (|) sends output from the left command directly as input into the next command so you can combine small tools cleanly.`;
  } else if (hasRedirect) {
    whyUseIt = `Redirection routes command output or errors straight into a file instead of only printing them on screen.`;
  } else if (primaryCmd === 'cd') {
    const dest = toks.find((t, i) => i > 0 && !t.startsWith('-'));
    whyUseIt = dest?.startsWith('/')
      ? 'Paths starting with / are absolute — they work from anywhere in Linux.'
      : 'Relative paths move from your current folder. Use pwd to check where you are.';
  } else if (primaryCmd === 'chmod') {
    whyUseIt = 'Each octal digit adds Read (4) + Write (2) + Execute (1) for owner, group, and others.';
  }

  return { command: primaryCmd, tokens, whyUseIt };
}

function normalizeCmd(s: string): string {
  return s.trim().replace(/\s+/g, ' ');
}

export function resolveActiveTarget(
  activeLab: ActiveLab | null,
  labCommandsRun: string[],
): { target: string | null; stepIndex: number; totalSteps: number } {
  if (!activeLab || activeLab.is_troubleshooting) {
    return { target: null, stepIndex: 0, totalSteps: 0 };
  }
  const list = activeLab.solution_commands || [];
  if (list.length === 0) {
    return { target: null, stepIndex: 0, totalSteps: 0 };
  }
  const doneSet = new Set(labCommandsRun.map(normalizeCmd));
  for (let i = 0; i < list.length; i += 1) {
    if (!doneSet.has(normalizeCmd(list[i]))) {
      return { target: list[i], stepIndex: i, totalSteps: list.length };
    }
  }
  return { target: list[list.length - 1], stepIndex: list.length - 1, totalSteps: list.length };
}

export function computeGuidanceState(params: {
  activeLab: ActiveLab | null;
  labCommandsRun: string[];
  input: string;
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
}): GuidanceState {
  const { activeLab, labCommandsRun, input, terminalMode, assistantMode } = params;
  const empty: GuidanceState = {
    targetCommand: null,
    stepIndex: 0,
    totalSteps: 0,
    ghostSuffix: null,
    tabAcceptValue: null,
    syntaxSkeleton: null,
    isGuidedGhost: false,
    mismatchFeedback: null,
    conceptGuide: null,
  };

  if (terminalMode === 'pro' || assistantMode === 'off' || input.length > 2000) return empty;

  const { target, stepIndex, totalSteps } = resolveActiveTarget(activeLab, labCommandsRun);
  if (!target) {
    return {
      ...empty,
      conceptGuide: input.trim() ? explainCommandContext(input) : null,
    };
  }

  const conceptGuide = explainCommandContext(input.trim() && input.trim().length > 2 ? input : target);
  const syntaxSkeleton = buildSyntaxSkeleton(target);

  // Assisted mode: show syntax guide and subtle command-keyword hint only (no full answer verbatim)
  if (assistantMode === 'subtle') {
    const firstWord = tokenizeShellPreview(target)[0] || '';
    const ghostSuffix =
      input.length > 0 && firstWord.startsWith(input) && input !== firstWord
        ? firstWord.slice(input.length)
        : input.length === 0
          ? firstWord
          : null;
    return {
      targetCommand: target,
      stepIndex,
      totalSteps,
      ghostSuffix,
      tabAcceptValue: ghostSuffix ? input + ghostSuffix : null,
      syntaxSkeleton,
      isGuidedGhost: Boolean(ghostSuffix),
      mismatchFeedback: null,
      conceptGuide,
    };
  }

  // Guided mode: live transparent ghost text directly inside the input line
  if (input.length === 0) {
    const firstSpace = target.indexOf(' ');
    const nextChunk = firstSpace > 0 ? target.slice(0, firstSpace + 1) : target;
    return {
      targetCommand: target,
      stepIndex,
      totalSteps,
      ghostSuffix: target,
      tabAcceptValue: nextChunk,
      syntaxSkeleton,
      isGuidedGhost: true,
      mismatchFeedback: null,
      conceptGuide,
    };
  }

  // Exact prefix match -> show remaining target transparently
  if (target.startsWith(input)) {
    const remaining = target.slice(input.length);
    const nextSpace = remaining.indexOf(' ', remaining.startsWith(' ') ? 1 : 0);
    const chunk = nextSpace > 0 ? remaining.slice(0, nextSpace + 1) : remaining;
    return {
      targetCommand: target,
      stepIndex,
      totalSteps,
      ghostSuffix: remaining || null,
      tabAcceptValue: remaining ? input + chunk : null,
      syntaxSkeleton,
      isGuidedGhost: Boolean(remaining),
      mismatchFeedback: null,
      conceptGuide,
    };
  }

  // Mismatch coaching (case error, missing space, close typo, or different argument)
  let mismatchFeedback: MismatchFeedback | null;
  const targetFirst = tokenizeShellPreview(target)[0] || '';
  const inputFirst = tokenizeShellPreview(input)[0] || '';

  if (target.toLowerCase().startsWith(input.toLowerCase())) {
    mismatchFeedback = {
      severity: 'typo',
      message: `Linux commands and paths are case-sensitive. Use \`${target.slice(0, input.length)}\`.`,
      expectedToken: target,
    };
  } else if (inputFirst.replace(/\s+/g, '') === target.replace(/\s+/g, '') && input.includes('..') && !input.includes(' ')) {
    mismatchFeedback = {
      severity: 'typo',
      message: `Add a space between the command and argument: \`${target}\`.`,
      expectedToken: target,
    };
  } else if (inputFirst !== targetFirst && levenshtein(inputFirst.toLowerCase(), targetFirst.toLowerCase()) <= 2) {
    mismatchFeedback = {
      severity: 'typo',
      message: `Close! Check spelling — expected \`${targetFirst}\` (full example: \`${target}\`).`,
      expectedToken: targetFirst,
    };
  } else if (inputFirst === targetFirst) {
    mismatchFeedback = {
      severity: 'hint',
      message: `Suggested command: \`${target}\` (press Tab to fill step-by-step, or use any valid alternative).`,
      expectedToken: target,
    };
  } else {
    mismatchFeedback = {
      severity: 'hint',
      message: `Suggested step: \`${target}\` — you can type along or try your own valid approach.`,
      expectedToken: target,
    };
  }

  return {
    targetCommand: target,
    stepIndex,
    totalSteps,
    ghostSuffix: null,
    tabAcceptValue: target,
    syntaxSkeleton,
    isGuidedGhost: false,
    mismatchFeedback,
    conceptGuide,
  };
}

export function buildSuccessFeedback(command: string, exitCode: number): string | null {
  if (exitCode !== 0) return null;
  const toks = tokenizeShellPreview(command);
  const first = toks[0] === 'sudo' ? toks[1] : toks[0];
  switch (first) {
    case 'mkdir':
      return 'Nice! You just created a new directory inside the virtual filesystem.';
    case 'touch':
      return 'Clean! You created an empty file ready to edit or inspect.';
    case 'cd':
      return 'Moved! Check your prompt path to confirm your new working directory.';
    case 'pwd':
      return 'Now you know your exact absolute location from root `/`.';
    case 'ls':
      return 'Good habit — always list files before modifying or moving them.';
    case 'chmod':
      return 'Permissions updated! Run `ls -l` anytime to double-check mode bits.';
    case 'chown':
      return 'Ownership updated cleanly.';
    case 'grep':
      return 'Spot on — `grep` filtered matching lines from the stream.';
    case 'find':
      return 'Search complete — `find` traversed the directory tree recursively.';
    case 'tar':
      return 'Archive operation succeeded safely inside the virtual filesystem.';
    case 'systemctl':
      return 'Service command completed — systemd state is updated.';
    case 'cp':
      return 'File copied while keeping the original intact.';
    case 'mv':
      return 'Move/rename complete.';
    case 'rm':
      return 'Removed cleanly (a safety snapshot is kept if recursive).';
    case 'whoami':
      return 'Confirmed your active user session.';
    case 'hostname':
      return 'Confirmed the simulated host identity.';
    case 'date':
      return 'Read the current system timestamp.';
    default:
      return command.includes('|')
        ? 'Great pipeline! Output flowed smoothly from one tool into the next.'
        : null;
  }
}
