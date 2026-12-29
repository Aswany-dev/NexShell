import React, { useEffect, useMemo, useRef, useState } from 'react';
import { CheckCircle2, FastForward, Loader2 } from 'lucide-react';
import type { DistroProfile, ProgressSummary } from '../../api/types';
import { useI18n } from '../../i18n/context';
import { BrandMark } from '../ui/BrandMark';

interface Props {
  activeDistro: DistroProfile;
  openTabsCount: number;
  workspacesCount: number;
  vfsRevision: number;
  progress: ProgressSummary;
  reducedMotion: boolean;
  onComplete: () => void;
}

const STAGE_INTERVAL_MS = 175;
const REDUCED_MOTION_DISMISS_MS = 350;

export const ImmersiveBootOverlay: React.FC<Props> = ({
  activeDistro,
  openTabsCount,
  workspacesCount,
  vfsRevision,
  progress,
  reducedMotion,
  onComplete,
}) => {
  const { t } = useI18n();
  const skipBtnRef = useRef<HTMLButtonElement>(null);
  const completedRef = useRef(false);

  const prefersReduced = useMemo(() => {
    if (reducedMotion) return true;
    if (typeof window === 'undefined' || !window.matchMedia) return false;
    return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  }, [reducedMotion]);

  const stages = useMemo(
    () => [
      {
        id: 'runtime',
        label: t('boot.stageRuntime'),
        detail: 'nexshell-shell + isolated sandbox',
      },
      {
        id: 'distro',
        label: t('boot.stageDistro'),
        detail: `${activeDistro.name} ${activeDistro.version} · ${activeDistro.package_manager}`,
      },
      {
        id: 'vfs',
        label: t('boot.stageVfs'),
        detail: `${activeDistro.hostname} · rev ${vfsRevision}`,
      },
      {
        id: 'sessions',
        label: t('boot.stageSessions'),
        detail: `${openTabsCount} tab(s) · ${workspacesCount} workspace(s)`,
      },
      {
        id: 'academy',
        label: t('boot.stageAcademy'),
        detail: `Lv ${progress.level} · ${progress.xp} XP`,
      },
      {
        id: 'ready',
        label: t('boot.stageReady'),
        detail: t('boot.launching'),
      },
    ],
    [activeDistro, openTabsCount, workspacesCount, vfsRevision, progress, t],
  );

  const [completedCount, setCompletedCount] = useState(() =>
    prefersReduced ? stages.length : 1,
  );

  const finish = useRef(() => {
    if (completedRef.current) return;
    completedRef.current = true;
    onComplete();
  });

  useEffect(() => {
    finish.current = () => {
      if (completedRef.current) return;
      completedRef.current = true;
      onComplete();
    };
  }, [onComplete]);

  useEffect(() => {
    skipBtnRef.current?.focus();
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' || e.key === ' ' || e.key === 'Enter') {
        e.preventDefault();
        e.stopPropagation();
        finish.current();
      }
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, []);

  useEffect(() => {
    if (prefersReduced) {
      const id = window.setTimeout(() => finish.current(), REDUCED_MOTION_DISMISS_MS);
      return () => window.clearTimeout(id);
    }

    const timers: number[] = [];
    for (let i = 2; i <= stages.length; i += 1) {
      timers.push(
        window.setTimeout(() => {
          setCompletedCount(i);
        }, (i - 1) * STAGE_INTERVAL_MS),
      );
    }
    timers.push(
      window.setTimeout(() => {
        finish.current();
      }, stages.length * STAGE_INTERVAL_MS),
    );
    return () => {
      for (const id of timers) window.clearTimeout(id);
    };
  }, [prefersReduced, stages.length]);

  const pct = Math.min(100, Math.round((completedCount / stages.length) * 100));

  return (
    <div
      className="imm-boot-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={t('boot.title')}
    >
      <div className="imm-boot-panel">
        <div className="imm-boot-head">
          <div className="imm-boot-brand">
            <BrandMark size={28} />
            <div>
              <h1 className="imm-boot-title">{t('boot.title')}</h1>
              <p className="imm-boot-sub">{t('boot.subtitle')}</p>
            </div>
          </div>
          <span
            className="imm-boot-distro mono"
            style={{ borderColor: activeDistro.accent_color }}
          >
            {activeDistro.name} {activeDistro.version}
          </span>
        </div>

        <div className="imm-boot-progress-track" aria-hidden="true">
          <div className="imm-boot-progress-fill" style={{ width: `${pct}%` }} />
        </div>

        <ol className="imm-boot-stages" aria-live="polite">
          {stages.map((stage, idx) => {
            const done = idx < completedCount;
            const current = idx === completedCount;
            return (
              <li
                key={stage.id}
                className={`imm-boot-stage ${done ? 'is-done' : current ? 'is-current' : ''}`}
              >
                <span className="imm-boot-stage-icon" aria-hidden="true">
                  {done ? (
                    <CheckCircle2 size={14} />
                  ) : current ? (
                    <Loader2 size={14} className="imm-boot-spin" />
                  ) : (
                    <span className="imm-boot-dot" />
                  )}
                </span>
                <span className="imm-boot-stage-label">{stage.label}</span>
                <span className="imm-boot-stage-detail mono" dir="ltr">
                  {stage.detail}
                </span>
              </li>
            );
          })}
        </ol>

        <div className="imm-boot-footer">
          <span className="imm-boot-disclaimer">{t('boot.disclaimer')}</span>
          <button
            ref={skipBtnRef}
            type="button"
            className="imm-boot-skip"
            onClick={() => finish.current()}
          >
            <FastForward size={13} />
            <span>{t('boot.skip')}</span>
          </button>
        </div>
      </div>
    </div>
  );
};
