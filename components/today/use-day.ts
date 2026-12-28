import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { dirFor, type Locale } from '@/lib/i18n/config';
import { refreshToday } from '@/lib/today.queries';
import { dayKey } from '@/lib/streaks/kinds';

/** Midnight UTC after `now`. */
const nextMidnight = (now: number) => (Math.floor(now / 86_400_000) + 1) * 86_400_000;

/**
 * The UTC day on the pad. It turns over by itself at midnight UTC while the page is open, and when a tab that slept
 * through midnight is looked at again; what counts toward the day is then read again.
 */
export function useUtcDay(first: string): string {
  const [day, setDay] = useState(first);
  const shown = useRef(first);
  const queryClient = useQueryClient();
  useEffect(() => {
    let timer = 0;
    let gone = false;
    const turn = () => {
      window.clearTimeout(timer);
      const now = dayKey();
      if (now !== shown.current) {
        // The new sheet and what the server says of it arrive together: yesterday's check-in is not today's.
        void refreshToday(queryClient).finally(() => {
          if (gone) return;
          shown.current = now;
          setDay(now);
        });
      }
      timer = window.setTimeout(turn, nextMidnight(Date.now()) - Date.now() + 1500);
    };
    const seen = () => {
      if (!document.hidden) turn();
    };
    turn();
    document.addEventListener('visibilitychange', seen);
    return () => {
      gone = true;
      window.clearTimeout(timer);
      document.removeEventListener('visibilitychange', seen);
    };
  }, [queryClient]);
  return day;
}

const never = () => () => undefined;

/** Midnight UTC on the reader's own clock, or null in the server's markup, which does not know their time zone. */
export function useTurnTime(day: string): string | null {
  const fmt = useLocaleFormat();
  const mounted = useSyncExternalStore(
    never,
    () => true,
    () => false,
  );
  return mounted ? fmt.time(Date.parse(`${day}T00:00:00Z`) + 86_400_000, { hour: 'numeric', minute: '2-digit' }) : null;
}

/** Does the page read right to left? The drawings mirror with it. */
export function useRtl(): boolean {
  const { i18n } = useTranslation();
  return dirFor((i18n?.language || 'en') as Locale) === 'rtl';
}

/** A button that has done its work leaves the page; if it had the keyboard's focus, the heading that says so takes it. */
export function focusLost(heading: HTMLElement | null): void {
  window.setTimeout(() => {
    if (document.activeElement === document.body) heading?.focus({ preventScroll: true });
  }, 60);
}
