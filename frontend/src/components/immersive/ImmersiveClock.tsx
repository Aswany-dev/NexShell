import React, { useEffect, useState } from 'react';
import { useI18n } from '../../i18n/context';

function formatClock(date: Date, lang: string): { time: string; day: string } {
  const locale = lang === 'ar' ? 'ar-EG' : 'en-US';
  const time = date.toLocaleTimeString(locale, {
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  });
  const day = date.toLocaleDateString(locale, {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
  });
  return { time, day };
}

/** Isolated live clock that only re-renders itself when the formatted minute changes. */
export const ImmersiveClock = React.memo(() => {
  const { lang } = useI18n();
  const [clock, setClock] = useState(() => formatClock(new Date(), lang));

  useEffect(() => {
    const sync = () => {
      const next = formatClock(new Date(), lang);
      setClock((prev) =>
        prev.time === next.time && prev.day === next.day ? prev : next,
      );
    };
    sync();
    const timer = window.setInterval(sync, 15_000);
    return () => window.clearInterval(timer);
  }, [lang]);

  return (
    <div className="imm-clock tabular" dir="ltr" aria-label={`System time ${clock.time}`}>
      <span className="imm-clock-time">{clock.time}</span>
      <span className="imm-clock-date">{clock.day}</span>
    </div>
  );
});

ImmersiveClock.displayName = 'ImmersiveClock';
