import React, { useEffect, useState } from 'react';
import { Search, Play } from 'lucide-react';
import { api } from '../../api/bridge';
import type { CommandDoc, CommandStatus, MasteryRow } from '../../api/types';

interface Props {
  mastery: MasteryRow[];
  onTryCommand: (cmd: string) => void;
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

export const CommandLibrary: React.FC<Props> = ({ mastery, onTryCommand }) => {
  const [commands, setCommands] = useState<CommandDoc[]>([]);
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState('All');
  const [statusFilter, setStatusFilter] = useState<'all' | CommandStatus>('all');

  useEffect(() => {
    void api.listCommands().then(setCommands);
  }, []);

  const masteryMap = new Map(mastery.map((m) => [m.command, m]));
  const categories = ['All', 'Beginner', 'Intermediate', 'Advanced', 'Distro'];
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
    const qOk =
      !q ||
      c.name.toLowerCase().includes(q) ||
      c.summary.toLowerCase().includes(q) ||
      c.aliases.some((a) => a.toLowerCase().includes(q));
    return catOk && statusOk && qOk;
  });

  return (
    <div className="page-scroll">
      <div className="page-header">
        <div>
          <h1 className="page-title">Command Reference Library</h1>
          <p className="page-subtitle">
            {commands.length} canonical commands ({aliasCount} aliases, {commands.length + aliasCount} invocable) directly from the NexShell registry.
          </p>
        </div>
        <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
          <div style={{ position: 'relative' }}>
            <Search size={13} style={{ position: 'absolute', left: 9, top: 9, color: 'var(--text-muted)' }} />
            <input
              className="text-input"
              style={{ paddingLeft: 28, width: 210 }}
              placeholder="Search commands or aliases..."
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          <div className="mode-toggle">
            {categories.map((cat) => (
              <button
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
                key={st.id}
                className={statusFilter === st.id ? 'active' : ''}
                onClick={() => setStatusFilter(st.id)}
              >
                {st.label}
              </button>
            ))}
          </div>
        </div>
      </div>

      <div className="panel-grid">
        {filtered.map((cmd) => {
          const stat = masteryMap.get(cmd.name);
          return (
            <div key={cmd.name} className="panel-card" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6 }}>
                <div style={{ display: 'flex', alignItems: 'baseline', gap: 6, flexWrap: 'wrap' }}>
                  <span className="mono" style={{ fontSize: 15, fontWeight: 700, color: 'var(--tok-cmd)' }}>
                    {cmd.name}
                  </span>
                  {cmd.aliases.length > 0 && (
                    <span className="mono" style={{ fontSize: 10, color: 'var(--text-muted)' }}>
                      ({cmd.aliases.join(', ')})
                    </span>
                  )}
                </div>
                <div style={{ display: 'flex', gap: 4, flexWrap: 'wrap', justifyContent: 'flex-end' }}>
                  <span className={`tag ${STATUS_CLASS[cmd.status]}`}>{STATUS_LABEL[cmd.status]}</span>
                  <span className="tag">{cmd.category}</span>
                  {stat && (
                    <span className={`tag ${stat.tier === 'mastered' || stat.tier === 'proficient' ? 'green' : stat.needs_practice ? 'red' : 'amber'}`}>
                      {stat.tier}
                    </span>
                  )}
                </div>
              </div>
              <p style={{ color: 'var(--text-secondary)', fontSize: 12, lineHeight: 1.5 }}>{cmd.summary}</p>
              <div className="code-block" style={{ fontSize: 11, color: 'var(--cyan)' }}>{cmd.syntax}</div>
              {cmd.status_note && (
                <div style={{ fontSize: 11, color: 'var(--text-muted)', fontStyle: 'italic' }}>
                  {cmd.status_note}
                </div>
              )}
              {cmd.flags.length > 0 && (
                <div style={{ fontSize: 11, color: 'var(--text-muted)', lineHeight: 1.5 }}>
                  {cmd.flags.slice(0, 4).map((f) => (
                    <div key={f.flag}>
                      <span className="mono" style={{ color: 'var(--tok-flag)' }}>{f.flag}</span> — {f.description}
                    </div>
                  ))}
                </div>
              )}
              {cmd.examples[0] && (
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginTop: 'auto', paddingTop: 6 }}>
                  <span className="mono" style={{ fontSize: 11, color: 'var(--text-muted)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    $ {cmd.examples[0]}
                  </span>
                  <button className="icon-btn" onClick={() => onTryCommand(cmd.examples[0])}>
                    <Play size={11} /> Try
                  </button>
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
};
