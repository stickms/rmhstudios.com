/**
 * The `head()` data of the paper and researcher pages, computed on the server.
 *
 * A route module's `loader` and `head` stay in the client entry, so these run inside each route's server function
 * (`*.server.ts` is stubbed out of the client bundle) and the route reads the result as `loaderData`. A source that
 * does not answer gives `null`, and the page keeps its generic title; only an id no index knows is a 404.
 */
import { fieldById, fieldBySlug, LEGACY_FIELD_SLUGS, parseFieldId } from './scholar/fields';
import { getResearcher } from './scholar/openalex.server';
import { fullWork } from './scholar/service.server';

export interface ResearchPageMeta {
  /** The id the page is canonical at (`W…`, `A…`, `pmid:…`): a DOI or ORCID address redirects there. */
  id: string;
  title: string;
  description: string;
  /** For a paper's JSON-LD. */
  year?: number;
  section: string;
}

export type MetaResult = { found: true; meta: ResearchPageMeta } | { found: false } | null;

function clip(s: string, n: number): string {
  return s.length > n ? `${s.slice(0, n - 1).trimEnd()}…` : s;
}

export async function paperMeta(id: string): Promise<MetaResult> {
  try {
    const work = await fullWork(id);
    if (!work) return { found: false };
    const names = work.authors.map((a) => a.name);
    const byline = names.length > 3 || work.moreAuthors ? `${names[0] ?? ''} et al.` : names.join(', ');
    const lead = [byline, work.year ? `(${work.year})` : '', work.venue ?? ''].filter(Boolean).join(' ');
    return {
      found: true,
      meta: {
        id: work.id,
        title: work.title,
        description: clip(`${lead}. ${work.abstract ?? `Cited by ${work.citedBy}.`}`, 300),
        ...(work.year ? { year: work.year } : {}),
        section: work.field?.name ?? 'Research',
      },
    };
  } catch {
    return null;
  }
}

export async function authorMeta(id: string): Promise<MetaResult> {
  try {
    const r = await getResearcher(id);
    if (!r) return { found: false };
    const where = r.institution?.name ? `, ${r.institution.name}` : '';
    const field = r.fields[0]?.name ?? 'Research';
    return {
      found: true,
      meta: {
        id: r.id,
        title: r.name,
        description: clip(
          `${r.name}${where}. ${r.works} papers, ${r.citations} citations, h-index ${r.h ?? 0}. Measure their r-index, read and cite their work on RMH Research.`,
          300,
        ),
        section: field,
      },
    };
  } catch {
    return null;
  }
}

export type FieldMetaResult = { kind: 'page'; meta: ResearchPageMeta } | { kind: 'redirect'; slug: string } | { kind: 'missing' };

/** A field page's head data, or where an old field address now lives (`LEGACY_FIELD_SLUGS`, a bare OpenAlex id). */
export function fieldMeta(slug: string): FieldMetaResult {
  const field = fieldBySlug(slug);
  if (field) {
    return {
      kind: 'page',
      meta: {
        id: field.slug,
        title: field.name,
        description: `${field.name} on RMH Research: what the field has cited most this year, its busiest topics, and a search across its papers.`,
        section: field.name,
      },
    };
  }
  const legacy = LEGACY_FIELD_SLUGS[slug];
  if (legacy) return { kind: 'redirect', slug: legacy };
  const byId = fieldById(parseFieldId(/^\d+$/.test(slug) ? slug : null));
  return byId ? { kind: 'redirect', slug: byId.slug } : { kind: 'missing' };
}
