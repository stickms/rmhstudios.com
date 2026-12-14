import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { orFallback } from '@/lib/errors/settle';
import { renderResearchCard, strokeWeight, type ResearchCardModel } from '@/lib/og/research-card.server';
import { researchOgCardApi } from '@/lib/rmh-research/research.contract';
import { fieldBySlug } from '@/lib/rmh-research/scholar/fields';
import { pulseSWR } from '@/lib/rmh-research/scholar/lists.server';
import { getResearcher } from '@/lib/rmh-research/scholar/openalex.server';
import { measuredR } from '@/lib/rmh-research/scholar/r-index-store.server';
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
async function cardFor(kind: string, id: string): Promise<ResearchCardModel | null> {
  if (kind === 'paper' && isWorkAddress(id)) {
    const work = await fullWork(id);
    if (!work) return null;
    const venue = [work.venue, work.year].filter(Boolean).join(', ');
    return {
      cacheKey: `paper:${work.id}:${work.citedBy}`,
      kind: 'object',
      kindWords: 'An object',
      detail: work.field?.name ?? 'paper',
      title: work.title,
      lines: [byline(work.authors.map((a) => a.name), work.moreAuthors), venue].filter(Boolean),
      measure: { value: count(work.citedBy), label: 'cited by', weight: strokeWeight(work.citedBy) },
      path: null,
    };
  }
  if (kind === 'author' && isAuthorAddress(id)) {
    const r = await getResearcher(id);
    if (!r) return null;
    const measured = await orFallback(() => measuredR([r.id]), new Map<string, number>(), { source: 'api:og-research-r' });
    const rValue = measured.get(r.id);
    return {
      cacheKey: `author:${r.id}:${r.citations}:${r.h ?? 0}:${rValue ?? ''}`,
      kind: 'object',
      kindWords: 'An object',
      detail: r.fields[0]?.name ?? 'researcher',
      title: r.name,
      lines: [r.institution?.name ?? `${count(r.works)} papers`],
      equation: rValue != null ? { argument: r.name, value: String(rValue) } : null,
      measure: { value: count(r.citations), label: 'citations', weight: strokeWeight(r.citations) },
      path: `/rmh-research/authors/${r.id}`,
    };
  }
  if (kind === 'field') {
    const field = fieldBySlug(id);
    if (!field) return null;
    // One cached pulse call: the field's count of articles in the window, on one linear scale against the largest.
    const pulse = await orFallback(() => pulseSWR(), null, { source: 'api:og-research-pulse' });
    const counts = pulse && pulse.mode !== 'top' ? pulse.fields : [];
    const mine = counts.find((f) => f.id === field.id)?.count;
    const largest = Math.max(1, ...counts.map((f) => f.count));
    return {
      cacheKey: `field:${field.id}:${mine ?? ''}:${largest}`,
      kind: 'concept',
      kindWords: 'A concept',
      detail: 'a field of science',
      title: field.name,
      lines: [`Search, read and cite the papers of ${field.name.toLowerCase()}.`],
      measure: mine != null ? { value: count(mine), label: 'new articles, last three months', ratio: mine / largest, weight: 4 } : null,
      path: `/rmh-research/fields/${field.slug}`,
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
      const png = await renderResearchCard(card);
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
