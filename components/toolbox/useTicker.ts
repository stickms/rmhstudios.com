import { useEffect, useState } from 'react';

/**
 * The current time in milliseconds, refreshed every `intervalMs` while `active`. It is null until
 * the page has hydrated, so the server's markup and the first client render agree.
 */
export function useTicker(intervalMs: number, active = true): number | null {
  const [now, setNow] = useState<number | null>(null);
  useEffect(() => {
    setNow(Date.now());
    if (!active) return;
    const id = window.setInterval(() => setNow(Date.now()), intervalMs);
    return () => window.clearInterval(id);
  }, [intervalMs, active]);
  return now;
}
