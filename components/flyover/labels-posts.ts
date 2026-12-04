import type { TFunction } from 'i18next';

/**
 * The posts family's strings (Sprint 16, 20; namespace `flyover-feed`, keys `posts-…`): the names of the sections a post's
 * page has on the floor. Literal keys with an English default, handed to the engine as `ctx.labels`.
 */
export function postsLabels(t: TFunction): Record<string, string> {
  return {
    'posts-band-post': t('posts-band-post', { ns: 'flyover-feed', defaultValue: 'Post' }),
    'posts-band-replies': t('posts-band-replies', { ns: 'flyover-feed', defaultValue: 'Replies' }),
    'posts-band-hidden': t('posts-band-hidden', { ns: 'flyover-feed', defaultValue: 'Hidden replies' }),
  };
}
