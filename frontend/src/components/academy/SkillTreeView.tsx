import React, { useCallback, useEffect, useMemo, useState } from 'react';
import {
  ArrowRight,
  BookOpen,
  CheckCircle2,
  GitBranch,
  Lock,
  Play,
  Sparkles,
  Trophy,
  Wrench,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type { SkillNodeView, SkillStatus, SkillTier, SkillTreeSnapshot } from '../../api/types';
import { useI18n } from '../../i18n/context';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { ProgressBar } from '../ui/ProgressBar';

interface Props {
  onOpenLesson: (lessonId: string) => void;
  onStartScenario: (scenarioId: string) => void;
  onStartTroubleshooting?: (scenarioId: string) => void;
}

const TIER_ORDER: SkillTier[] = ['foundations', 'intermediate', 'advanced', 'professional'];

function statusTone(status: SkillStatus): 'accent' | 'info' | 'warning' | 'neutral' {
  if (status === 'mastered') return 'accent';
  if (status === 'in_progress') return 'info';
  if (status === 'available') return 'warning';
  return 'neutral';
}

export const SkillTreeView: React.FC<Props> = ({
  onOpenLesson,
  onStartScenario,
  onStartTroubleshooting,
}) => {
  const { t } = useI18n();
  const [snapshot, setSnapshot] = useState<SkillTreeSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [tierFilter, setTierFilter] = useState<SkillTier | 'all'>('all');
  const [selectedId, setSelectedId] = useState<string>('sk-term-basics');

  const loadTree = useCallback(async () => {
    try {
      const data = await api.getSkillTree();
      setSnapshot(data);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadTree();
  }, [loadTree]);

  const nodeMap = useMemo(() => {
    const m = new Map<string, SkillNodeView>();
    if (snapshot) {
      for (const n of snapshot.nodes) m.set(n.id, n);
    }
    return m;
  }, [snapshot]);

  const selectedNode = useMemo(() => {
    if (!snapshot) return null;
    return nodeMap.get(selectedId) ?? snapshot.nodes[0] ?? null;
  }, [snapshot, nodeMap, selectedId]);

  const directPrereqs = useMemo(
    () => new Set(selectedNode?.prerequisites ?? []),
    [selectedNode],
  );
  const directDependents = useMemo(
    () => new Set(selectedNode?.dependents ?? []),
    [selectedNode],
  );

  const tierLabel = (tier: SkillTier) => {
    switch (tier) {
      case 'foundations': return t('skill.tier.foundations');
      case 'intermediate': return t('skill.tier.intermediate');
      case 'advanced': return t('skill.tier.advanced');
      case 'professional': return t('skill.tier.professional');
    }
  };

  const statusLabel = (status: SkillStatus) => {
    switch (status) {
      case 'mastered': return t('skill.status.mastered');
      case 'in_progress': return t('skill.status.in_progress');
      case 'available': return t('skill.status.available');
      case 'locked': return t('skill.status.locked');
    }
  };

  if (loading || !snapshot) {
    return (
      <div style={{ color: 'var(--text-muted)', fontSize: 13, padding: 12 }}>
        Loading Linux Skill Tree...
      </div>
    );
  }

  const visibleTiers = tierFilter === 'all' ? TIER_ORDER : [tierFilter];

  return (
    <div className="st-root">
      {/* Header & Overall Progression */}
      <div className="panel-card st-header">
        <div className="st-header-top">
          <div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
              <GitBranch size={16} style={{ color: 'var(--accent)' }} />
              <h2 style={{ fontSize: 15.5, fontWeight: 700, margin: 0 }}>{t('skill.title')}</h2>
              <Badge tone="accent">
                {snapshot.mastered_skills}/{snapshot.total_skills} {t('skill.status.mastered')}
              </Badge>
            </div>
            <p style={{ fontSize: 12.5, color: 'var(--text-secondary)', margin: '4px 0 0' }}>
              {t('skill.subtitle')}
            </p>
          </div>

          <div className="st-overall-stat tabular">
            <span className="st-overall-pct mono">{snapshot.overall_pct}%</span>
            <span className="st-overall-lbl">{t('skill.overallMastery')}</span>
          </div>
        </div>

        <ProgressBar value={snapshot.overall_pct} height={5} />

        <div className="st-status-summary tabular">
          <span className="st-dot-item">
            <span className="st-dot is-mastered" /> {snapshot.mastered_skills} {t('skill.status.mastered')}
          </span>
          <span className="st-dot-item">
            <span className="st-dot is-in_progress" /> {snapshot.in_progress_skills} {t('skill.status.in_progress')}
          </span>
          <span className="st-dot-item">
            <span className="st-dot is-available" /> {snapshot.available_skills} {t('skill.status.available')}
          </span>
          <span className="st-dot-item">
            <span className="st-dot is-locked" /> {snapshot.locked_skills} {t('skill.status.locked')}
          </span>
        </div>
      </div>

      {/* Tier Filter Pills */}
      <div className="st-filter-row" role="tablist" aria-label="Skill tier filter">
        <button
          type="button"
          className={`st-filter-pill ${tierFilter === 'all' ? 'is-active' : ''}`}
          onClick={() => setTierFilter('all')}
        >
          {t('skill.allTiers')} ({snapshot.total_skills})
        </button>
        {snapshot.tiers.map((ts) => (
          <button
            key={ts.tier}
            type="button"
            className={`st-filter-pill ${tierFilter === ts.tier ? 'is-active' : ''}`}
            onClick={() => setTierFilter(ts.tier)}
          >
            {tierLabel(ts.tier)} ({ts.mastered}/{ts.total})
          </button>
        ))}
      </div>

      {/* Main Split: 4-Tier DAG + Inspector */}
      <div className="st-workspace">
        <div className="st-dag">
          {visibleTiers.map((tier) => {
            const tierNodes = snapshot.nodes.filter((n) => n.tier === tier);
            const tierMeta = snapshot.tiers.find((x) => x.tier === tier);
            return (
              <section key={tier} className="st-tier-band">
                <div className="st-tier-head">
                  <span className="st-tier-title">{tierLabel(tier)}</span>
                  <span className="mono st-tier-count">
                    {tierMeta ? `${tierMeta.mastered}/${tierMeta.total}` : tierNodes.length}
                  </span>
                </div>
                <div className="st-tier-grid">
                  {tierNodes.map((node) => {
                    const isSelected = selectedNode?.id === node.id;
                    const isPrereq = directPrereqs.has(node.id);
                    const isDependent = directDependents.has(node.id);
                    const classes = [
                      'st-node',
                      `is-${node.status}`,
                      isSelected ? 'is-selected' : '',
                      isPrereq ? 'is-prereq-highlight' : '',
                      isDependent ? 'is-dep-highlight' : '',
                    ]
                      .filter(Boolean)
                      .join(' ');
                    return (
                      <button
                        key={node.id}
                        type="button"
                        className={classes}
                        onClick={() => setSelectedId(node.id)}
                      >
                        <div className="st-node-top">
                          <span className="st-node-icon" aria-hidden="true">
                            {node.status === 'mastered' ? (
                              <CheckCircle2 size={14} />
                            ) : node.status === 'locked' ? (
                              <Lock size={13} />
                            ) : node.status === 'in_progress' ? (
                              <Sparkles size={13} />
                            ) : (
                              <Play size={13} />
                            )}
                          </span>
                          <span className="mono st-node-pct">{node.progress_pct}%</span>
                        </div>
                        <div className="st-node-title">{node.title}</div>
                        <div className="st-node-bar">
                          <div
                            className="st-node-bar-fill"
                            style={{ width: `${node.progress_pct}%` }}
                          />
                        </div>
                        <div className="st-node-meta">
                          <span>{statusLabel(node.status)}</span>
                          <span className="mono">
                            {node.mastered_items}/{node.total_items}
                          </span>
                        </div>
                      </button>
                    );
                  })}
                </div>
              </section>
            );
          })}
        </div>

        {/* Right / Bottom Inspector */}
        <aside className="panel-card st-inspector">
          {!selectedNode ? (
            <p style={{ fontSize: 12.5, color: 'var(--text-muted)', margin: 0 }}>
              {t('skill.selectPrompt')}
            </p>
          ) : (
            <div className="st-inspector-inner">
              <div>
                <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                  <Badge tone={statusTone(selectedNode.status)}>
                    {statusLabel(selectedNode.status)}
                  </Badge>
                  <Badge tone="neutral">{tierLabel(selectedNode.tier)}</Badge>
                </div>
                <h3 style={{ fontSize: 16, fontWeight: 700, margin: '8px 0 4px' }}>
                  {selectedNode.title}
                </h3>
                <p style={{ fontSize: 12.5, color: 'var(--text-secondary)', margin: 0, lineHeight: 1.45 }}>
                  {selectedNode.summary}
                </p>
              </div>

              <div>
                <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 11.5, marginBottom: 4 }}>
                  <span style={{ color: 'var(--text-muted)' }}>Evidence Progress</span>
                  <span className="mono">{selectedNode.progress_pct}%</span>
                </div>
                <ProgressBar value={selectedNode.progress_pct} height={4} />
              </div>

              {/* Prerequisites & Unmet warning */}
              {selectedNode.prerequisites.length > 0 && (
                <div className="st-insp-section">
                  <div className="st-insp-label">{t('skill.prereqs')}</div>
                  {selectedNode.unmet_prerequisites.length > 0 && (
                    <div className="st-unmet-note">{t('skill.unmetPrereqs')}</div>
                  )}
                  <div className="st-chip-row">
                    {selectedNode.prerequisites.map((pid) => {
                      const pnode = nodeMap.get(pid);
                      const met = !selectedNode.unmet_prerequisites.includes(pid);
                      return (
                        <button
                          key={pid}
                          type="button"
                          className={`st-link-chip ${met ? 'is-met' : 'is-unmet'}`}
                          onClick={() => setSelectedId(pid)}
                        >
                          {met ? <CheckCircle2 size={11} /> : <Lock size={11} />}
                          {pnode?.title ?? pid}
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}

              {/* Command Evidence */}
              {selectedNode.command_evidence.length > 0 && (
                <div className="st-insp-section">
                  <div className="st-insp-label">{t('skill.commands')}</div>
                  <div className="st-chip-row">
                    {selectedNode.command_evidence.map((ev) => (
                      <span
                        key={ev.command}
                        className={`st-cmd-chip mono ${ev.practiced ? 'is-practiced' : ''}`}
                        dir="ltr"
                      >
                        {ev.practiced ? '✓ ' : ''}
                        {ev.command}
                        {ev.executions > 0 ? ` (${ev.executions})` : ''}
                      </span>
                    ))}
                  </div>
                </div>
              )}

              {/* Action Items (Lessons / Challenges / Troubleshooting) */}
              {selectedNode.actions.length > 0 && (
                <div className="st-insp-section">
                  <div className="st-insp-label">{t('skill.activities')}</div>
                  <div className="st-action-list">
                    {selectedNode.actions.map((act) => {
                      const Icon =
                        act.kind === 'lesson'
                          ? BookOpen
                          : act.kind === 'troubleshoot'
                            ? Wrench
                            : Trophy;
                      const kindLabel =
                        act.kind === 'lesson'
                          ? t('skill.openLesson')
                          : act.kind === 'troubleshoot'
                            ? t('skill.openTroubleshoot')
                            : t('skill.openChallenge');
                      const handleClick = () => {
                        if (act.kind === 'lesson') onOpenLesson(act.id);
                        else if (act.kind === 'troubleshoot') {
                          if (onStartTroubleshooting) onStartTroubleshooting(act.id);
                          else onStartScenario(act.id);
                        } else {
                          onStartScenario(act.id);
                        }
                      };
                      return (
                        <div key={`${act.kind}-${act.id}`} className="st-action-row">
                          <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0, flex: 1 }}>
                            <Icon size={13} style={{ color: act.completed ? 'var(--accent)' : 'var(--text-muted)', flexShrink: 0 }} />
                            <div style={{ minWidth: 0 }}>
                              <div className="st-action-title">{act.title}</div>
                              <div style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>
                                {kindLabel} {act.completed ? `· ${t('skill.completed')}` : ''}
                              </div>
                            </div>
                          </div>
                          <Button variant={act.completed ? 'ghost' : 'secondary'} size="xs" onClick={handleClick}>
                            {act.completed ? t('skill.revisit') : 'Open'} <ArrowRight size={11} />
                          </Button>
                        </div>
                      );
                    })}
                  </div>
                </div>
              )}

              {/* Dependents */}
              {selectedNode.dependents.length > 0 && (
                <div className="st-insp-section">
                  <div className="st-insp-label">{t('skill.dependents')}</div>
                  <div className="st-chip-row">
                    {selectedNode.dependents.map((did) => {
                      const dnode = nodeMap.get(did);
                      return (
                        <button
                          key={did}
                          type="button"
                          className="st-link-chip"
                          onClick={() => setSelectedId(did)}
                        >
                          {dnode?.title ?? did} <ArrowRight size={10} />
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          )}
        </aside>
      </div>
    </div>
  );
};
