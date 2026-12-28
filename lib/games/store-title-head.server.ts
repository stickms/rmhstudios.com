/**
 * `head()` for one title's store page: its title, description, canonical, card and structured data.
 *
 * Built by the loader and sent with its data, because a route file's own `head()` sits in the client entry, which every
 * page of the site downloads; this one is only ever read after its loader has run.
 */
import type { RatingAgg } from '@/lib/games/reviews';
import type { StoreTitle } from '@/lib/games/store-types';
import { cardLine } from '@/lib/og/page-copy';
import { breadcrumbSchema, jsonLdScript, videoGameSchema } from '@/lib/schema';
import { buildCanonical, buildMeta } from '@/lib/seo';

export function storeTitleHead({ card, longDescription, shots }: StoreTitle, agg: RatingAgg) {
  const path = `/games/store/${card.id}`;
  const trail = breadcrumbSchema([
    { name: 'Store', path: '/games/store' },
    { name: card.title, path },
  ]);
  return {
    meta: buildMeta({
      title: `${card.title}: screenshots, features and reviews | RMH Studios`,
      description: `Screenshots, features and player reviews of ${card.title}. ${cardLine(card.description)}`,
      path,
      imageAlt: `${card.title} in the RMH Studios Store.`,
    }),
    links: [buildCanonical(path)],
    scripts: [
      jsonLdScript(
        card.kind === 'game'
          ? [
              videoGameSchema({
                name: card.title,
                description: longDescription,
                path,
                image: shots[0]?.src ?? card.thumbnailUrl ?? undefined,
                genres: card.tags,
                // Left out with no reviews: a zero-count rating makes the whole block invalid.
                rating: agg.count > 0 ? { value: agg.average, count: agg.count } : undefined,
              }),
              trail,
            ]
          : trail,
      ),
    ],
  };
}
