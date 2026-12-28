import React, { useState } from 'react';
import { AlertTriangle, Lightbulb, Sparkles } from 'lucide-react';
import type { AssistantMode, ContextualHint, TerminalMode } from '../../api/types';
import { useI18n } from '../../i18n/context';
import type { GuidanceState } from '../../utils/guidedLearning';
import { RichText } from '../ui/RichText';

interface Props {
  terminalMode: TerminalMode;
  mode: AssistantMode;
  hint: ContextualHint | null;
  guidance: GuidanceState | null;
  onInsertFlag: (flag: string) => void;
  onUseExample: (cmd: string) => void;
}

const AssistantBarInner: React.FC<Props> = ({
  terminalMode,
  mode,
  hint,
  guidance,
  onInsertFlag,
  onUseExample,
}) => {
  const { t, translateCommandSummary } = useI18n();
  const [selectedTokenKey, setSelectedTokenKey] = useState<string | null>(null);

  if (terminalMode === 'pro' || mode === 'off') return null;

  const concept = guidance?.conceptGuide ?? null;
  if (!hint && !concept) return null;

  const activeRustBreakdown =
    selectedTokenKey && hint
      ? hint.breakdown.find((b, i) => `${b.token}-${i}` === selectedTokenKey) || null
      : null;

  const priorityRustBreakdown =
    !activeRustBreakdown && mode === 'guided' && hint?.breakdown.length
      ? hint.breakdown.find((b) => b.role === 'mode' || b.role === 'owner' || b.role === 'warning') || null
      : null;

  const shownDetail = activeRustBreakdown ?? priorityRustBreakdown;

  return (
    <div className="coach-strip" onClick={(e) => e.stopPropagation()} aria-label="Contextual learning guide">
      <div className="coach-top-row">
        <div className="coach-title-cluster">
          <Lightbulb size={13} strokeWidth={1.7} style={{ color: 'var(--accent)', flexShrink: 0 }} />
          {mode === 'subtle' && guidance?.syntaxSkeleton ? (
            <>
              <span className="coach-syntax" dir="ltr">{guidance.syntaxSkeleton}</span>
              <span className="coach-summary">{t('asst.syntaxHint')}</span>
            </>
          ) : hint ? (
            <>
              <span className="coach-syntax" dir="ltr">{hint.syntax}</span>
              <span className="coach-summary">{translateCommandSummary(hint.command, hint.summary)}</span>
            </>
          ) : concept ? (
            <>
              <span className="coach-syntax" dir="ltr">{guidance?.targetCommand || concept.command}</span>
              {guidance && guidance.totalSteps > 1 && (
                <span className="ui-badge ui-badge-accent">
                  Step {guidance.stepIndex + 1}/{guidance.totalSteps}
                </span>
              )}
            </>
          ) : null}
        </div>
        {guidance?.targetCommand && mode === 'guided' && (
          <span style={{ fontSize: 11, color: 'var(--text-muted)' }}>
            {t('term.tabPressHint')}
          </span>
        )}
      </div>

      {hint?.note && (
        <div style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 11.5, color: 'var(--amber)' }}>
          <AlertTriangle size={12} /> <RichText text={hint.note} />
        </div>
      )}

      {/* Guided live token-meaning pairs */}
      {mode === 'guided' && concept && concept.tokens.length > 0 && (
        <div className="coach-gloss-row" dir="ltr">
          {concept.tokens.map((tok, i) => {
            const rustIdx = hint?.breakdown.findIndex((b) => b.token === tok.token) ?? -1;
            const rustKey = rustIdx >= 0 && hint ? `${hint.breakdown[rustIdx].token}-${rustIdx}` : null;
            const isSelected = Boolean(rustKey && selectedTokenKey === rustKey);
            return (
              <button
                key={`${tok.token}-${i}`}
                type="button"
                className={`coach-token-card role-${tok.role} ${rustKey ? 'is-clickable' : ''} ${isSelected ? 'is-selected' : ''}`}
                onClick={() => {
                  if (rustKey) setSelectedTokenKey((prev) => (prev === rustKey ? null : rustKey));
                }}
              >
                <span className="coach-token-code">{tok.token}</span>
                <span className="coach-token-eq">=</span>
                <span className="coach-token-mean">{tok.meaning}</span>
              </button>
            );
          })}
        </div>
      )}

      {/* Concise "Why use it?" explanation */}
      {concept && (
        <div className="coach-why-row">
          <span className="coach-why-label">{t('asst.whyUseIt')}</span>
          <RichText text={concept.whyUseIt} />
        </div>
      )}

      {/* Deep Rust VFS / octal / signal detail when active */}
      {shownDetail && (
        <div className="coach-detail-inline">
          <strong style={{ color: 'var(--text-primary)' }}>{shownDetail.title}:</strong>{' '}
          <RichText text={shownDetail.explanation} />
          {shownDetail.details.length > 0 && (
            <ul>
              {shownDetail.details.slice(0, 3).map((d, idx) => (
                <li key={idx}><RichText text={d} /></li>
              ))}
            </ul>
          )}
        </div>
      )}

      {/* Optional compact flag/example shortcuts when user is exploring freely */}
      {mode === 'guided' && hint && !guidance?.targetCommand && (hint.suggested_flags.length > 0 || hint.examples.length > 0) && (
        <div className="coach-chips-row">
          {hint.suggested_flags.length > 0 && (
            <div className="asst-chip-group">
              <span className="asst-group-label">{t('asst.flags')}</span>
              {hint.suggested_flags.slice(0, 4).map((f) => {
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
              <Sparkles size={11} style={{ color: 'var(--accent)' }} />
              <span className="asst-group-label">{t('asst.examples')}</span>
              {hint.examples.slice(0, 2).map((ex) => (
                <button
                  key={ex}
                  type="button"
                  className="asst-example-chip mono"
                  dir="ltr"
                  onClick={() => onUseExample(ex)}
                >
                  {ex}
                </button>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
};

export const AssistantBar = React.memo(AssistantBarInner);
AssistantBar.displayName = 'AssistantBar';
