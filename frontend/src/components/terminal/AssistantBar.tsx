import React from 'react';
import { Lightbulb, AlertTriangle } from 'lucide-react';
import type { AssistantMode, ContextualHint } from '../../api/types';

interface Props {
  mode: AssistantMode;
  hint: ContextualHint | null;
}

export const AssistantBar: React.FC<Props> = ({ mode, hint }) => {
  if (mode === 'off' || !hint) return null;

  return (
    <div className="assistant-bar">
      <div className="asst-top">
        <Lightbulb size={13} color="var(--cyan)" />
        <span className="asst-syntax">{hint.syntax}</span>
        <span className="asst-summary">{hint.summary}</span>
      </div>

      {hint.note && (
        <div className="asst-note" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
          <AlertTriangle size={12} /> {hint.note}
        </div>
      )}

      {mode === 'guided' && (hint.args.length > 0 || hint.active_flags.length > 0) && (
        <div className="asst-details">
          {hint.args.map((a) => (
            <span key={a.name}>
              <strong>{a.name}</strong>: {a.description}
            </span>
          ))}
          {hint.active_flags.map((f) => (
            <span key={f.flag}>
              <strong>{f.flag}</strong>: {f.description}
            </span>
          ))}
        </div>
      )}
    </div>
  );
};
