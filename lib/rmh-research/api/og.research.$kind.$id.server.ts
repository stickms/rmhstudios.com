import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { orFallback } from '@/lib/errors/settle';
import { renderPageCard, type PageCardData } from '@/lib/og/page-card.server';
import { researchOgCardApi } from '@/lib/rmh-research/research.contract';
import { fieldBySlug } from '@/lib/rmh-research/scholar/fields';
import { getResearcher } from '@/lib/rmh-research/scholar/openalex.server';
import { fullWork } from '@/lib/rmh-research/scholar/service.server';
import { isAuthorAddress, isWorkAddress } from '@/lib/rmh-research/scholar/ids';
import { ogCardQuery } from '@/lib/rmh-research/scholar/schemas';

const count = (n: number) => n.toLocaleString('en');

function byline(names: string[], more: boolean): string {
  if (names.length === 0) return '';
  if (names.length <= 3 && !more) return names.join(', ');
  return `${names[0]} et al.`;
}

/** The card for one research page, or `null` when the page does not exist. Text comes from the index, never the URL. */
async function cardFor(kind: string, id: string): Promise<PageCardData | null> {
  if (kind === 'paper' && isWorkAddress(id)) {
    const work = await fullWork(id);
    if (!work) return null;
    const venue = [work.venue, work.year].filter(Boolean).join(', ');
    return {
      cacheKey: `research:paper:${work.id}:${work.citedBy}`,
      eyebrow: 'RMH Research',
      lead: work.field?.name ?? 'Paper',
      title: work.title,
      subtitle: [byline(work.authors.map((a) => a.name), work.moreAuthors), venue].filter(Boolean).join(' · '),
      path: null,
      stats: [
        { value: count(work.citedBy), label: 'cited by', lead: true },
        { value: count(work.referenceCount), label: 'references' },
      ],
    };
  }
  if (kind === 'author' && isAuthorAddress(id)) {
    const r = await getResearcher(id);
    if (!r) return null;
    return {
      cacheKey: `research:author:${r.id}:${r.citations}:${r.h ?? 0}`,
      eyebrow: 'RMH Research',
      lead: r.fields[0]?.name ?? 'Researcher',
      title: r.name,
      subtitle: r.institution?.name ?? `${count(r.works)} papers`,
      path: `/rmh-research/authors/${r.id}`,
      stats: [
        { value: count(r.citations), label: 'citations', lead: true },
        { value: String(r.h ?? 0), label: 'h-index' },
      ],
    };
  }
  if (kind === 'field') {
    const field = fieldBySlug(id);
    if (!field) return null;
    return {
      cacheKey: `research:field:${field.id}`,
      eyebrow: 'RMH Research',
      title: field.name,
      subtitle: `Search, read and cite the papers of ${field.name.toLowerCase()}, and see what the field is citing now.`,
      path: `/rmh-research/fields/${field.slug}`,
      stats: [],
    };
  }
  return null;
}

/**
 * GET /api/og/research/$kind/$id: the Open Graph card for an RMH Research
 * paper, researcher or field. Everything drawn comes from the indexes (OpenAlex,
 * else the index the address names), looked up by id; nothing in the URL becomes text on the card. If
 * the render fails, the answer is a redirect to the section's card rather than
 * an error: an unfurl with a generic image is a worse card, one with no image
 * is a broken one.
 */
export const route = apiRoute('/api/og/research/$kind/$id', {
  GET: implement(researchOgCardApi, { auth: 'none', rateLimit: 'read', query: ogCardQuery }, async ({ params, query }) => {
    // An id with a `/` (a DOI) arrives as `address?id=…` (`researchCardPath`).
    const id = params.id === 'address' ? (query.id ?? '') : params.id;
    const card = await orFallback(() => cardFor(params.kind, id), null, { source: 'api:og-research' });
    if (!card) return new Response('Not found', { status: 404 });
    try {
      const png = await renderPageCard({ ...card, ttlMs: 24 * 60 * 60 * 1000 });
      return new Response(new Uint8Array(png), {
        headers: {
          'Content-Type': 'image/png',
          'Cache-Control': 'public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800',
        },
      });
    } catch {
      return new Response(null, {
        status: 302,
        headers: { Location: '/api/og/section/rmh-research', 'Cache-Control': 'public, max-age=300' },
      });
    }
  }),
});
