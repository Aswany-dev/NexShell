import React, { useEffect, useMemo, useState } from 'react';
import {
  Brain,
  CalendarCheck,
  CheckCircle2,
  Compass,
  Download,
  FileUp,
  Flame,
  GitBranch,
  Pencil,
  Play,
  Plus,
  Route,
  ShieldAlert,
  Trash2,
  Trophy,
  Wrench,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type {
  ActiveLab,
  AssessmentSubmission,
  AssistantMode,
  ChallengeScenario,
  CursorStyle,
  DistroProfile,
  ErrorMode,
  IncidentScenarioCard,
  LearningTrackIndex,
  Lesson,
  LevelIndex,
  ProgressSummary,
  TabSnapshot,
  TerminalMode,
  TroubleshootingScenarioCard,
  UnlockedAchievement,
  VerificationReport,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { ProgressBar } from '../ui/ProgressBar';
import { RichText } from '../ui/RichText';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '../ui/Tabs';
import { HistoryEntry } from '../terminal/TerminalPane';
import { ChallengeCreatorModal } from './ChallengeCreatorModal';
import { DailyMissionsPanel } from './DailyMissionsPanel';
import { InteractiveLessonWorkspace } from './InteractiveLessonWorkspace';
import { LearningPathView } from './LearningPathView';
import { RetentionDashboard } from './RetentionDashboard';
import { SkillTreeView } from './SkillTreeView';

export type AcademyMode =
  | 'path'
  | 'tracks'
  | 'challenges'
  | 'troubleshoot'
  | 'incidents'
  | 'missions'
  | 'skills'
  | 'review';

const EMPTY_HISTORY: HistoryEntry[] = [];

interface Props {
  levels: LevelIndex[];
  tracks: LearningTrackIndex[];
  scenarios: ChallengeScenario[];
  customScenarios: ChallengeScenario[];
  troubleshootingScenarios?: TroubleshootingScenarioCard[];
  initialLessonId: string | null;
  initialMode?: AcademyMode;
  progress: ProgressSummary;
  focusedTab: TabSnapshot;
  distro: DistroProfile;
  terminalMode: TerminalMode;
  assistantMode: AssistantMode;
  errorMode: ErrorMode;
  cursorStyle: CursorStyle;
  ghostOpacity: number;
  histories: Record<string, HistoryEntry[]>;
  activeLab: ActiveLab | null;
  labCommandsRun: string[];
  verification: VerificationReport | null;
  labCompletedNow: boolean;
  completedLessons: Set<string>;
  completedExercises: Set<string>;
  completedChallenges: Set<string>;
  passedAssessments: Set<string>;
  retentionReviewsEnabled: boolean;
  onStartExercise: (lessonId: string, idx: number, stayInStudio?: boolean) => Promise<void>;
  onStartChallenge: (lessonId: string, stayInStudio?: boolean) => Promise<void>;
  onStartScenario: (scenarioId: string) => void;
  onStartTroubleshooting?: (scenarioId: string) => void;
  onStartIncident?: (incidentId: string) => void;
  onStartDailyMission?: (missionId: string) => void;
  onExecute: (tabId: string, cmd: string) => Promise<{ verification: VerificationReport | null } | void>;
  onClearTab: (tabId: string) => void;
  onToggleErrorMode: () => void;
  onAssistantModeChange: (mode: AssistantMode) => void;
  onSaveCustomChallenge: (challenge: ChallengeScenario) => Promise<ChallengeScenario[]>;
  onDeleteCustomChallenge: (challengeId: string) => Promise<void>;
  onExportCustomChallenge: (challengeId: string) => Promise<void>;
  onImportCustomChallenge: (rawJson: string) => Promise<ChallengeScenario>;
  onAssessmentSubmitted: (sub: AssessmentSubmission) => void;
  onRetentionProgress: (progress: ProgressSummary, unlocked: UnlockedAchievement[]) => void;
  onConsumeInitialLesson?: () => void;
  notify: (msg: string) => void;
}

function difficultyTone(diff: string): 'accent' | 'warning' | 'danger' | 'neutral' {
  const d = diff.toLowerCase();
  if (d === 'beginner') return 'accent';
  if (d === 'intermediate') return 'warning';
  if (d === 'advanced' || d === 'professional') return 'danger';
  return 'neutral';
}

export const AcademyView: React.FC<Props> = ({
  levels,
  tracks,
  scenarios,
  customScenarios,
  troubleshootingScenarios = [],
  initialLessonId,
  initialMode = 'path',
  progress,
  focusedTab,
  distro,
  terminalMode,
  assistantMode,
  errorMode,
  cursorStyle,
  ghostOpacity,
  histories,
  activeLab,
  labCommandsRun,
  verification,
  labCompletedNow,
  completedLessons,
  completedExercises,
  completedChallenges,
  passedAssessments,
  retentionReviewsEnabled,
  onStartExercise,
  onStartChallenge,
  onStartScenario,
  onStartTroubleshooting,
  onStartIncident,
  onStartDailyMission,
  onExecute,
  onClearTab,
  onToggleErrorMode,
  onAssistantModeChange,
  onSaveCustomChallenge,
  onDeleteCustomChallenge,
  onExportCustomChallenge,
  onImportCustomChallenge,
  onAssessmentSubmitted,
  onRetentionProgress,
  onConsumeInitialLesson,
  notify,
}) => {
  const { t, translateTrack, translateDifficulty } = useI18n();
  const [mode, setMode] = useState<AcademyMode>(initialMode);
  const [activeLessonId, setActiveLessonId] = useState<string | null>(initialLessonId);
  const [lessonState, setLessonState] = useState<{ id: string; data: Lesson } | null>(null);
  const [diffFilter, setDiffFilter] = useState<string>('All');
  const [tsDiffFilter, setTsDiffFilter] = useState<string>('All');
  const [tsCatFilter, setTsCatFilter] = useState<string>('all');
  const [incidents, setIncidents] = useState<IncidentScenarioCard[]>([]);
  const [incSevFilter, setIncSevFilter] = useState<string>('All');
  const [creatorState, setCreatorState] = useState<{
    open: boolean;
    mode: 'create' | 'edit' | 'import';
    editing: ChallengeScenario | null;
  }>({ open: false, mode: 'create', editing: null });

  useEffect(() => {
    let alive = true;
    api
      .listIncidents()
      .then((list) => {
        if (alive) setIncidents(list);
      })
      .catch(() => {
        if (alive) setIncidents([]);
      });
    return () => {
      alive = false;
    };
  }, [progress.xp, mode]);

  // Sync incoming deep-link lesson id
  useEffect(() => {
    if (initialLessonId) {
      onConsumeInitialLesson?.();
    }
  }, [initialLessonId, onConsumeInitialLesson]);

  useEffect(() => {
    if (!activeLessonId) return;
    let alive = true;
    api
      .getLessonDetail(activeLessonId)
      .then((data) => {
        if (alive) setLessonState({ id: activeLessonId, data });
      })
      .catch(() => {
        if (alive) setLessonState(null);
      });
    return () => {
      alive = false;
    };
  }, [activeLessonId]);

  const orderedLessonIds = useMemo(() => {
    const out: string[] = [];
    for (const lvl of levels) {
      for (const ls of lvl.lesson_summaries) out.push(ls.id);
    }
    return out;
  }, [levels]);

  const totalUniqueLessons = useMemo(() => {
    const s = new Set<string>();
    for (const tr of tracks) {
      for (const l of tr.lesson_summaries) s.add(l.id);
    }
    return s.size || 30;
  }, [tracks]);

  const recommendedLessonId = useMemo(() => {
    return orderedLessonIds.find((id) => !completedLessons.has(id)) || orderedLessonIds[0] || 'l1-intro';
  }, [orderedLessonIds, completedLessons]);

  const scenarioMap = useMemo(() => new Map(scenarios.map((s) => [s.id, s])), [scenarios]);
  const combinedScenarios = [
    ...scenarios.map((sc) => ({ sc, isCustom: false })),
    ...customScenarios.map((sc) => ({ sc, isCustom: true })),
  ];
  const filteredScenarios =
    diffFilter === 'All'
      ? combinedScenarios
      : combinedScenarios.filter((x) => x.sc.difficulty.toLowerCase() === diffFilter.toLowerCase());

  // Open unified 3-Area Interactive Lesson Studio whenever a lesson is active
  if (activeLessonId) {
    const loadedLesson = lessonState?.id === activeLessonId ? lessonState.data : null;
    if (!loadedLesson) {
      return (
        <div className="page-scroll" style={{ color: 'var(--text-muted)' }}>
          Loading interactive lesson studio...
        </div>
      );
    }
    const idx = orderedLessonIds.indexOf(activeLessonId);
    const nextLessonId = idx >= 0 && idx + 1 < orderedLessonIds.length ? orderedLessonIds[idx + 1] : null;
    return (
      <InteractiveLessonWorkspace
        key={loadedLesson.id}
        lesson={loadedLesson}
        nextLessonId={nextLessonId}
        tab={focusedTab}
        distro={distro}
        terminalMode={terminalMode}
        assistantMode={assistantMode}
        errorMode={errorMode}
        cursorStyle={cursorStyle}
        ghostOpacity={ghostOpacity}
        entries={histories[focusedTab.id] ?? EMPTY_HISTORY}
        activeLab={activeLab}
        labCommandsRun={labCommandsRun}
        verification={verification}
        labCompletedNow={labCompletedNow}
        completedExercises={completedExercises}
        completedChallenges={completedChallenges}
        passedAssessments={passedAssessments}
        retentionReviewsEnabled={retentionReviewsEnabled}
        onBack={() => setActiveLessonId(null)}
        onSelectLesson={(lid) => setActiveLessonId(lid)}
        onStartExercise={(lid, i) => onStartExercise(lid, i, true)}
        onStartChallenge={(lid) => onStartChallenge(lid, true)}
        onExecute={(cmd) => onExecute(focusedTab.id, cmd)}
        onClearLocal={() => onClearTab(focusedTab.id)}
        onToggleErrorMode={onToggleErrorMode}
        onAssistantModeChange={onAssistantModeChange}
        onAssessmentSubmitted={onAssessmentSubmitted}
        onRetentionProgress={onRetentionProgress}
      />
    );
  }

  const curriculumPct = Math.round((completedLessons.size / Math.max(1, totalUniqueLessons)) * 100);
  const dueReviewCount = progress.retention_due_count ?? 0;

  const handleSaveAndLaunch = async (payload: ChallengeScenario) => {
    const list = await onSaveCustomChallenge(payload);
    const saved =
      list.find((c) => c.title === payload.title) || list[list.length - 1];
    if (saved) onStartScenario(saved.id);
  };

  return (
    <div className="academy-shell">
      <div className="academy-overview-band">
        <div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
            <h1 className="page-title">{t('acad.title')}</h1>
            <Badge tone="accent">Lv {progress.level} · {progress.level_title}</Badge>
          </div>
          <p className="page-subtitle">
            {tracks.length} tracks · {totalUniqueLessons} hands-on lessons · {scenarios.length + customScenarios.length} real-world challenges
          </p>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 20, flexWrap: 'wrap' }}>
          <div className="academy-metrics tabular">
            <div>
              <div className="academy-metric-num">{curriculumPct}%</div>
              <div className="academy-metric-lbl">{completedLessons.size}/{totalUniqueLessons} done</div>
            </div>
            <div>
              <div className="academy-metric-num">{progress.xp} XP</div>
              <div className="academy-metric-lbl">total earned</div>
            </div>
            <div>
              <div className="academy-metric-num" style={{ color: 'var(--amber)', display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                <Flame size={14} /> {progress.current_streak}d
              </div>
              <div className="academy-metric-lbl">streak</div>
            </div>
          </div>

          <Button
            variant="primary"
            size="md"
            onClick={() => setActiveLessonId(recommendedLessonId)}
          >
            <Play size={14} /> {t('acad.continueRecommended')}
          </Button>
        </div>
      </div>

      <Tabs
        value={mode}
        onValueChange={(v) => setMode(v as AcademyMode)}
        style={{ display: 'flex', flexDirection: 'column', flex: 1, minHeight: 0 }}
      >
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12, padding: '12px 28px 0', flexWrap: 'wrap' }}>
          <TabsList>
            <TabsTrigger value="path">
              <Route size={13} /> {t('acad.path')}
            </TabsTrigger>
            <TabsTrigger value="tracks">
              <Compass size={13} /> {t('acad.tracks')} ({tracks.length})
            </TabsTrigger>
            <TabsTrigger value="challenges">
              <Trophy size={13} /> {t('acad.challenges')} ({scenarios.length + customScenarios.length})
            </TabsTrigger>
            <TabsTrigger value="troubleshoot">
              <Wrench size={13} /> {t('ts.tab')} ({troubleshootingScenarios.length})
            </TabsTrigger>
            <TabsTrigger value="incidents">
              <ShieldAlert size={13} /> {t('inc.tab')} ({incidents.length})
            </TabsTrigger>
            <TabsTrigger value="missions">
              <CalendarCheck size={13} /> {t('mission.tab')}
            </TabsTrigger>
            <TabsTrigger value="skills">
              <GitBranch size={13} /> {t('skill.tab')}
            </TabsTrigger>
            <TabsTrigger value="review">
              <Brain size={13} /> {t('retention.tab')}
              {dueReviewCount > 0 && <Badge tone="warning">{dueReviewCount}</Badge>}
            </TabsTrigger>
          </TabsList>

          {mode === 'challenges' && (
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', alignItems: 'center' }}>
              <Button
                variant="primary"
                size="xs"
                onClick={() => setCreatorState({ open: true, mode: 'create', editing: null })}
              >
                <Plus size={12} /> {t('acad.createCustom')}
              </Button>
              <Button
                variant="secondary"
                size="xs"
                onClick={() => setCreatorState({ open: true, mode: 'import', editing: null })}
              >
                <FileUp size={12} /> {t('acad.importJson')}
              </Button>
              {['All', 'Beginner', 'Intermediate', 'Advanced'].map((d) => (
                <Button
                  key={d}
                  variant={diffFilter === d ? 'subtle' : 'ghost'}
                  size="xs"
                  active={diffFilter === d}
                  onClick={() => setDiffFilter(d)}
                >
                  {d === 'All' ? t('acad.all') : translateDifficulty(d)}
                </Button>
              ))}
            </div>
          )}
        </div>

        <div className="page-scroll" style={{ paddingTop: 18 }}>
          <TabsContent value="path">
            <LearningPathView
              levels={levels}
              completedLessons={completedLessons}
              onSelectLesson={(lid) => setActiveLessonId(lid)}
            />
          </TabsContent>

          <TabsContent value="tracks">
            <div className="tracks-grid">
              {tracks.map((track) => {
                const loc = translateTrack(track.id, track.title, track.description);
                const doneL = track.lesson_summaries.filter((l) => completedLessons.has(l.id)).length;
                const doneC = track.challenge_ids.filter((id) => completedChallenges.has(id)).length;
                const totalItems = Math.max(1, track.lesson_summaries.length + track.challenge_ids.length);
                const pct = Math.round(((doneL + doneC) / totalItems) * 100);
                return (
                  <article key={track.id} className="track-card">
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 8 }}>
                      <h2 style={{ fontSize: 14, fontWeight: 650 }}>
                        {track.order}. {loc.title}
                      </h2>
                      <Badge tone={difficultyTone(track.difficulty)}>
                        {translateDifficulty(track.difficulty)}
                      </Badge>
                    </div>
                    <p style={{ fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.45 }}>
                      {loc.description}
                    </p>
                    <ProgressBar value={pct} height={4} />
                    <div className="track-lesson-list">
                      {track.lesson_summaries.map((ls) => {
                        const done = completedLessons.has(ls.id);
                        return (
                          <button
                            key={ls.id}
                            type="button"
                            className="lesson-nav-btn"
                            onClick={() => setActiveLessonId(ls.id)}
                          >
                            <div style={{ minWidth: 0 }}>
                              <div style={{ fontWeight: 500, fontSize: 12, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                                {ls.title}
                              </div>
                              <div style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>
                                {ls.duration_min}m · {ls.exercise_count} labs · +{ls.xp_reward} XP
                              </div>
                            </div>
                            {done ? (
                              <CheckCircle2 size={14} style={{ color: 'var(--accent)', flexShrink: 0 }} />
                            ) : (
                              <Play size={11} style={{ color: 'var(--text-muted)', flexShrink: 0 }} />
                            )}
                          </button>
                        );
                      })}
                      {track.challenge_ids.map((cid) => {
                        const sc = scenarioMap.get(cid);
                        if (!sc) return null;
                        const done = completedChallenges.has(sc.id);
                        return (
                          <button
                            key={cid}
                            type="button"
                            className="lesson-nav-btn"
                            onClick={() => onStartScenario(sc.id)}
                          >
                            <div style={{ display: 'flex', alignItems: 'center', gap: 6, minWidth: 0 }}>
                              <Trophy size={12} style={{ color: 'var(--amber)', flexShrink: 0 }} />
                              <span style={{ fontSize: 11.5, fontWeight: 500, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                                #{sc.number} {sc.title}
                              </span>
                            </div>
                            {done ? (
                              <CheckCircle2 size={13} style={{ color: 'var(--accent)', flexShrink: 0 }} />
                            ) : (
                              <Play size={11} style={{ color: 'var(--cyan)', flexShrink: 0 }} />
                            )}
                          </button>
                        );
                      })}
                    </div>
                  </article>
                );
              })}
            </div>
          </TabsContent>

          <TabsContent value="challenges">
            <div className="challenge-grid">
              {filteredScenarios.map(({ sc, isCustom }) => {
                const done = completedChallenges.has(sc.id);
                return (
                  <article key={sc.id} className={`panel-card challenge-card ${done ? 'completed' : ''}`}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                        <Badge tone={isCustom ? 'info' : 'neutral'}>
                          {isCustom ? t('acad.custom') : `#${sc.number}`}
                        </Badge>
                        <Badge tone={difficultyTone(sc.difficulty)}>
                          {translateDifficulty(sc.difficulty)}
                        </Badge>
                        <Badge>~{sc.estimated_min}m</Badge>
                        <Badge tone="accent">+{sc.xp} XP</Badge>
                      </div>
                      {done && (
                        <Badge tone="accent">
                          <CheckCircle2 size={11} /> {t('acad.solved')}
                        </Badge>
                      )}
                    </div>
                    <h2 style={{ fontSize: 15, fontWeight: 650 }}>{sc.title}</h2>
                    <div className="scenario-callout">
                      <p style={{ fontSize: 12, lineHeight: 1.45, color: 'var(--text-secondary)' }}>
                        <RichText text={sc.scenario} />
                      </p>
                    </div>
                    <p style={{ fontSize: 12.5, lineHeight: 1.5, color: 'var(--text-primary)' }}>
                      <RichText text={sc.prompt} />
                    </p>
                    <div style={{ display: 'flex', flexWrap: 'wrap', gap: 4 }} dir="ltr">
                      {sc.commands_covered.map((cmd) => (
                        <code key={cmd} className="inline-code" style={{ fontSize: 10.5 }}>
                          {cmd}
                        </code>
                      ))}
                    </div>
                    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, marginTop: 'auto', paddingTop: 6, flexWrap: 'wrap' }}>
                      {isCustom ? (
                        <div style={{ display: 'flex', gap: 4 }}>
                          <Button variant="ghost" size="xs" onClick={() => setCreatorState({ open: true, mode: 'edit', editing: sc })}>
                            <Pencil size={11} /> {t('acad.edit')}
                          </Button>
                          <Button variant="ghost" size="xs" onClick={() => void onExportCustomChallenge(sc.id).catch((e) => notify(String(e)))}>
                            <Download size={11} /> {t('acad.export')}
                          </Button>
                          <Button variant="danger" size="xs" iconOnly onClick={() => void onDeleteCustomChallenge(sc.id).catch((e) => notify(String(e)))} aria-label={t('acad.delete')}>
                            <Trash2 size={11} />
                          </Button>
                        </div>
                      ) : (
                        <span style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                          Live guided &amp; verified in terminal
                        </span>
                      )}
                      <Button variant="primary" size="xs" onClick={() => onStartScenario(sc.id)}>
                        <Play size={12} /> {done ? t('acad.replay') : t('acad.launch')}
                      </Button>
                    </div>
                  </article>
                );
              })}
            </div>
          </TabsContent>

          <TabsContent value="troubleshoot">
            <div style={{ marginBottom: 14 }}>
              <p style={{ fontSize: 12.5, color: 'var(--text-secondary)', marginBottom: 10 }}>
                {t('ts.subtitle')}
              </p>
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginBottom: 8 }}>
                {['All', 'Beginner', 'Intermediate', 'Advanced'].map((d) => (
                  <Button
                    key={d}
                    size="xs"
                    variant={tsDiffFilter === d ? 'primary' : 'secondary'}
                    onClick={() => setTsDiffFilter(d)}
                  >
                    {d === 'All' ? d : translateDifficulty(d)}
                  </Button>
                ))}
              </div>
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                {['all', ...Array.from(new Set(troubleshootingScenarios.map((s) => s.category))).sort()].map((cat) => (
                  <Button
                    key={cat}
                    size="xs"
                    variant={tsCatFilter === cat ? 'secondary' : 'ghost'}
                    onClick={() => setTsCatFilter(cat)}
                  >
                    {cat === 'all' ? t('ts.allCategories') : cat}
                  </Button>
                ))}
              </div>
            </div>
            <div className="challenge-grid">
              {troubleshootingScenarios
                .filter((sc) =>
                  (tsDiffFilter === 'All' || sc.difficulty.toLowerCase() === tsDiffFilter.toLowerCase()) &&
                  (tsCatFilter === 'all' || sc.category === tsCatFilter),
                )
                .map((sc) => (
                  <article key={sc.id} className={`panel-card challenge-card ${sc.solved ? 'completed' : ''}`}>
                    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6, flexWrap: 'wrap' }}>
                      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', alignItems: 'center' }}>
                        <Badge tone={difficultyTone(sc.difficulty)}>{translateDifficulty(sc.difficulty)}</Badge>
                        <Badge>{sc.category}</Badge>
                        <Badge tone="accent">+{sc.xp} XP</Badge>
                      </div>
                      {sc.solved && (
                        <Badge tone="accent">
                          <CheckCircle2 size={11} /> {t('ts.solved')}
                        </Badge>
                      )}
                    </div>
                    <div>
                      <div style={{ fontWeight: 650, fontSize: 14 }}>
                        #{sc.number} · {sc.title}
                      </div>
                      <p style={{ fontSize: 12.5, color: 'var(--text-secondary)', lineHeight: 1.5, marginTop: 6 }}>
                        <RichText text={sc.symptoms} />
                      </p>
                    </div>
                    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, marginTop: 'auto', paddingTop: 6, flexWrap: 'wrap' }}>
                      <span style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                        ~{sc.estimated_min} min · {sc.hint_count} hints
                      </span>
                      <Button
                        variant="primary"
                        size="xs"
                        onClick={() => onStartTroubleshooting?.(sc.id)}
                      >
                        <Wrench size={12} /> {sc.solved ? t('acad.replay') : t('ts.investigate')}
                      </Button>
                    </div>
                  </article>
                ))}
            </div>
          </TabsContent>

          <TabsContent value="incidents">
            <div style={{ marginBottom: 14 }}>
              <p style={{ fontSize: 12.5, color: 'var(--text-secondary)', marginBottom: 10 }}>
                {t('inc.subtitle')}
              </p>
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                {['All', 'SEV-1', 'SEV-2'].map((sev) => (
                  <Button
                    key={sev}
                    size="xs"
                    variant={incSevFilter === sev ? 'primary' : 'secondary'}
                    onClick={() => setIncSevFilter(sev)}
                  >
                    {sev === 'All' ? t('inc.allSeverities') : sev}
                  </Button>
                ))}
              </div>
            </div>
            <div className="challenge-grid">
              {incidents
                .filter((inc) => incSevFilter === 'All' || inc.severity === incSevFilter)
                .map((inc) => (
                  <article key={inc.id} className={`panel-card challenge-card ${inc.solved ? 'completed' : ''}`}>
                    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6, flexWrap: 'wrap' }}>
                      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', alignItems: 'center' }}>
                        <Badge tone={inc.severity === 'SEV-1' ? 'danger' : 'warning'}>{inc.severity}</Badge>
                        <Badge>{inc.code}</Badge>
                        <Badge tone={difficultyTone(inc.difficulty)}>{translateDifficulty(inc.difficulty)}</Badge>
                        <Badge tone="accent">+{inc.xp} XP</Badge>
                      </div>
                      {inc.solved && (
                        <Badge tone="accent">
                          <CheckCircle2 size={11} /> {t('inc.solved')}
                        </Badge>
                      )}
                    </div>
                    <h2 style={{ fontSize: 14.5, fontWeight: 650 }}>{inc.title}</h2>
                    <div className={`inc-alert-box ${inc.severity === 'SEV-2' ? 'is-sev2' : ''}`}>
                      {inc.alert_summary}
                    </div>
                    <p style={{ fontSize: 12.5, color: 'var(--text-secondary)', lineHeight: 1.5 }}>
                      <RichText text={inc.symptoms} />
                    </p>
                    <div style={{ display: 'flex', flexWrap: 'wrap', gap: 4 }} dir="ltr">
                      {inc.commands_covered.map((cmd) => (
                        <code key={cmd} className="inline-code" style={{ fontSize: 10.5 }}>
                          {cmd}
                        </code>
                      ))}
                    </div>
                    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, marginTop: 'auto', paddingTop: 6, flexWrap: 'wrap' }}>
                      <span style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                        ~{inc.estimated_min} min · {inc.hint_count} hints
                      </span>
                      <Button
                        variant="primary"
                        size="xs"
                        onClick={() => onStartIncident?.(inc.id)}
                      >
                        <ShieldAlert size={12} /> {inc.solved ? t('acad.replay') : t('inc.respond')}
                      </Button>
                    </div>
                  </article>
                ))}
            </div>
          </TabsContent>

          <TabsContent value="missions">
            <DailyMissionsPanel
              onStartMission={(mid) => onStartDailyMission?.(mid)}
              refreshKey={progress.xp}
            />
          </TabsContent>

          <TabsContent value="skills">
            <SkillTreeView
              onOpenLesson={(lid) => {
                setMode('path');
                setActiveLessonId(lid);
              }}
              onStartScenario={onStartScenario}
              onStartTroubleshooting={onStartTroubleshooting}
            />
          </TabsContent>

          <TabsContent value="review">
            <RetentionDashboard
              onProgressUpdated={onRetentionProgress}
              onStartFirstLesson={() => {
                setMode('path');
                setActiveLessonId(recommendedLessonId);
              }}
              onOpenLesson={(lid) => {
                setMode('path');
                setActiveLessonId(lid);
              }}
              onTryCommand={(cmd) => {
                void onExecute(focusedTab.id, cmd);
              }}
              onStartTroubleshooting={onStartTroubleshooting}
              onLaunchScenario={onStartScenario}
            />
          </TabsContent>
        </div>
      </Tabs>

      {creatorState.open && (
        <ChallengeCreatorModal
          initialMode={creatorState.mode}
          editingChallenge={creatorState.editing}
          onClose={() => setCreatorState({ open: false, mode: 'create', editing: null })}
          onSave={onSaveCustomChallenge}
          onSaveAndLaunch={handleSaveAndLaunch}
          onImportJson={onImportCustomChallenge}
          notify={notify}
        />
      )}
    </div>
  );
};
