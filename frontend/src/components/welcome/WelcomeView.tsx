import React, { useState } from 'react';
import { motion } from 'motion/react';
import {
  ArrowLeft,
  ArrowRight,
  Award,
  BookOpen,
  Check,
  Code2,
  Flame,
  GraduationCap,
  Maximize2,
  Moon,
  Sparkles,
  Sun,
  Terminal,
  Trophy,
  Volume2,
} from 'lucide-react';
import type {
  AccentColor,
  AppSettings,
  AssistantMode,
  DistroId,
  DistroProfile,
  ExperienceLevel,
  LessonSummary,
  ProgressSummary,
  TabSnapshot,
  UnlockedAchievement,
} from '../../api/types';
import { useI18n } from '../../i18n/context';
import { Badge } from '../ui/Badge';
import { BrandMark } from '../ui/BrandMark';
import { Button } from '../ui/Button';
import { ProgressBar } from '../ui/ProgressBar';
import { Switch } from '../ui/Switch';
import { DailyMissionsPanel } from '../academy/DailyMissionsPanel';

interface OnboardingProps {
  mode: 'onboarding';
  distros: DistroProfile[];
  settings: AppSettings;
  onComplete: (patch: {
    distro: DistroId;
    experience_level: ExperienceLevel;
    assistant_mode: AssistantMode;
    theme: string;
    accent_color: AccentColor;
    sound_enabled: boolean;
    startLesson: boolean;
  }) => Promise<void>;
}

interface HomeProps {
  mode: 'home';
  activeDistro: DistroProfile;
  progress: ProgressSummary;
  lastTab: TabSnapshot | null;
  openTabsCount: number;
  recommendedLesson: LessonSummary | null;
  recentAchievements: UnlockedAchievement[];
  totalLessons: number;
  onContinueLesson: (lessonId: string) => void;
  onResumeTerminal: () => void;
  onOpenChallenges: () => void;
  onOpenPlayground: () => void;
  onOpenDocs: () => void;
  onStartDailyMission?: (missionId: string) => void;
  onEnterImmersive?: () => void;
}

type Props = OnboardingProps | HomeProps;

const ACCENT_OPTIONS: { id: AccentColor; label: string; color: string }[] = [
  { id: 'emerald', label: 'Emerald', color: '#10b981' },
  { id: 'sky', label: 'Sky', color: '#0ea5e9' },
  { id: 'amber', label: 'Amber', color: '#f59e0b' },
  { id: 'coral', label: 'Coral', color: '#f97316' },
  { id: 'teal', label: 'Teal', color: '#14b8a6' },
  { id: 'slate', label: 'Slate', color: '#94a3b8' },
];

export const WelcomeView: React.FC<Props> = (props) => {
  const { t } = useI18n();
  const [step, setStep] = useState(0); // 0 = hero intro, 1..4 = quick setup
  const [distro, setDistro] = useState<DistroId>(
    props.mode === 'onboarding' ? props.settings.active_distro : 'ubuntu',
  );
  const [experience, setExperience] = useState<ExperienceLevel>(
    props.mode === 'onboarding' ? props.settings.experience_level || 'beginner' : 'beginner',
  );
  const [assist, setAssist] = useState<AssistantMode>(
    props.mode === 'onboarding' ? props.settings.assistant_mode : 'guided',
  );
  const [theme, setTheme] = useState<string>(
    props.mode === 'onboarding' ? props.settings.theme : 'nexshell-dark',
  );
  const [accent, setAccent] = useState<AccentColor>(
    props.mode === 'onboarding' ? props.settings.accent_color || 'emerald' : 'emerald',
  );
  const [soundEnabled, setSoundEnabled] = useState<boolean>(
    props.mode === 'onboarding' ? props.settings.sound_enabled : true,
  );
  const [saving, setSaving] = useState(false);

  if (props.mode === 'home') {
    const {
      activeDistro,
      progress,
      lastTab,
      openTabsCount,
      recommendedLesson,
      recentAchievements,
      totalLessons,
      onContinueLesson,
      onResumeTerminal,
      onOpenChallenges,
      onOpenPlayground,
      onOpenDocs,
      onStartDailyMission,
      onEnterImmersive,
    } = props;

    const lvlPct = Math.round((progress.xp_in_level / Math.max(1, progress.xp_for_next_level)) * 100);
    const goalPct = Math.min(100, Math.round((progress.today_xp / Math.max(1, progress.daily_xp_goal)) * 100));
    const lastCommand = lastTab?.history.length ? lastTab.history[lastTab.history.length - 1] : null;

    return (
      <div className="page-scroll">
        <div className="home-grid">
          <div className="home-hero-row">
            <div>
              <h1 className="home-greeting">{t('welcome.returningTitle')}</h1>
              <p className="page-subtitle">
                Level {progress.level} · {progress.active_title || progress.level_title} — ready for your next terminal session.
              </p>
            </div>
            <Badge tone="accent">
              <Flame size={12} /> {progress.current_streak}d streak
            </Badge>
          </div>

          <div className="home-stats-strip tabular">
            <div className="home-stat-item" style={{ minWidth: 150 }}>
              <span className="home-stat-label">Level {progress.level} Progress</span>
              <span className="home-stat-val">{progress.xp} XP</span>
              <ProgressBar value={lvlPct} height={4} />
            </div>
            <div className="home-stat-item" style={{ minWidth: 150 }}>
              <span className="home-stat-label">Daily Goal</span>
              <span className="home-stat-val">
                {progress.today_xp}/{progress.daily_xp_goal} XP
              </span>
              <ProgressBar value={goalPct} tone="info" height={4} />
            </div>
            <div className="home-stat-item">
              <span className="home-stat-label">Lessons Completed</span>
              <span className="home-stat-val">
                {progress.completed_lessons_count}/{totalLessons}
              </span>
            </div>
            <div className="home-stat-item">
              <span className="home-stat-label">Achievements</span>
              <span className="home-stat-val">
                {progress.achievements_count}/{progress.total_achievements}
              </span>
            </div>
          </div>

          <div className="home-primary-grid">
            <div className="home-cta-card is-featured">
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                <Badge tone="accent">{t('welcome.recommendedLesson')}</Badge>
                {recommendedLesson && (
                  <span className="tabular" style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                    {recommendedLesson.duration_min} min · +{recommendedLesson.xp_reward} XP
                  </span>
                )}
              </div>
              <h2 style={{ fontSize: 20, fontWeight: 700, letterSpacing: '-0.02em' }}>
                {recommendedLesson ? recommendedLesson.title : 'All core lessons complete!'}
              </h2>
              <p style={{ fontSize: 13, color: 'var(--text-secondary)', lineHeight: 1.55 }}>
                {recommendedLesson
                  ? recommendedLesson.summary
                  : 'Revisit realistic troubleshooting scenarios or experiment inside the Bash Scripting Playground.'}
              </p>
              {recommendedLesson && (
                <div style={{ display: 'flex', flexWrap: 'wrap', gap: 5 }} dir="ltr">
                  {recommendedLesson.commands_covered.slice(0, 5).map((cmd) => (
                    <code key={cmd} className="inline-code">
                      {cmd}
                    </code>
                  ))}
                </div>
              )}
              <div style={{ marginTop: 'auto', paddingTop: 6 }}>
                <Button
                  variant="primary"
                  size="md"
                  onClick={() =>
                    recommendedLesson ? onContinueLesson(recommendedLesson.id) : onOpenChallenges()
                  }
                >
                  <GraduationCap size={15} />
                  {recommendedLesson ? t('acad.continueRecommended') : 'Open Challenges'}
                  <ArrowRight size={14} />
                </Button>
              </div>
            </div>

            <div className="home-cta-card">
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                <Badge>{t('welcome.resumeTerminal')}</Badge>
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontSize: 11.5, color: 'var(--text-muted)' }}>
                  <span className="distro-dot" style={{ background: activeDistro.accent_color }} />
                  {activeDistro.name}
                </span>
              </div>
              <h2 style={{ fontSize: 16, fontWeight: 650 }}>
                {lastTab?.title || `${activeDistro.name} Terminal`}
              </h2>
              <div className="code-block" dir="ltr" style={{ fontSize: 11.5, color: 'var(--text-secondary)' }}>
                <div>cwd: <span style={{ color: 'var(--text-primary)' }}>{lastTab?.cwd || '~'}</span></div>
                {lastCommand && (
                  <div style={{ marginTop: 3 }}>
                    last: <span style={{ color: 'var(--tok-cmd)' }}>$ {lastCommand}</span>
                  </div>
                )}
                <div style={{ marginTop: 3, color: 'var(--text-muted)' }}>
                  {openTabsCount} open tab{openTabsCount === 1 ? '' : 's'} restored
                </div>
              </div>
              <div style={{ marginTop: 'auto', paddingTop: 6 }}>
                <Button variant="secondary" size="md" onClick={onResumeTerminal}>
                  <Terminal size={14} /> {t('welcome.openTerminal')}
                </Button>
              </div>
            </div>
          </div>

          {onStartDailyMission && (
            <DailyMissionsPanel
              compact
              onStartMission={onStartDailyMission}
              refreshKey={progress.xp}
            />
          )}

          <div className="home-quick-row">
            <button type="button" className="home-quick-tile" onClick={onOpenChallenges}>
              <div className="welcome-feat-icon"><Trophy size={15} /></div>
              <div>
                <div style={{ fontWeight: 600, fontSize: 13 }}>Real-World Challenges</div>
                <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>Troubleshoot simulated incidents</div>
              </div>
            </button>
            <button type="button" className="home-quick-tile" onClick={onOpenPlayground}>
              <div className="welcome-feat-icon"><Code2 size={15} /></div>
              <div>
                <div style={{ fontWeight: 600, fontSize: 13 }}>Bash Playground</div>
                <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>Write &amp; step-debug shell scripts</div>
              </div>
            </button>
            <button type="button" className="home-quick-tile" onClick={onOpenDocs}>
              <div className="welcome-feat-icon"><BookOpen size={15} /></div>
              <div>
                <div style={{ fontWeight: 600, fontSize: 13 }}>Offline Command Docs</div>
                <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>98 commands &amp; guides offline</div>
              </div>
            </button>
            {onEnterImmersive && (
              <button type="button" className="home-quick-tile" onClick={onEnterImmersive}>
                <div className="welcome-feat-icon"><Maximize2 size={15} /></div>
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>{t('set.immersiveTitle')}</div>
                  <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>Fullscreen console shell (F11)</div>
                </div>
              </button>
            )}
          </div>

          {recentAchievements.length > 0 && (
            <section>
              <div className="dock-section-title" style={{ marginBottom: 8 }}>
                {t('welcome.recentAchievements')}
              </div>
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                {recentAchievements.slice(-4).reverse().map((a) => (
                  <div
                    key={a.id}
                    className="panel-card"
                    style={{ padding: '9px 12px', display: 'inline-flex', alignItems: 'center', gap: 8 }}
                  >
                    <Award size={14} style={{ color: 'var(--accent)' }} />
                    <span style={{ fontWeight: 600, fontSize: 12 }}>{a.title}</span>
                  </div>
                ))}
              </div>
            </section>
          )}
        </div>
      </div>
    );
  }

  // First-time Welcome & 4-Step Skippable Onboarding
  const { distros, onComplete } = props;

  const finish = async (startLesson: boolean) => {
    setSaving(true);
    try {
      await onComplete({
        distro,
        experience_level: experience,
        assistant_mode: assist,
        theme,
        accent_color: accent,
        sound_enabled: soundEnabled,
        startLesson,
      });
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="welcome-shell">
      <motion.div
        key={step}
        initial={{ opacity: 0, y: 10 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
        className="welcome-card"
      >
        {step === 0 ? (
          <>
            <div className="welcome-hero-head">
              <div className="welcome-brand-row">
                <BrandMark size={30} />
                <span>NexShell</span>
              </div>
              <h1 className="welcome-title">{t('welcome.title')}</h1>
              <p className="welcome-sub">{t('welcome.sub')}</p>
            </div>

            <div className="welcome-features">
              <div className="welcome-feat">
                <div className="welcome-feat-icon"><Sparkles size={15} /></div>
                <div className="welcome-feat-title">Learn While Typing</div>
                <div className="welcome-feat-desc">
                  Transparent ghost-text commands guide every step right inside the terminal.
                </div>
              </div>
              <div className="welcome-feat">
                <div className="welcome-feat-icon"><Terminal size={15} /></div>
                <div className="welcome-feat-title">Safe Local Sandbox</div>
                <div className="welcome-feat-desc">
                  Practice freely across 5 Linux profiles without touching your real operating system.
                </div>
              </div>
              <div className="welcome-feat">
                <div className="welcome-feat-icon"><GraduationCap size={15} /></div>
                <div className="welcome-feat-title">Structured Mastery</div>
                <div className="welcome-feat-desc">
                  Progress from absolute beginner to confident troubleshooter with 30 interactive lessons.
                </div>
              </div>
            </div>

            <div className="welcome-actions">
              <Button variant="primary" size="md" onClick={() => setStep(1)}>
                {t('welcome.getStarted')} <ArrowRight size={14} />
              </Button>
              <Button variant="ghost" size="md" disabled={saving} onClick={() => void finish(false)}>
                {t('welcome.skipToShell')}
              </Button>
            </div>
          </>
        ) : (
          <>
            <div className="ob-stepper" aria-label={`Setup step ${step} of 4`}>
              {[1, 2, 3, 4].map((s) => (
                <div
                  key={s}
                  className={`ob-step-dot ${s < step ? 'is-done' : s === step ? 'is-active' : ''}`}
                />
              ))}
            </div>

            {step === 1 && (
              <>
                <div>
                  <h2 style={{ fontSize: 20, fontWeight: 700, letterSpacing: '-0.02em' }}>
                    Choose your Linux profile
                  </h2>
                  <p className="page-subtitle">
                    You can switch distributions at any time from the top bar.
                  </p>
                </div>
                <div className="ob-option-grid">
                  {distros.map((d) => {
                    const sel = distro === d.id;
                    return (
                      <button
                        key={d.id}
                        type="button"
                        className={`ob-option ${sel ? 'is-selected' : ''}`}
                        onClick={() => setDistro(d.id)}
                      >
                        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', width: '100%' }}>
                          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7, fontWeight: 600 }}>
                            <span className="distro-dot" style={{ background: d.accent_color }} />
                            {d.name}
                          </span>
                          {d.id === 'ubuntu' && <Badge tone="accent">Recommended</Badge>}
                        </div>
                        <span style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          {d.version} · {d.package_manager}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </>
            )}

            {step === 2 && (
              <>
                <div>
                  <h2 style={{ fontSize: 20, fontWeight: 700, letterSpacing: '-0.02em' }}>
                    What is your Linux experience?
                  </h2>
                  <p className="page-subtitle">
                    This tailors your starting assistance level — nothing is locked.
                  </p>
                </div>
                <div className="ob-option-grid">
                  {(
                    [
                      { id: 'beginner', title: 'Absolute Beginner', desc: 'I have never used a Linux terminal before.', defaultAssist: 'guided' },
                      { id: 'some_experience', title: 'Some Experience', desc: 'I know basic commands like ls and cd.', defaultAssist: 'subtle' },
                      { id: 'developer', title: 'Comfortable User', desc: 'I want hands-on challenges with minimal hand-holding.', defaultAssist: 'off' },
                    ] as { id: ExperienceLevel; title: string; desc: string; defaultAssist: AssistantMode }[]
                  ).map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      className={`ob-option ${experience === opt.id ? 'is-selected' : ''}`}
                      onClick={() => {
                        setExperience(opt.id);
                        setAssist(opt.defaultAssist);
                      }}
                    >
                      <span style={{ fontWeight: 600 }}>{opt.title}</span>
                      <span style={{ fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.45 }}>
                        {opt.desc}
                      </span>
                    </button>
                  ))}
                </div>
              </>
            )}

            {step === 3 && (
              <>
                <div>
                  <h2 style={{ fontSize: 20, fontWeight: 700, letterSpacing: '-0.02em' }}>
                    Choose your learning assistance level
                  </h2>
                  <p className="page-subtitle">
                    Change this live anytime from the top bar or inside any lesson.
                  </p>
                </div>
                <div className="ob-option-grid">
                  {(
                    [
                      { id: 'guided', title: 'Guided', desc: 'Shows full transparent ghost commands and clear token explanations.' },
                      { id: 'subtle', title: 'Assisted', desc: 'Shows syntax structure and partial command nudges without full answers.' },
                      { id: 'off', title: 'Independent', desc: 'Clean terminal with Tab autocomplete only — no automatic hints.' },
                    ] as { id: AssistantMode; title: string; desc: string }[]
                  ).map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      className={`ob-option ${assist === opt.id ? 'is-selected' : ''}`}
                      onClick={() => setAssist(opt.id)}
                    >
                      <span style={{ fontWeight: 600 }}>{opt.title}</span>
                      <span style={{ fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.45 }}>
                        {opt.desc}
                      </span>
                    </button>
                  ))}
                </div>
              </>
            )}

            {step === 4 && (
              <>
                <div>
                  <h2 style={{ fontSize: 20, fontWeight: 700, letterSpacing: '-0.02em' }}>
                    Appearance &amp; comfort
                  </h2>
                  <p className="page-subtitle">
                    Pick a theme, accent color, and gentle audio feedback preference.
                  </p>
                </div>

                <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
                  <button
                    type="button"
                    className={`ob-option ${theme === 'nexshell-dark' ? 'is-selected' : ''}`}
                    onClick={() => setTheme('nexshell-dark')}
                  >
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7, fontWeight: 600 }}>
                      <Moon size={15} /> Obsidian Dark
                    </span>
                    <span style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>Calm low-glare studio surface</span>
                  </button>
                  <button
                    type="button"
                    className={`ob-option ${theme === 'nexshell-light' ? 'is-selected' : ''}`}
                    onClick={() => setTheme('nexshell-light')}
                  >
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7, fontWeight: 600 }}>
                      <Sun size={15} /> Daylight Light
                    </span>
                    <span style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>Crisp warm paper contrast</span>
                  </button>
                </div>

                <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', flexWrap: 'wrap', gap: 14 }}>
                  <div>
                    <div style={{ fontSize: 12, fontWeight: 600, marginBottom: 6 }}>Accent color</div>
                    <div className="accent-swatches">
                      {ACCENT_OPTIONS.map((a) => (
                        <button
                          key={a.id}
                          type="button"
                          className={`accent-swatch ${accent === a.id ? 'is-active' : ''}`}
                          style={{ background: a.color }}
                          aria-label={a.label}
                          onClick={() => setAccent(a.id)}
                        >
                          {accent === a.id && <Check size={13} color="#04130d" strokeWidth={2.5} />}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                    <Volume2 size={15} style={{ color: 'var(--text-secondary)' }} />
                    <span style={{ fontSize: 12.5, fontWeight: 500 }}>Subtle sound cues</span>
                    <Switch
                      checked={soundEnabled}
                      onCheckedChange={setSoundEnabled}
                      aria-label="Enable sound effects"
                    />
                  </div>
                </div>
              </>
            )}

            <div className="ob-footer">
              <Button variant="ghost" onClick={() => setStep((s) => Math.max(0, s - 1))}>
                <ArrowLeft size={13} /> {t('welcome.back')}
              </Button>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                {step < 4 ? (
                  <>
                    <Button variant="ghost" onClick={() => setStep((s) => s + 1)}>
                      {t('welcome.skip')}
                    </Button>
                    <Button variant="primary" onClick={() => setStep((s) => s + 1)}>
                      {t('welcome.next')} <ArrowRight size={13} />
                    </Button>
                  </>
                ) : (
                  <>
                    <Button variant="secondary" disabled={saving} onClick={() => void finish(false)}>
                      {t('welcome.skipToShell')}
                    </Button>
                    <Button variant="primary" disabled={saving} onClick={() => void finish(true)}>
                      {t('welcome.finish')} <ArrowRight size={13} />
                    </Button>
                  </>
                )}
              </div>
            </div>
          </>
        )}
      </motion.div>
    </div>
  );
};
