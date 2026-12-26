import React, { useEffect, useMemo, useState } from 'react';
import {
  AlertTriangle,
  BookOpen,
  FileText,
  Play,
  Plug,
  Search,
  Terminal,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  CommandDoc,
  CommandStatus,
  InstalledPlugin,
  LearningTrackIndex,
  MasteryRow,
} from '../../api/types';
import { useI18n } from '../../i18n/context';

interface Props {
  mastery: MasteryRow[];
  tracks: LearningTrackIndex[];
  plugins: InstalledPlugin[];
  refreshKey: number;
  onTryCommand: (cmd: string) => void;
  onOpenLesson: (lessonId: string) => void;
}

const STATUS_LABEL: Record<CommandStatus, string> = {
  implemented: 'Implemented',
  partial: 'Partial',
  simulated: 'Simulated',
};

const STATUS_CLASS: Record<CommandStatus, string> = {
  implemented: 'green',
  partial: 'amber',
  simulated: '',
};

interface OfflineGuide {
  id: string;
  title: string;
  category: string;
  summary: string;
  bullets: string[];
  snippet: string;
  examples: string[];
}

const BUILTIN_GUIDES: OfflineGuide[] = [
  {
    id: 'fhs',
    title: 'Linux Filesystem Hierarchy Standard (FHS)',
    category: 'Core Concept',
    summary: 'Every file in Linux hangs from a single root directory `/` with predictable roles.',
    bullets: [
      '/home/<user> — Personal files, configs, and scripts.',
      '/etc — System-wide configuration files (read-only for normal users).',
      '/var/log — Logs emitted by daemons and simulated services.',
      '/bin, /usr/bin — Standard executable binaries.',
      '/tmp — Temporary scratch space safe for experimentation.',
      '/proc, /sys — Virtual kernel/process interfaces (simulated read-only in NexShell).',
    ],
    snippet: '/\n├── bin/\n├── etc/       (configs: os-release, nginx, ufw)\n├── home/      (user files & ~/scripts)\n├── proc/      (simulated runtime state)\n├── tmp/       (scratch & lab fixtures)\n├── usr/bin/   (installed commands & pkg tools)\n└── var/log/   (syslog, auth.log, service logs)',
    examples: ['ls /', 'tree -L 2 /etc'],
  },
  {
    id: 'permissions',
    title: 'POSIX Permissions & Octal Math',
    category: 'Security',
    summary: 'Permissions control Read (4), Write (2), and Execute (1) for Owner, Group, and Others.',
    bullets: [
      '7 = 4+2+1 (rwx), 6 = 4+2 (rw-), 5 = 4+1 (r-x), 4 = r--, 0 = ---.',
      'Directories require execute (x) to traverse (`cd`) into them.',
      '755 is standard for scripts & public directories; 644 for normal files; 600 for private keys.',
      'Use `chmod u+x script.sh` for symbolic updates and `chown user:group file` for ownership.',
    ],
    snippet: 'Octal:   7     5     5\nBinary: 111   101   101\nFlags:  rwx   r-x   r-x\nScope:  user  group other',
    examples: ['chmod 755 script.sh', 'ls -la'],
  },
  {
    id: 'redirection',
    title: 'Pipes, Redirection & Exit Codes',
    category: 'Shell',
    summary: 'Compose small Linux tools into reliable pipelines using stdin, stdout, stderr, and exit codes.',
    bullets: [
      '`>` overwrites stdout to a file; `>>` appends stdout.',
      '`2>` redirects stderr; `2>/dev/null` discards error messages.',
      '`cmd1 | cmd2` feeds cmd1 stdout into cmd2 stdin.',
      '`cmd1 && cmd2` runs cmd2 only if cmd1 exits 0; `cmd1 || cmd2` runs on failure.',
      'Check the last command exit code with `echo $?` (0 = success, non-zero = error).',
    ],
    snippet: 'grep ERROR /var/log/syslog | sort | uniq -c > /tmp/errors.txt\necho "Exit status: $?"',
    examples: ['cat /etc/os-release | grep PRETTY_NAME', 'echo $?'],
  },
  {
    id: 'signals',
    title: 'Processes & Signals',
    category: 'System',
    summary: 'Inspect running jobs and send clean termination signals before escalating to SIGKILL.',
    bullets: [
      'SIGTERM (15) requests a graceful shutdown so processes can flush buffers.',
      'SIGKILL (9) forcibly terminates immediately — use only if SIGTERM is ignored.',
      'SIGHUP (1) commonly triggers config reloads in daemons.',
      'Inspect with `ps aux`, filter via `pgrep`, stop via `kill <pid>` or `pkill <name>`.',
    ],
    snippet: 'ps aux | grep nginx\nkill -15 <PID>   # polite stop\nkill -9  <PID>   # force stop (last resort)',
    examples: ['ps aux', 'systemctl status'],
  },
  {
    id: 'pkg-rosetta',
    title: 'Package Manager Rosetta Stone',
    category: 'Distros',
    summary: 'Compare native package operations across Ubuntu/Debian/Kali (apt), Arch (pacman), and Fedora (dnf).',
    bullets: [
      'Refresh index: `apt update` | `pacman -Sy` | `dnf check-update`.',
      'Install package: `apt install htop` | `pacman -S htop` | `dnf install htop`.',
      'Remove package: `apt remove htop` | `pacman -R htop` | `dnf remove htop`.',
      'Search catalog: `apt search curl` | `pacman -Ss curl` | `dnf search curl`.',
    ],
    snippet: 'Debian/Ubuntu/Kali : sudo apt install <pkg>\nArch Linux         : sudo pacman -S <pkg>\nFedora             : sudo dnf install <pkg>',
    examples: ['apt search htop', 'pacman -Ss htop', 'dnf search htop'],
  },
  {
    id: 'bash-ref',
    title: 'Bash Scripting Quick Reference',
    category: 'Scripting',
    summary: 'Core simulated Bash constructs supported inside both the terminal and Scripts Playground.',
    bullets: [
      'Variables & math: `NAME="alice"`, `COUNT=$((COUNT + 1))`.',
      'Conditionals: `if [ -f /tmp/a ]; then ... elif ... else ... fi`.',
      'Loops: `for x in a b c; do ... done` and `while [ "$i" -lt 3 ]; do ... done`.',
      'Functions: `greet() { local who="$1"; echo "hi $who"; return 0; }`.',
      'Positional args: `$1`, `$2`, `$@`, `$#`, exit status `$?`.',
    ],
    snippet: '#!/bin/bash\ncheck_file() {\n  local target="$1"\n  if [ -f "$target" ]; then\n    echo "FOUND: $target"\n  else\n    echo "MISSING: $target"\n    return 1\n  fi\n}\ncheck_file /etc/os-release',
    examples: ['bash --help', 'help'],
  },
  {
    id: 'custom-challenge-v1',
    title: 'Custom Challenge Format v1.0',
    category: 'Extensibility',
    summary: 'Author shareable NexShell scenarios using declarative VFS setup actions and automated checks.',
    bullets: [
      'Top-level export wrapper uses `format_version: "1.0"` and `challenge: { ... }`.',
      'Supported `setup_vfs` kinds: mkdir, write_file, stop_service, start_service, spawn_process, add_journal_log.',
      'Requires non-empty `checks` (e.g. file_exists, file_mode, file_executable, file_contains, service_active).',
      'See docs/CUSTOM_CHALLENGES.md in the repository for the full schema reference.',
    ],
    snippet: '{\n  "format_version": "1.0",\n  "challenge": {\n    "id": "custom-my-lab",\n    "title": "My Custom Lab",\n    "difficulty": "Beginner",\n    "xp": 75,\n    "setup_vfs": [{ "kind": "write_file", "path": "/tmp/a.sh", "content": "echo hi\\n", "mode": "644" }],\n    "checks": [{ "kind": "file_executable", "path": "/tmp/a.sh" }]\n  }\n}',
    examples: ['help'],
  },
  {
    id: 'plugin-api-v1',
    title: 'Sandboxed Plugin API v1.0',
    category: 'Extensibility',
    summary: 'Extend NexShell with safe declarative commands and offline learning modules.',
    bullets: [
      'API compatibility is enforced (`api_version: "1.0"` and `min_app_version`).',
      'Built-in commands and shell keywords cannot be shadowed by plugins.',
      'Explicit permissions: read_vfs, write_vfs, read_env, read_runtime.',
      'VFS writes are strictly locked to `/tmp/` and `~/`; host commands are never executed.',
    ],
    snippet: '{\n  "api_version": "1.0",\n  "id": "my-plugin",\n  "name": "My Plugin",\n  "version": "1.0.0",\n  "permissions": ["read_env"],\n  "commands": [{\n    "name": "hello",\n    "summary": "Print greeting",\n    "syntax": "hello",\n    "action": { "kind": "print_template", "template": "Hi {{user}}!" }\n  }]\n}',
    examples: ['syscheck', 'permcalc 755'],
  },
];

function getCommonErrorsForCommand(cmd: CommandDoc): { err: string; fix: string }[] {
  const map: Record<string, { err: string; fix: string }[]> = {
    cd: [
      { err: 'No such file or directory', fix: 'Verify the path exists with `ls` or check capitalization/leading slash.' },
      { err: 'Permission denied', fix: 'Directories require execute (`x`) permission to enter via `cd`.' },
      { err: 'Not a directory', fix: 'You passed a regular file; use `cat` or `less` instead of `cd`.' },
    ],
    chmod: [
      { err: 'Invalid mode', fix: 'Use octal (e.g. `755`, `644`) or symbolic (`u+x`, `go-w`) notation.' },
      { err: 'Operation not permitted', fix: 'Only the file owner or `sudo` (root) may change permissions.' },
    ],
    chown: [
      { err: 'Operation not permitted', fix: 'Changing file ownership typically requires `sudo chown user:group file`.' },
    ],
    rm: [
      { err: 'Is a directory', fix: 'Pass `-r` (`rm -r dir`) to remove non-empty directories (triggers auto-snapshot!).' },
      { err: 'No such file or directory', fix: 'Check spelling and current directory with `pwd && ls`.' },
    ],
    grep: [
      { err: 'Exit code 1 (no output)', fix: 'Not a crash — exit code 1 simply means zero lines matched your pattern. Try `-i`.' },
      { err: 'Is a directory', fix: 'Use `-r` (`grep -rn pattern dir/`) to search recursively inside directories.' },
    ],
    apt: [
      { err: 'command not found (Arch/Fedora)', fix: 'Use `pacman` on Arch or `dnf` on Fedora profiles.' },
      { err: 'Permission denied', fix: 'Installing or removing packages requires `sudo apt ...`.' },
    ],
    pacman: [
      { err: 'command not found (Ubuntu/Debian/Fedora)', fix: 'Use `apt` on Debian/Ubuntu/Kali or `dnf` on Fedora profiles.' },
    ],
    dnf: [
      { err: 'command not found (Ubuntu/Debian/Arch)', fix: 'Use `apt` on Debian/Ubuntu/Kali or `pacman` on Arch profiles.' },
    ],
    systemctl: [
      { err: 'Unit not found', fix: 'Run `systemctl status` or `systemctl list-units` to see available simulated services.' },
    ],
  };
  if (map[cmd.name]) return map[cmd.name];
  if (cmd.category === 'Plugin') {
    return [
      { err: 'plugin permission denied', fix: 'Check the plugin permissions in Settings → Plugins & Extensions.' },
      { err: 'command not found', fix: 'Ensure the plugin is enabled in Settings → Plugins & Extensions.' },
    ];
  }
  return [
    { err: 'No such file or directory', fix: 'Double-check relative vs absolute paths using `pwd` and `ls -la`.' },
    { err: 'Permission denied', fix: 'Inspect mode bits with `ls -l` or run with `sudo` where appropriate.' },
  ];
}

export const CommandLibrary: React.FC<Props> = ({
  mastery,
  tracks,
  plugins,
  refreshKey,
  onTryCommand,
  onOpenLesson,
}) => {
  const { t, translateCommandSummary } = useI18n();
  const [tab, setTab] = useState<'commands' | 'guides'>('commands');
  const [commands, setCommands] = useState<CommandDoc[]>([]);
  const [query, setQuery] = useState('');
  const [guideQuery, setGuideQuery] = useState('');
  const [category, setCategory] = useState('All');
  const [statusFilter, setStatusFilter] = useState<'all' | CommandStatus>('all');
  const [selectedName, setSelectedName] = useState<string | null>(null);

  useEffect(() => {
    void api.listCommands().then((list) => {
      setCommands(list);
      setSelectedName((prev) => (prev && list.some((c) => c.name === prev) ? prev : list[0]?.name ?? null));
    });
  }, [refreshKey]);

  const masteryMap = useMemo(() => new Map(mastery.map((m) => [m.command, m])), [mastery]);
  const categories = ['All', 'Beginner', 'Intermediate', 'Advanced', 'Distro', 'Plugin'];
  const statuses: { id: 'all' | CommandStatus; label: string }[] = [
    { id: 'all', label: 'All' },
    { id: 'implemented', label: 'Implemented' },
    { id: 'partial', label: 'Partial' },
    { id: 'simulated', label: 'Simulated' },
  ];

  const aliasCount = commands.reduce((sum, c) => sum + c.aliases.length, 0);
  const filtered = commands.filter((c) => {
    const catOk = category === 'All' || c.category === category;
    const statusOk = statusFilter === 'all' || c.status === statusFilter;
    const q = query.trim().toLowerCase();
    const locSummary = translateCommandSummary(c.name, c.summary).toLowerCase();
    const qOk =
      !q ||
      c.name.toLowerCase().includes(q) ||
      c.summary.toLowerCase().includes(q) ||
      locSummary.includes(q) ||
      c.aliases.some((a) => a.toLowerCase().includes(q)) ||
      c.flags.some(
        (f) => f.flag.toLowerCase().includes(q) || f.description.toLowerCase().includes(q),
      ) ||
      c.examples.some((ex) => ex.toLowerCase().includes(q));
    return catOk && statusOk && qOk;
  });

  const activeDoc =
    filtered.find((c) => c.name === selectedName) ||
    commands.find((c) => c.name === selectedName) ||
    filtered[0] ||
    null;

  const activeDocName = activeDoc?.name ?? null;
  const lessonMatches: { id: string; title: string; trackTitle: string }[] = [];
  if (activeDocName) {
    const seen = new Set<string>();
    for (const tr of tracks) {
      for (const ls of tr.lesson_summaries) {
        if (!seen.has(ls.id) && ls.commands_covered.includes(activeDocName)) {
          seen.add(ls.id);
          lessonMatches.push({ id: ls.id, title: ls.title, trackTitle: tr.title });
        }
      }
    }
  }

  const gq = guideQuery.trim().toLowerCase();
  const filteredGuides = BUILTIN_GUIDES.filter(
    (g) =>
      !gq ||
      g.title.toLowerCase().includes(gq) ||
      g.category.toLowerCase().includes(gq) ||
      g.summary.toLowerCase().includes(gq) ||
      g.bullets.some((b) => b.toLowerCase().includes(gq)),
  );

  const pluginModules = plugins
    .filter((p) => p.enabled)
    .flatMap((p) =>
      p.manifest.modules.map((mod) => ({
        pluginId: p.manifest.id,
        pluginName: p.manifest.name,
        pluginVersion: p.manifest.version,
        mod,
      })),
    )
    .filter(
      (item) =>
        !gq ||
        item.mod.title.toLowerCase().includes(gq) ||
        item.mod.summary.toLowerCase().includes(gq) ||
        item.mod.content.toLowerCase().includes(gq) ||
        item.pluginName.toLowerCase().includes(gq),
    );

  return (
    <div className="page-scroll">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t('docs.title')}</h1>
          <p className="page-subtitle">
            {t('docs.sub')} ({commands.length} canonical · {aliasCount} aliases)
          </p>
        </div>
        <div className="mode-toggle" role="tablist" aria-label="Documentation tabs">
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'commands'}
            className={tab === 'commands' ? 'active' : ''}
            onClick={() => setTab('commands')}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
              <Terminal size={12} /> {t('docs.tabCommands')}
            </span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'guides'}
            className={tab === 'guides' ? 'active' : ''}
            onClick={() => setTab('guides')}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
              <FileText size={12} /> {t('docs.tabGuides')} ({BUILTIN_GUIDES.length + pluginModules.length})
            </span>
          </button>
        </div>
      </div>

      {tab === 'commands' ? (
        <>
          <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap', marginBottom: 14 }}>
            <div className="docs-search-wrap">
              <Search size={13} className="docs-search-icon" />
              <input
                className="text-input docs-search-input"
                placeholder={t('docs.searchPlaceholder')}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </div>
            <div className="mode-toggle">
              {categories.map((cat) => (
                <button
                  type="button"
                  key={cat}
                  className={category === cat ? 'active' : ''}
                  onClick={() => setCategory(cat)}
                >
                  {cat}
                </button>
              ))}
            </div>
            <div className="mode-toggle">
              {statuses.map((st) => (
                <button
                  type="button"
                  key={st.id}
                  className={statusFilter === st.id ? 'active' : ''}
                  onClick={() => setStatusFilter(st.id)}
                >
                  {st.label}
                </button>
              ))}
            </div>
          </div>

          <div className="docs-split">
            <div className="docs-list-pane">
              {filtered.map((cmd) => {
                const stat = masteryMap.get(cmd.name);
                const selected = activeDoc?.name === cmd.name;
                return (
                  <button
                    type="button"
                    key={cmd.name}
                    className={`docs-list-item ${selected ? 'active' : ''}`}
                    onClick={() => setSelectedName(cmd.name)}
                  >
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6, width: '100%' }}>
                      <div style={{ display: 'flex', alignItems: 'baseline', gap: 5, minWidth: 0 }}>
                        <span className="mono" dir="ltr" style={{ fontWeight: 700, color: 'var(--tok-cmd)' }}>
                          {cmd.name}
                        </span>
                        {cmd.aliases.length > 0 && (
                          <span className="mono" dir="ltr" style={{ fontSize: 10, color: 'var(--text-muted)' }}>
                            ({cmd.aliases.join(', ')})
                          </span>
                        )}
                      </div>
                      <div style={{ display: 'flex', gap: 4, flexShrink: 0 }}>
                        <span className={`tag ${STATUS_CLASS[cmd.status]}`}>{STATUS_LABEL[cmd.status]}</span>
                        {stat && <span className="tag">{stat.skill_level}</span>}
                      </div>
                    </div>
                    <div className="docs-item-summary">
                      {translateCommandSummary(cmd.name, cmd.summary)}
                    </div>
                  </button>
                );
              })}
              {filtered.length === 0 && (
                <div style={{ padding: 20, color: 'var(--text-muted)', textAlign: 'center' }}>
                  No matching commands found offline.
                </div>
              )}
            </div>

            <div className="docs-detail-pane panel-card">
              {!activeDoc ? (
                <div style={{ color: 'var(--text-muted)' }}>Select a command to view full offline documentation.</div>
              ) : (
                <>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 10, flexWrap: 'wrap' }}>
                    <div>
                      <div style={{ display: 'flex', alignItems: 'baseline', gap: 8, flexWrap: 'wrap' }}>
                        <h2 className="mono" dir="ltr" style={{ fontSize: 22, color: 'var(--tok-cmd)' }}>
                          {activeDoc.name}
                        </h2>
                        {activeDoc.aliases.length > 0 && (
                          <span className="tag mono" dir="ltr">
                            aliases: {activeDoc.aliases.join(', ')}
                          </span>
                        )}
                      </div>
                      <p style={{ marginTop: 6, color: 'var(--text-secondary)', fontSize: 13, lineHeight: 1.55 }}>
                        {translateCommandSummary(activeDoc.name, activeDoc.summary)}
                      </p>
                    </div>
                    <div style={{ display: 'flex', gap: 5, flexWrap: 'wrap' }}>
                      <span className={`tag ${STATUS_CLASS[activeDoc.status]}`}>{STATUS_LABEL[activeDoc.status]}</span>
                      <span className="tag">{activeDoc.category}</span>
                      {activeDoc.distros.map((d) => (
                        <span key={d} className="tag mono">{d}</span>
                      ))}
                    </div>
                  </div>

                  <div className="code-block" dir="ltr" style={{ color: 'var(--cyan)', marginTop: 12 }}>
                    {activeDoc.syntax}
                  </div>

                  {activeDoc.status_note && (
                    <div style={{ marginTop: 8, fontSize: 11.5, color: 'var(--text-muted)', fontStyle: 'italic' }}>
                      {activeDoc.status_note}
                    </div>
                  )}

                  {activeDoc.args.length > 0 && (
                    <div className="docs-section">
                      <h3 className="dock-section-title">Arguments</h3>
                      <table className="data-table">
                        <tbody>
                          {activeDoc.args.map((a) => (
                            <tr key={a.name}>
                              <td className="mono" dir="ltr" style={{ width: 150, color: 'var(--amber)' }}>{a.name}</td>
                              <td style={{ color: 'var(--text-secondary)' }}>{a.description}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}

                  {activeDoc.flags.length > 0 && (
                    <div className="docs-section">
                      <h3 className="dock-section-title">Flags &amp; Options</h3>
                      <table className="data-table">
                        <tbody>
                          {activeDoc.flags.map((f) => (
                            <tr key={f.flag}>
                              <td className="mono" dir="ltr" style={{ width: 165, color: 'var(--tok-flag)' }}>{f.flag}</td>
                              <td style={{ color: 'var(--text-secondary)' }}>{f.description}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}

                  {activeDoc.examples.length > 0 && (
                    <div className="docs-section">
                      <h3 className="dock-section-title">Practical Examples</h3>
                      <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                        {activeDoc.examples.map((ex) => (
                          <div key={ex} className="plugin-cmd-row">
                            <span className="mono" dir="ltr" style={{ color: 'var(--text-primary)' }}>$ {ex}</span>
                            <button type="button" className="icon-btn" onClick={() => onTryCommand(ex)}>
                              <Play size={11} /> Try
                            </button>
                          </div>
                        ))}
                      </div>
                    </div>
                  )}

                  <div className="docs-section">
                    <h3 className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                      <AlertTriangle size={12} color="var(--amber)" /> {t('docs.commonErrors')}
                    </h3>
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                      {getCommonErrorsForCommand(activeDoc).map((ce) => (
                        <div key={ce.err} className="docs-error-card">
                          <div className="mono" dir="ltr" style={{ fontSize: 11.5, color: 'var(--danger)', fontWeight: 600 }}>
                            {ce.err}
                          </div>
                          <div style={{ fontSize: 12, color: 'var(--text-secondary)', marginTop: 2 }}>{ce.fix}</div>
                        </div>
                      ))}
                    </div>
                  </div>

                  {activeDoc.related.length > 0 && (
                    <div className="docs-section">
                      <h3 className="dock-section-title">{t('docs.relatedCommands')}</h3>
                      <div className="distro-pill-list" dir="ltr">
                        {activeDoc.related.map((rel) => (
                          <button
                            key={rel}
                            type="button"
                            className="asst-related-chip mono"
                            onClick={() => {
                              setCategory('All');
                              setStatusFilter('all');
                              setQuery('');
                              setSelectedName(rel);
                            }}
                          >
                            {rel}
                          </button>
                        ))}
                      </div>
                    </div>
                  )}

                  {lessonMatches.length > 0 && (
                    <div className="docs-section">
                      <h3 className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                        <BookOpen size={12} color="var(--cyan)" /> {t('docs.learningResources')}
                      </h3>
                      <div className="distro-pill-list">
                        {lessonMatches.map((lm) => (
                          <button
                            key={lm.id}
                            type="button"
                            className="diag-lesson-btn"
                            onClick={() => onOpenLesson(lm.id)}
                          >
                            {lm.title} ({lm.trackTitle})
                          </button>
                        ))}
                      </div>
                    </div>
                  )}
                </>
              )}
            </div>
          </div>
        </>
      ) : (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <div className="docs-search-wrap" style={{ maxWidth: 340 }}>
            <Search size={13} className="docs-search-icon" />
            <input
              className="text-input docs-search-input"
              placeholder={t('docs.searchPlaceholder')}
              value={guideQuery}
              onChange={(e) => setGuideQuery(e.target.value)}
            />
          </div>

          <div className="panel-grid">
            {filteredGuides.map((g) => (
              <article key={g.id} className="panel-card" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                  <h2 style={{ fontSize: 15, fontWeight: 700 }}>{g.title}</h2>
                  <span className="tag">{g.category}</span>
                </div>
                <p style={{ fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.5 }}>{g.summary}</p>
                <ul style={{ paddingInlineStart: 18, fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.6 }}>
                  {g.bullets.map((b) => (
                    <li key={b}>{b}</li>
                  ))}
                </ul>
                <pre className="code-block" dir="ltr" style={{ fontSize: 11, whiteSpace: 'pre-wrap' }}>
                  {g.snippet}
                </pre>
                <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, marginTop: 'auto' }} dir="ltr">
                  {g.examples.map((ex) => (
                    <button key={ex} type="button" className="icon-btn mono" onClick={() => onTryCommand(ex)}>
                      <Play size={10} /> {ex}
                    </button>
                  ))}
                </div>
              </article>
            ))}
          </div>

          {pluginModules.length > 0 && (
            <div style={{ marginTop: 8 }}>
              <h2 className="dock-section-title" style={{ display: 'flex', alignItems: 'center', gap: 6, marginBottom: 10 }}>
                <Plug size={13} color="var(--accent)" /> {t('docs.pluginModules')} ({pluginModules.length})
              </h2>
              <div className="panel-grid">
                {pluginModules.map((item, idx) => (
                  <article key={`${item.pluginId}-${idx}`} className="panel-card" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                      <strong style={{ fontSize: 14 }}>{item.mod.title}</strong>
                      <span className="tag mono">{item.pluginName} v{item.pluginVersion}</span>
                    </div>
                    <p style={{ fontSize: 12, color: 'var(--text-secondary)' }}>{item.mod.summary}</p>
                    <p style={{ fontSize: 12, color: 'var(--text-primary)', lineHeight: 1.55 }}>{item.mod.content}</p>
                    {item.mod.tips.length > 0 && (
                      <ul style={{ paddingInlineStart: 18, fontSize: 11.5, color: 'var(--text-muted)', lineHeight: 1.55 }}>
                        {item.mod.tips.map((tip) => (
                          <li key={tip}>{tip}</li>
                        ))}
                      </ul>
                    )}
                    {item.mod.example_commands.length > 0 && (
                      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, marginTop: 'auto' }} dir="ltr">
                        {item.mod.example_commands.map((ex) => (
                          <button key={ex} type="button" className="icon-btn mono" onClick={() => onTryCommand(ex)}>
                            <Play size={10} /> {ex}
                          </button>
                        ))}
                      </div>
                    )}
                  </article>
                ))}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
};
