/** A guide page's head: the route and GET /api/games/guide-page, which the Rust page asks, both say it. */
import { games } from '@/lib/catalog';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { articleSchema, breadcrumbSchema, jsonLdScript } from '@/lib/schema';
import { GAMES_INDEX_PATH } from '@/lib/seo-catalog';

export function guidePageHead(
  gameId: string,
  guideId: string,
  guide: { title: string; body: string; published: boolean; removed?: boolean } | null | undefined,
) {
  const params = { gameId, guideId };
  const game = games.find((g) => g.id === params.gameId);
  const path = `/games/${params.gameId}/guides/${params.guideId}`;

  // A guide a moderator removed is shown to its author only, and never indexed (s14-08).
  if (!guide || !guide.published || guide.removed) {
    return {
      meta: [
        {
          title: guide ? `${guide.title} (draft) | RMH Studios` : 'New guide | RMH Studios',
        },
        { name: 'robots', content: 'noindex, follow' },
      ],
    };
  }

  // The body is markdown; strip the syntax that would otherwise show up as
  // literal `##` and `**` in a search snippet.
  const excerpt = guide.body
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/[#*_>`[\]()]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
  const gameName = game?.title ?? params.gameId;
  const description = excerpt
    ? excerpt.length > 155
      ? `${excerpt.slice(0, 154)}…`
      : excerpt
    : `A player guide for ${gameName} on RMH Studios.`;

  return {
    meta: buildMeta({
      title: `${guide.title} — ${gameName} guide | RMH Studios`,
      description,
      path,
      imageAlt: `${gameName} on RMH Studios.`,
      type: 'article',
    }),
    links: [buildCanonical(path)],
    scripts: [
      jsonLdScript([
        articleSchema({
          title: guide.title,
          description,
          path,
          type: 'Article',
          section: gameName,
        }),
        breadcrumbSchema([
          { name: 'Games', path: GAMES_INDEX_PATH },
          { name: gameName, path: `/games/${params.gameId}` },
          { name: guide.title, path },
        ]),
      ]),
    ],
  };
}
