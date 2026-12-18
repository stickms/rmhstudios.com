/**
 * Figures in the reader's language: counts and the times something was read. Moved out of notation.tsx unchanged
 * (notation.tsx is deleted at the close; until then both files hold the same three functions).
 */

/** The locale figures are written in: the reader's language, with Western digits on Arabic pages. */
export function figureLocale(language: string): string {
  const lang = language || 'en';
  return /^ar(?:-|$)/i.test(lang) && !/-u-/i.test(lang) ? `${lang}-u-nu-latn` : lang;
}

const NUMBER_FORMATS = new Map<string, Intl.NumberFormat>();

/** A count in the reader's language: 104,257 in English, 104.257 in German, 104,257 (Western digits) in Arabic. */
export function formatFigure(n: number, language: string): string {
  const locale = figureLocale(language);
  let fmt = NUMBER_FORMATS.get(locale);
  if (!fmt) {
    fmt = new Intl.NumberFormat(locale);
    NUMBER_FORMATS.set(locale, fmt);
  }
  return fmt.format(n);
}

/**
 * When something was read, always in UTC and saying so, so the server and the browser write the same words (a local
 * time would differ between them and break hydration). Null for a time that does not parse.
 */
export function formatReadTime(iso: string, language: string): string | null {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return null;
  return new Intl.DateTimeFormat(figureLocale(language), {
    day: 'numeric',
    month: 'long',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
    timeZone: 'UTC',
    timeZoneName: 'short',
  }).format(at);
}
