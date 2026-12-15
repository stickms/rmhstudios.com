/** Number and time formatting for the tracker, in the reader's locale. Client-safe. */
import { useMemo } from 'react';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

export function useDlFormat() {
  const f = useLocaleFormat();
  return useMemo(
    () => ({
      locale: f.locale,
      int: (n: number) => f.number(Math.round(n)),
      dec: (n: number, digits = 1) => f.number(n, { minimumFractionDigits: digits, maximumFractionDigits: digits }),
      pct: (ratio: number, digits = 0) =>
        f.number(ratio, { style: 'percent', minimumFractionDigits: digits, maximumFractionDigits: digits }),
      compact: (n: number) => f.compact(n),
      /** Minutes and seconds, e.g. 31:05. */
      clock: (seconds: number) => {
        const m = Math.floor(seconds / 60);
        const s = Math.round(seconds % 60);
        return `${f.number(m)}:${String(s).padStart(2, '0')}`;
      },
      hours: (seconds: number) => f.number(seconds / 3600, { maximumFractionDigits: 0 }),
      relative: (unixSec: number) => f.relative(new Date(unixSec * 1000)),
      date: (unixSec: number) => f.date(new Date(unixSec * 1000), { month: 'short', day: 'numeric', year: 'numeric' }),
      dateTime: (unixSec: number) =>
        f.dateTime(new Date(unixSec * 1000), { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }),
      day: (isoDay: string) =>
        f.date(new Date(`${isoDay}T12:00:00Z`), { weekday: 'long', month: 'long', day: 'numeric', timeZone: 'UTC' }),
    }),
    [f],
  );
}
