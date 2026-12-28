import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { OG_RATE_LIMIT } from '@/lib/og/rate-limit.server';
import { pagePathOf, staticCardFileFor, staticCardImageFor } from '@/lib/og/static-card-index';
import { staticCardFor } from '@/lib/og/static-cards';
import { readPageFacts } from '@/lib/og/page-facts.server';
import { LINE_MAX_BESIDE_ART, cardLine, cardWords } from '@/lib/og/page-copy';
import { firstLargePicture } from '@/lib/og/media.server';
import { renderPageCard } from '@/lib/og/page-card.server';
import { renderDeeplinkCard } from '@/lib/og/deeplink-card.server';
import { renderDeadlockPageCard } from '@/lib/og/deadlock-card.server';
import { renderMedSectionCard } from '@/lib/og/med-card.server';
import { renderResearchCard } from '@/lib/og/research-card.server';
import { CpuGateFullError } from '@/lib/images/cpu-gate.server';

/**
 * GET /api/og/page/$path: the Open Graph card of any page that has no card drawn for it.
 *
 * `buildMeta` points every such page here (`pageCardPath`), so no two pages share a picture and none has to be
 * remembered. The words and the picture are the page's own, read from the page as a signed-out visitor gets it; nothing
 * in the URL is drawn, only looked up, so this can't be used to put words on our image host.
 *
 * An app with its own card design keeps it here too. A page that can't be opened signed out, or a render that fails,
 * answers with its section's card.
 */
export const route = apiRoute('/api/og/page/$path', {
  GET: defineHandler({ auth: 'none', rateLimit: OG_RATE_LIMIT }, async ({ params, request }) => {
    const path = pagePathOf(params.path);
    if (!path) return new Response('Not found', { status: 404 });

    try {
      const page = await readPageFacts(path, request);
      if (!page) return sectionCard(path, 'public, max-age=300');
      const words = cardWords(page, path, staticCardFor(path)?.eyebrow ?? null);
      const png = await draw(path, words, page.pictures);
      return new Response(new Uint8Array(png), {
        headers: {
          'Content-Type': 'image/png',
          'Cache-Control': 'public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800',
        },
      });
    } catch (err) {
      // A full CPU gate is a moment, not a fault, so nothing keeps that answer.
      return sectionCard(path, err instanceof CpuGateFullError ? 'no-store' : 'public, max-age=300');
    }
  }),
});

function sectionCard(path: string, cacheControl: string): Response {
  const location = staticCardImageFor(staticCardFileFor(path) ?? 'default');
  return new Response(null, { status: 302, headers: { Location: location, 'Cache-Control': cacheControl } });
}

async function draw(path: string, words: ReturnType<typeof cardWords>, pictures: string[]): Promise<Buffer> {
  const { eyebrow, title, subtitle } = words;
  switch (path.split('/')[1]) {
    case 'deeplink':
      return renderDeeplinkCard(words);
    case 'deadlock':
      return renderDeadlockPageCard({ title, subtitle });
    case 'med':
      return renderMedSectionCard({ kind: 'index', title, subtitle });
    case 'rmh-research':
      return renderResearchCard({
        cacheKey: `page:${path}:${title}|${subtitle}`,
        kindWords: /^\/rmh-research\/reports\/./.test(path) ? 'Report' : 'Papers and researchers',
        title,
        lines: [subtitle],
        path,
      });
    default: {
      const art = await firstLargePicture(pictures);
      return renderPageCard({
        cacheKey: `page:${path}:${eyebrow}|${title}|${subtitle}`,
        eyebrow,
        title,
        subtitle: art ? cardLine(subtitle, LINE_MAX_BESIDE_ART) : subtitle,
        art,
        path,
      });
    }
  }
}
