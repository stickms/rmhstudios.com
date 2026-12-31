/** The head of `/v/$slug`: React's route and the Rust page's (api/vibe.view.$slug.head.server.ts) say the same. */
import { buildCanonical, buildMeta } from '@/lib/seo';

export function vibeHead(
  slug: string,
  page: { title: string; description: string; status: string; thumbnailUrl: string | null } | undefined,
) {
  const title = page?.title ?? 'Vibe';
  const description = page?.description ?? 'A vibe page generated on RMH Studios.';
  const path = `/v/${slug}`;
  const ready = page?.status === 'ready';
  return {
    meta: [
      ...buildMeta({
        title: `${title} | RMH Studios`,
        description,
        path,
        image: (ready && page?.thumbnailUrl) || undefined,
        imageAlt: page?.thumbnailUrl ? `Screenshot of "${title}", a page generated on RMH Studios.` : undefined,
        // The screenshot is whatever aspect the generated page rendered at, not a 1200×630 card.
        imageSize: page?.thumbnailUrl ? null : undefined,
      }),
      ...(ready ? [] : [{ name: 'robots', content: 'noindex, follow' }]),
    ],
    links: [buildCanonical(path)],
  };
}
