import React, { useEffect, useState } from 'react';
import { Search, Play } from 'lucide-react';
import { api } from '../../api/bridge';
import type { CommandDoc, MasteryRow } from '../../api/types';

interface Props {
  mastery: MasteryRow[];
  onTryCommand: (cmd: string) => void;
}

export const CommandLibrary: React.FC<Props> = ({ mastery, onTryCommand }) => {
  const [commands, setCommands] = useState<CommandDoc[]>([]);
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState('All');

  useEffect(() => {
    void api.listCommands().then(setCommands);
  }, []);

  const masteryMap = new Map(mastery.map((m) => [m.command, m]));
  const categories = ['All', 'Beginner', 'Intermediate', 'Advanced', 'Distro'];
  const filtered = commands.filter((c) => {
    const catOk = category === 'All' || c.category === category;
    const q = query.trim().toLowerCase();
    const qOk =
      !q ||
      c.name.toLowerCase().includes(q) ||
      c.summary.toLowerCase().includes(q);
    return catOk && qOk;
  });

  return (
    <div className="page-scroll">
      <div className="page-header">
        <div>
          <h1 className="page-title">Command Reference Library</h1>
          <p className="page-subtitle">
            Concise manual pages for {commands.length} simulated Linux commands with examples and mastery status.
          </p>
        </div>
        <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
          <div style={{ position: 'relative' }}>
            <Search size={13} style={{ position: 'absolute', left: 9, top: 9, color: 'var(--text-muted)' }} />
            <input
              className="text-input"
              style={{ paddingLeft: 28, width: 220 }}
              placeholder="Search commands..."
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
        </div>
      </div>

      <div className="panel-grid">
        {filtered.map((cmd) => {
          const stat = masteryMap.get(cmd.name);
          return (
            <div key={cmd.name} className="panel-card" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
                <span className="mono" style={{ fontSize: 15, fontWeight: 700, color: 'var(--tok-cmd)' }}>
                  {cmd.name}
                </span>
                <div style={{ display: 'flex', gap: 4 }}>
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
