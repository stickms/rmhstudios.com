import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { OG_RATE_LIMIT } from '@/lib/og/rate-limit.server';
import { STATIC_CARDS } from '@/lib/og/static-cards';
import { liveStatsFor } from '@/lib/og/live-stats.server';
import { renderPageCard } from '@/lib/og/page-card.server';
import { renderMedSectionCard } from '@/lib/og/med-card.server';
import { renderDeeplinkCard } from '@/lib/og/deeplink-card.server';
import { renderAiCard } from '@/lib/og/ai-card.server';
import { renderDeadlockStackCard } from '@/lib/og/deadlock-card.server';
import { getStackOverview } from '@features/deadlock/engine/read.server';
import { isAiCardPath } from '@/lib/og/static-card-index';
import { apps } from '@/lib/catalog';
import { CpuGateFullError } from '@/lib/images/cpu-gate.server';
import { mulberry32, shuffle } from '@/lib/core/rng';

/** The section cards drawn in the RMH Med Schools design (`lib/og/med-card.server.tsx`). */
const MED_SECTION_KIND: Record<string, 'index' | 'live'> = { med: 'index', 'med-live': 'live' };

/** How many of the catalog's cards a gallery card draws (the 2×2 the post card uses for four photos). */
const GALLERY_SIZE = 4;

/** How long one gallery pick stands. Inside it every request draws the same four, so the render is cached. */
const GALLERY_BUCKET_MS = 10 * 60 * 1000;

/**
 * Four apps with art, in a new order every ten minutes: the card shows what is there, not the same four forever.
 * The order is seeded by the time bucket rather than random per request: a fresh pick on every request was a fresh
 * four-tile encode and render on every request, which nothing could cache.
 */
function pickGallery(kind: 'apps', now: number = Date.now()): string[] {
  const pool = kind === 'apps' ? apps.filter((a) => a.imagePath && !a.hidden && !a.unlisted) : [];
  const rand = mulberry32(Math.floor(now / GALLERY_BUCKET_MS));
  return shuffle(
    pool.map((a) => a.imagePath as string),
    rand,
  ).slice(0, GALLERY_SIZE);
}

/**
 * GET /api/og/section/$file — the Open Graph card for a section of the site.
 *
 * Every page that used to unfurl as the home card ("Make it, play it, share it.") now has a card that says what
 * it is. The copy is data (`lib/og/static-cards.ts`); the figures are read when the card is rendered
 * (`lib/og/live-stats.server.ts`), so "25 games" is the catalog's number and not whatever it was when a PNG was
 * last committed.
 *
 * The entry is looked up by `file`, never rendered from the request: nothing in the URL becomes text on the card,
 * so this route cannot be used to put words on rmhstudios.com's own image host.
 *
 * Rendering needs the card font, which is fetched once per process. If anything about the render fails, the answer
 * is a redirect to the site-wide card rather than an error — an unfurl with the generic image is a worse card, an
 * unfurl with no image is a broken one.
 */
export const route = apiRoute('/api/og/section/$file', {
  GET: defineHandler({ auth: 'none', rateLimit: OG_RATE_LIMIT }, async ({ params }) => {
    const card = STATIC_CARDS.find((c) => c.file === params.file);
    if (!card || card.file === 'default') return new Response('Not found', { status: 404 });

    try {
      // RMH Med Schools keeps its own look on its cards (L8): the same copy, drawn by the app's renderer.
      const med = MED_SECTION_KIND[card.file];
      if (med) {
        const png = await renderMedSectionCard({ kind: med, title: card.title, subtitle: card.subtitle });
        return new Response(new Uint8Array(png), {
          headers: {
            'Content-Type': 'image/png',
            'Cache-Control': 'public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800',
          },
        });
      }
      // RMH Deeplink too: the lapis card (`lib/og/deeplink-card.server.tsx`).
      if (card.file === 'deeplink') {
        const png = await renderDeeplinkCard({ eyebrow: card.eyebrow, title: card.title, subtitle: card.subtitle });
        return new Response(new Uint8Array(png), {
          headers: {
            'Content-Type': 'image/png',
            'Cache-Control': 'public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800',
          },
        });
      }
      // RMH Deadlock too: the stack card in the tracker's look, naming the leader the stack page leads with
      // (`lib/og/deadlock-card.server.tsx`). It changes through the day, so the CDN keeps it a quarter of an hour.
      if (card.file === 'deadlock') {
        const png = await renderDeadlockStackCard(await getStackOverview(), {
          title: card.title,
          subtitle: card.subtitle,
        });
        return new Response(new Uint8Array(png), {
          headers: {
            'Content-Type': 'image/png',
            'Cache-Control': 'public, max-age=900, s-maxage=900, stale-while-revalidate=3600',
          },
        });
      }
      // Adaptive Intelligence too: every page of the microsite in its keynote look (`lib/og/ai-card.server.tsx`).
      if (isAiCardPath(card.path)) {
        const png = await renderAiCard({
          file: card.file,
          eyebrow: card.eyebrow,
          title: card.title,
          subtitle: card.subtitle,
          path: card.path,
          art: card.art ?? null,
        });
        return new Response(new Uint8Array(png), {
          headers: {
            'Content-Type': 'image/png',
            'Cache-Control': 'public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800',
          },
        });
      }
      const stats = await liveStatsFor(card);
      const gallery = card.gallery ? pickGallery(card.gallery) : undefined;
      const png = await renderPageCard({
        // Everything drawn is in the key: the copy is fixed per file, the figures are not (the gallery's picks are
        // keyed by the renderer itself).
        cacheKey: `section:${card.file}:${(stats ?? []).map((s) => `${s.value}${s.label}`).join(',')}`,
        eyebrow: card.eyebrow,
        title: card.title,
        subtitle: card.subtitle,
        stats,
        art: card.art ?? null,
        ...(gallery ? { gallery } : {}),
        path: card.path,
      });
      return new Response(new Uint8Array(png), {
        headers: {
          'Content-Type': 'image/png',
          // A gallery changes every ten minutes, so the CDN keeps it ten minutes rather than a day.
          'Cache-Control': gallery
            ? 'public, max-age=600, s-maxage=600'
            : 'public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800',
        },
      });
    } catch (err) {
      // A full CPU gate is a moment, not a fault: the generic card stands in, and the redirect is not kept for long.
      const busy = err instanceof CpuGateFullError;
      return new Response(null, {
        status: 302,
        headers: { Location: '/images/og/default.png', 'Cache-Control': busy ? 'no-store' : 'public, max-age=300' },
      });
    }
  }),
});
