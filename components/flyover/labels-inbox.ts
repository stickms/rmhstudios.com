import type { TFunction } from 'i18next';

/**
 * The inbox and collections' strings (Sprint 16, 24; namespace `flyover-feed`, keys `inbox-…`). The month bands of the
 * question-of-the-day archive are named by the date formatter ("November 2026" in the page's language), never by a
 * template; `inbox-band-month` is only the word shown if that formatter fails. Handed to the engine as `ctx.labels`.
 */
export function inboxLabels(t: TFunction): Record<string, string> {
  return {
    'inbox-band-month': t('inbox-band-month', { ns: 'flyover-feed', defaultValue: 'Month' }),
  };
}
