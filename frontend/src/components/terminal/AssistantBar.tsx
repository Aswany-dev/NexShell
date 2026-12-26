import React, { useState } from 'react';
import { Lightbulb, AlertTriangle, Sparkles, ArrowRight } from 'lucide-react';
import type { AssistantMode, ContextualHint, TerminalMode } from '../../api/types';
import { useI18n } from '../../i18n/context';

interface Props {
  terminalMode: TerminalMode;
  mode: AssistantMode;
  hint: ContextualHint | null;
  onInsertFlag: (flag: string) => void;
  onUseExample: (cmd: string) => void;
}

export const AssistantBar: React.FC<Props> = ({
  terminalMode,
  mode,
  hint,
  onInsertFlag,
  onUseExample,
}) => {
  const { t, translateCommandSummary } = useI18n();
  const [selectedTokenKey, setSelectedTokenKey] = useState<string | null>(null);
  const [hoveredTokenKey, setHoveredTokenKey] = useState<string | null>(null);

  if (terminalMode === 'pro' || mode === 'off' || !hint) return null;

  const activeKey = hoveredTokenKey ?? selectedTokenKey;
  let activeBreakdownKey: string | null = activeKey;
  let activeBreakdown =
    activeKey && mode === 'guided'
      ? hint.breakdown.find((b, i) => `${b.token}-${i}` === activeKey) || null
      : null;

  if (!activeBreakdown && mode === 'guided' && hint.breakdown.length > 0) {
    const priorityRoles = new Set(['mode', 'owner', 'warning']);
    const secondaryRoles = new Set(['flag', 'service', 'pid']);
    for (let i = hint.breakdown.length - 1; i >= 0; i--) {
      if (priorityRoles.has(hint.breakdown[i].role)) {
        activeBreakdown = hint.breakdown[i];
        activeBreakdownKey = `${activeBreakdown.token}-${i}`;
        break;
      }
    }
    if (!activeBreakdown) {
      for (let i = hint.breakdown.length - 1; i >= 0; i--) {
        const item = hint.breakdown[i];
        if (item.details.length > 0 || secondaryRoles.has(item.role)) {
          activeBreakdown = item;
          activeBreakdownKey = `${item.token}-${i}`;
          break;
        }
      }
    }
  }

  return (
    <div className="assistant-bar" onClick={(e) => e.stopPropagation()}>
      <div className="asst-top">
        <Lightbulb size={13} color="var(--cyan)" />
        <span className="asst-syntax" dir="ltr">{hint.syntax}</span>
        <span className="asst-summary">{translateCommandSummary(hint.command, hint.summary)}</span>
        {hint.invoked_as !== hint.command && (
          <span className="tag" dir="ltr">alias → {hint.command}</span>
        )}
        {hint.status !== 'implemented' && (
          <span className={`tag ${hint.status === 'simulated' ? 'amber' : ''}`}>
            {hint.status}
          </span>
        )}
      </div>

      {hint.note && (
        <div className="asst-note" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
          <AlertTriangle size={12} /> {hint.note}
        </div>
      )}

      {hint.next_step && (
        <div className="asst-next-step">
          <ArrowRight size={11} />
          <span><strong>{t('asst.nextStep')}:</strong> {hint.next_step}</span>
        </div>
      )}

      {mode === 'guided' && hint.args.length > 0 && (
        <div className="asst-args-row">
          {hint.args.map((a, idx) => (
            <span
              key={a.name}
              className={`asst-arg-pill ${hint.active_arg_index === idx ? 'active' : ''}`}
              title={a.description}
            >
              <strong dir="ltr">{a.name}</strong>: {a.description}
            </span>
          ))}
        </div>
      )}

      {mode === 'guided' && hint.breakdown.length > 0 && (
        <div className="asst-breakdown-wrap">
          <div className="asst-breakdown-pills" dir="ltr">
            {hint.breakdown.map((b, i) => {
              const key = `${b.token}-${i}`;
              const isSelected = activeBreakdownKey === key;
              return (
                <button
                  key={key}
                  type="button"
                  className={`breakdown-pill role-${b.role} ${isSelected ? 'active' : ''}`}
                  onMouseEnter={() => setHoveredTokenKey(key)}
                  onMouseLeave={() => setHoveredTokenKey(null)}
                  onClick={() => setSelectedTokenKey((prev) => (prev === key ? null : key))}
                  title={`${b.title}: ${b.explanation}`}
                >
                  <span className="mono">{b.token}</span>
                  <span className="bp-role">{b.role}</span>
                </button>
              );
            })}
          </div>
          {activeBreakdown && (
            <div className="breakdown-detail-card">
              <div className="bd-title">{activeBreakdown.title}</div>
              <div className="bd-exp">{activeBreakdown.explanation}</div>
              {activeBreakdown.details.length > 0 && (
                <ul className="bd-list">
                  {activeBreakdown.details.map((d, idx) => (
                    <li key={idx}>{d}</li>
                  ))}
                </ul>
              )}
            </div>
          )}
        </div>
      )}

      {mode === 'guided' && (hint.suggested_flags.length > 0 || hint.examples.length > 0 || hint.related.length > 0) && (
        <div className="asst-chips-row">
          {hint.suggested_flags.length > 0 && (
            <div className="asst-chip-group">
              <span className="asst-group-label">{t('asst.flags')}:</span>
              {hint.suggested_flags.slice(0, 5).map((f) => {
                const token = f.flag.split(/[\s,]/)[0];
                return (
                  <button
                    key={f.flag}
                    type="button"
                    className="asst-flag-chip mono"
                    dir="ltr"
                    title={f.description}
                    onClick={() => onInsertFlag(token)}
                  >
                    {token}
                  </button>
                );
              })}
            </div>
          )}
          {hint.examples.length > 0 && (
            <div className="asst-chip-group">
              <Sparkles size={11} color="var(--accent)" />
              <span className="asst-group-label">{t('asst.examples')}:</span>
              {hint.examples.slice(0, 2).map((ex) => (
                <button
                  key={ex}
                  type="button"
                  className="asst-example-chip mono"
                  dir="ltr"
                  title="Click to populate terminal input"
                  onClick={() => onUseExample(ex)}
                >
                  {ex}
                </button>
              ))}
            </div>
          )}
          {hint.related.length > 0 && (
            <div className="asst-chip-group">
              <span className="asst-group-label">{t('asst.related')}:</span>
              {hint.related.slice(0, 4).map((rel) => (
                <button
                  key={rel}
                  type="button"
                  className="asst-related-chip mono"
                  dir="ltr"
                  onClick={() => onUseExample(`${rel} `)}
                >
                  {rel}
                </button>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
