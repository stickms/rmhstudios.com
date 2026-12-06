/** Time formatting for the watch-party views: the viewer's zone and locale, computed when the view renders. */
import { relativeStart } from '@/lib/rmhtube/parties';
import { currentDocumentLocale, formatDateTime } from '@/lib/core/format';

/** The party's time in the viewer's own zone and locale (`Intl` defaults to both). */
export function formatPartyTime(iso: string, locale: string): string {
  try {
    return new Intl.DateTimeFormat(locale, {
      dateStyle: 'full',
      timeStyle: 'short',
    }).format(new Date(iso));
  } catch {
    return formatDateTime(new Date(iso), currentDocumentLocale());
  }
}

/** "in 2 hours", "tomorrow", "5 minutes ago". Not a ticking timer: it is read once per render. */
export function formatRelativeStart(iso: string, nowMs: number, locale: string): string {
  const { value, unit } = relativeStart(Date.parse(iso), nowMs);
  try {
    return new Intl.RelativeTimeFormat(locale, {
      numeric: 'auto',
    }).format(value, unit);
  } catch {
    return '';
  }
}

/** `YYYY-MM-DDTHH:mm` in the viewer's zone, for a `datetime-local` input. */
export function toLocalInputValue(iso: string): string {
  const d = new Date(iso);
  const offsetMs = d.getTimezoneOffset() * 60_000;
  return new Date(d.getTime() - offsetMs).toISOString().slice(0, 16);
}

/** The viewer's IANA zone, for a weekly party's series (the host's zone is the one 8 pm stays 8 pm in). */
export function viewerTimeZone(): string {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
  } catch {
    return 'UTC';
  }
}

/**
 * The day a weekly series ends, as the host's zone reads it ("30 Mar 2027"). The zone is the stored one, never the
 * viewer's, so the server render and the first client render agree and nothing shifts after mount.
 */
export function formatUntilDay(iso: string, tz: string | null, locale: string): string {
  try {
    return new Intl.DateTimeFormat(locale, {
      dateStyle: 'medium',
      timeZone: tz || 'UTC',
    }).format(new Date(iso));
  } catch {
    return new Date(iso).toISOString().slice(0, 10);
  }
}
