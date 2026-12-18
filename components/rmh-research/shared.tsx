/** Formatting and clock hooks the pages share. */
import { useTranslation } from 'react-i18next';

export const BASE = '/rmh-research';

/** Numbers in the reader's language: 12,480 in English, 12 480 in French, Arabic-Indic digits in Arabic. */
export function useNumber() {
  const { i18n } = useTranslation();
  const fmt = new Intl.NumberFormat(i18n.language);
  return (n: number) => fmt.format(n);
}

/** A compact count: 1.2K, 3.4M, in the reader's language. */
export function useCompact() {
  const { i18n } = useTranslation();
  const fmt = new Intl.NumberFormat(i18n.language, { notation: 'compact', maximumFractionDigits: 1 });
  return (n: number) => fmt.format(n);
}

/** "OpenAlex, Crossref and PubMed": a list of names joined the reader's way. */
export function useListFormat() {
  const { i18n } = useTranslation();
  const fmt = new Intl.ListFormat(i18n.language, { style: 'long', type: 'conjunction' });
  return (items: readonly string[]) => fmt.format(items);
}

/** The next midnight UTC, when the OpenAlex day resets: the fallback when an answer names no reopening time. */
export function nextUtcMidnight(now = Date.now()): string {
  const d = new Date(now);
  return new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate() + 1)).toISOString();
}

/**
 * A moment in the reader's own time zone: the time alone when it is today, else the weekday and the time. The string
 * differs between the server (UTC) and the browser, so the element whose text holds it sets `suppressHydrationWarning`.
 */
export function useLocalTime() {
  const { i18n } = useTranslation();
  const time = new Intl.DateTimeFormat(i18n.language, { hour: 'numeric', minute: '2-digit' });
  const dayTime = new Intl.DateTimeFormat(i18n.language, { weekday: 'long', hour: 'numeric', minute: '2-digit' });
  return (iso: string | null | undefined): string => {
    const d = iso ? new Date(iso) : null;
    if (!d || Number.isNaN(d.getTime())) return '';
    return d.toDateString() === new Date().toDateString() ? time.format(d) : dayTime.format(d);
  };
}
