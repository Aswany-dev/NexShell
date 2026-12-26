import React from 'react';
import { AlertTriangle, Check, RotateCcw } from 'lucide-react';
import type { DistroId, DistroProfile } from '../../api/types';

interface Props {
  distros: DistroProfile[];
  activeId: DistroId;
  onSwitch: (id: DistroId) => void;
  onResetVfs: () => void;
}

export const DistroSelector: React.FC<Props> = ({ distros, activeId, onSwitch, onResetVfs }) => {
  return (
    <div className="page-scroll">
      <div className="page-header">
        <div>
          <h1 className="page-title">Distribution Profiles</h1>
          <p className="page-subtitle">
            Switch between 5 distinct simulated Linux environments sharing the same high-performance Rust engine.
          </p>
        </div>
        <button className="icon-btn danger" onClick={onResetVfs}>
          <RotateCcw size={13} /> Reset Active Filesystem
        </button>
      </div>

      <div className="notice-banner" style={{ marginBottom: 18 }}>
        <AlertTriangle size={15} />
        <span>
          <strong>Simulation Transparency:</strong> These profiles recreate authentic prompts, configs, and package managers inside NexShell&apos;s isolated virtual filesystem — no real Linux kernel, VM, or WSL instance is running.
        </span>
      </div>

      <div className="panel-grid">
        {distros.map((d) => {
          const active = d.id === activeId;
          return (
            <div
              key={d.id}
              className="panel-card"
              style={{
                borderColor: active ? d.accent_color : undefined,
                borderTop: `3px solid ${d.accent_color}`,
                display: 'flex',
                flexDirection: 'column',
                gap: 10,
              }}
            >
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <div>
                  <div style={{ fontSize: 16, fontWeight: 700 }}>{d.name}</div>
                  <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                    {d.version} ({d.codename}) · {d.shell_name} · {d.package_manager}
                  </div>
                </div>
                {active && (
                  <span className="tag green" style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                    <Check size={11} /> Active
                  </span>
                )}
              </div>

              <p style={{ fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.5 }}>{d.tagline}</p>

              <div className="code-block" style={{ fontSize: 11 }}>
                {d.prompt_style} ls -la
              </div>

              <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                <div style={{ fontWeight: 600, marginBottom: 3, color: 'var(--text-secondary)' }}>Package Quick Reference</div>
                {d.pkg_quick_ref.map((cmd) => (
                  <div key={cmd} className="mono">$ {cmd}</div>
                ))}
              </div>

              <button
                className={`icon-btn ${active ? '' : 'primary'}`}
                style={{ marginTop: 'auto', justifyContent: 'center' }}
                disabled={active}
                onClick={() => onSwitch(d.id)}
              >
                {active ? 'Currently Active' : `Switch to ${d.name}`}
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
};
