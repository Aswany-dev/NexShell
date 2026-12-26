import type { AppSettings } from '../api/types';

export type SoundEvent =
  | 'cmd-success'
  | 'answer-correct'
  | 'lesson-complete'
  | 'challenge-complete'
  | 'achievement'
  | 'level-up'
  | 'xp-reward'
  | 'milestone'
  | 'error'
  | 'update-available';

export interface SoundCatalogItem {
  id: SoundEvent;
  label: string;
  description: string;
  category: 'feedback' | 'achievement' | 'system';
}

export const SOUND_CATALOG: SoundCatalogItem[] = [
  { id: 'cmd-success', label: 'Command Success', description: 'Soft tick when a command finishes cleanly', category: 'feedback' },
  { id: 'error', label: 'Error Feedback', description: 'Low muffled tap on command or quiz error', category: 'feedback' },
  { id: 'xp-reward', label: 'XP Reward', description: 'Gentle pluck for earned experience points', category: 'feedback' },
  { id: 'answer-correct', label: 'Correct Answer', description: 'Soft rising tone on right quiz response', category: 'feedback' },
  { id: 'lesson-complete', label: 'Lesson Complete', description: 'Warm triad when finishing a lesson', category: 'achievement' },
  { id: 'challenge-complete', label: 'Challenge Complete', description: 'Confident chord after solving a challenge', category: 'achievement' },
  { id: 'achievement', label: 'Achievement Unlock', description: 'Two-tone bell chime for new badges', category: 'achievement' },
  { id: 'level-up', label: 'Level Up', description: 'Uplifting arpeggio on reaching a new level', category: 'achievement' },
  { id: 'milestone', label: 'Learning Milestone', description: 'Warm fifth when hitting your daily goal', category: 'achievement' },
  { id: 'update-available', label: 'Update Available', description: 'Calm alert when a signed release is ready', category: 'system' },
];

const PRIORITY: Record<SoundEvent, number> = {
  'level-up': 10,
  'challenge-complete': 9,
  'lesson-complete': 8,
  achievement: 7,
  milestone: 6,
  'answer-correct': 5,
  'update-available': 4,
  'xp-reward': 3,
  error: 2,
  'cmd-success': 1,
};

interface SoundConfig {
  enabled: boolean;
  volume: number;
  errors: boolean;
  achievements: boolean;
}

let cfg: SoundConfig = {
  enabled: true,
  volume: 0.45,
  errors: true,
  achievements: true,
};

let unlockedByGesture = false;
let lastPlayAt = 0;
let lastPriority = 0;
const audioCache = new Map<SoundEvent, HTMLAudioElement>();

export function markAudioUnlocked() {
  unlockedByGesture = true;
}

export function configureSound(settings: Pick<
  AppSettings,
  'sound_enabled' | 'sound_volume' | 'sound_errors' | 'sound_achievements'
>) {
  cfg = {
    enabled: settings.sound_enabled,
    volume: Math.max(0, Math.min(1, settings.sound_volume)),
    errors: settings.sound_errors,
    achievements: settings.sound_achievements,
  };
}

function getAudioElement(event: SoundEvent): HTMLAudioElement {
  let el = audioCache.get(event);
  if (!el) {
    el = new Audio(`/sounds/${event}.wav`);
    el.preload = 'none';
    audioCache.set(event, el);
  }
  return el;
}

function playRaw(event: SoundEvent, bypassMute: boolean) {
  if (typeof window === 'undefined') return;
  if (!bypassMute) {
    if (!cfg.enabled || cfg.volume <= 0 || !unlockedByGesture) return;
    if (event === 'error' && !cfg.errors) return;
    if (
      (event === 'achievement' || event === 'level-up' || event === 'milestone') &&
      !cfg.achievements
    ) {
      return;
    }
    const now = performance.now();
    const prio = PRIORITY[event];
    if (now - lastPlayAt < 130 && prio < lastPriority) {
      return;
    }
    lastPlayAt = now;
    lastPriority = prio;
  }

  try {
    const el = getAudioElement(event);
    el.volume = Math.max(0.05, Math.min(1, bypassMute ? Math.max(0.3, cfg.volume) : cfg.volume));
    el.currentTime = 0;
    const p = el.play();
    if (p && typeof p.catch === 'function') {
      p.catch(() => {
        // Silently ignore autoplay blocks in restricted webviews.
      });
    }
  } catch {
    // Audio playback is strictly optional enhancement.
  }
}

export function playSound(event: SoundEvent) {
  playRaw(event, false);
}

export function previewSound(event: SoundEvent) {
  unlockedByGesture = true;
  playRaw(event, true);
}
