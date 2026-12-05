/** How one value reads in many locales, with `Intl`. */

export const SHOWCASE_LOCALES: readonly string[] = [
  'en-US', 'en-GB', 'de-DE', 'fr-FR', 'es-ES', 'es-MX', 'it-IT', 'pt-BR', 'nl-NL', 'sv-SE', 'pl-PL', 'tr-TR',
  'ru-RU', 'uk-UA', 'ar-EG', 'he-IL', 'hi-IN', 'bn-BD', 'th-TH', 'vi-VN', 'id-ID', 'ja-JP', 'ko-KR', 'zh-CN', 'zh-TW',
];

export type FormatKind = 'number' | 'currency' | 'percent' | 'compact' | 'date-long' | 'date-short' | 'time' | 'relative' | 'list' | 'plural';
export const FORMAT_KINDS: readonly FormatKind[] = ['number', 'currency', 'percent', 'compact', 'date-long', 'date-short', 'time', 'relative', 'list', 'plural'];

export interface FormatInput {
  /** A number for the numeric kinds and relative time (in days); a date-time for the date kinds. */
  value: number;
  /** An ISO currency code for `currency`. */
  currency: string;
  /** A UTC instant in ms, for the date and time kinds. */
  instant: number;
  /** Comma-separated items for `list`. */
  items: string[];
}

/** Null when the locale or option is not supported by this browser. */
export function formatFor(locale: string, kind: FormatKind, input: FormatInput): string | null {
  try {
    switch (kind) {
      case 'number':
        return new Intl.NumberFormat(locale, { maximumFractionDigits: 6 }).format(input.value);
      case 'currency':
        return new Intl.NumberFormat(locale, { style: 'currency', currency: input.currency }).format(input.value);
      case 'percent':
        return new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 2 }).format(input.value / 100);
      case 'compact':
        return new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 }).format(input.value);
      case 'date-long':
        return new Intl.DateTimeFormat(locale, { dateStyle: 'full', timeZone: 'UTC' }).format(input.instant);
      case 'date-short':
        return new Intl.DateTimeFormat(locale, { dateStyle: 'short', timeZone: 'UTC' }).format(input.instant);
      case 'time':
        return new Intl.DateTimeFormat(locale, { timeStyle: 'short', timeZone: 'UTC' }).format(input.instant);
      case 'relative':
        return new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(Math.trunc(input.value), 'day');
      case 'list':
        return new Intl.ListFormat(locale, { style: 'long', type: 'conjunction' }).format(input.items);
      case 'plural':
        return new Intl.PluralRules(locale).select(input.value);
    }
  } catch {
    return null;
  }
}

/** The locale's own name for itself, and its name in `inLocale`. */
export function localeNames(locale: string, inLocale: string): { native: string; translated: string } {
  const name = (target: string) => {
    try {
      return new Intl.DisplayNames([target], { type: 'language' }).of(locale) ?? locale;
    } catch {
      return locale;
    }
  };
  return { native: name(locale), translated: name(inLocale) };
}
