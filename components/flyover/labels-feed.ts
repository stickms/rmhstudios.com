import type { TFunction } from 'i18next';

/**
 * The home feed's strings (Sprint 16, 06; namespace `flyover-feed`, keys `feed-…`): the names of the time bands the floor,
 * the rulers and the standing words read. Literal keys with an English default, handed to the engine as `ctx.labels`.
 */
export function feedLabels(t: TFunction): Record<string, string> {
  return {
    'feed-band-last-hour': t('feed-band-last-hour', { ns: 'flyover-feed', defaultValue: 'Last hour' }),
    'feed-band-today': t('feed-band-today', { ns: 'flyover-feed', defaultValue: 'Today' }),
    'feed-band-yesterday': t('feed-band-yesterday', { ns: 'flyover-feed', defaultValue: 'Yesterday' }),
    'feed-band-this-week': t('feed-band-this-week', { ns: 'flyover-feed', defaultValue: 'This week' }),
    'feed-band-earlier': t('feed-band-earlier', { ns: 'flyover-feed', defaultValue: 'Earlier' }),
    'feed-band-since-last-visit': t('feed-band-since-last-visit', {
      ns: 'flyover-feed',
      defaultValue: 'Since your last visit',
    }),
  };
}
