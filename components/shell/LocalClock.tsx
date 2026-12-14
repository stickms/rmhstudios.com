import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

/**
 * The margin's live local clock (Orbit, components/shell/REFERENCES.md: an instrument's readout in the chrome). Hours and
 * minutes in the reader's own locale and clock, in tabular figures so the line never shifts.
 *
 * Cost: one timer a minute, aligned to the minute's turn, and one text update; nothing paints in between. The server
 * cannot know the reader's time, so the first render holds a fixed-width placeholder that the client fills after mount
 * (no hydration mismatch, no layout shift).
 */
export function LocalClock() {
  const { t, i18n } = useTranslation('feed');
  const [now, setNow] = useState<Date | null>(null);

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    const tick = () => {
      const date = new Date();
      setNow(date);
      timer = setTimeout(tick, 60_000 - (date.getSeconds() * 1000 + date.getMilliseconds()) + 50);
    };
    tick();
    return () => clearTimeout(timer);
  }, []);

  const text = now
    ? new Intl.DateTimeFormat(i18n.language, { hour: '2-digit', minute: '2-digit' }).format(now)
    : '--:--';

  return (
    <p className="site-margin__clock">
      <span className="site-margin__clock-dot" aria-hidden="true" />
      <span>{t('shell-local-time', { defaultValue: 'Local time' })}</span>
      <time dateTime={now ? now.toISOString() : undefined}>{text}</time>
    </p>
  );
}
