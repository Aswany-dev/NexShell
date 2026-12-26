import React, { createContext, useContext, useMemo } from 'react';
import type { UiLanguage } from '../api/types';
import { EN_DICT, type I18nKey } from './en';
import { AR_DICT, COMMAND_SUMMARIES_AR, TRACK_TITLES_AR } from './ar';

interface I18nContextValue {
  lang: UiLanguage;
  isRtl: boolean;
  t: (key: I18nKey, vars?: Record<string, string | number>) => string;
  translateTrack: (trackId: string, fallbackTitle: string, fallbackDesc: string) => {
    title: string;
    description: string;
  };
  translateDifficulty: (difficulty: string) => string;
  translateCommandSummary: (cmdName: string, fallbackSummary: string) => string;
}

const I18nContext = createContext<I18nContextValue>({
  lang: 'en',
  isRtl: false,
  t: (key, vars) => interpolate(EN_DICT[key] || key, vars),
  translateTrack: (_id, title, description) => ({ title, description }),
  translateDifficulty: (d) => d,
  translateCommandSummary: (_cmd, s) => s,
});

function interpolate(template: string, vars?: Record<string, string | number>): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (_m, k) =>
    vars[k] !== undefined ? String(vars[k]) : `{${k}}`,
  );
}

export const I18nProvider: React.FC<{ language: UiLanguage; children: React.ReactNode }> = ({
  language,
  children,
}) => {
  const value = useMemo<I18nContextValue>(() => {
    const dict = language === 'ar' ? AR_DICT : EN_DICT;
    const isRtl = language === 'ar';
    return {
      lang: language,
      isRtl,
      t: (key, vars) => interpolate(dict[key] || EN_DICT[key] || key, vars),
      translateTrack: (trackId, fallbackTitle, fallbackDesc) => {
        if (language === 'ar' && TRACK_TITLES_AR[trackId]) {
          return TRACK_TITLES_AR[trackId];
        }
        return { title: fallbackTitle, description: fallbackDesc };
      },
      translateDifficulty: (difficulty) => {
        const lower = difficulty.toLowerCase();
        if (lower === 'beginner') return dict['diff.beginner'];
        if (lower === 'intermediate') return dict['diff.intermediate'];
        if (lower === 'advanced') return dict['diff.advanced'];
        if (lower === 'professional') return dict['diff.professional'];
        return difficulty;
      },
      translateCommandSummary: (cmdName, fallbackSummary) => {
        if (language === 'ar' && COMMAND_SUMMARIES_AR[cmdName]) {
          return COMMAND_SUMMARIES_AR[cmdName];
        }
        return fallbackSummary;
      },
    };
  }, [language]);

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
};

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}
