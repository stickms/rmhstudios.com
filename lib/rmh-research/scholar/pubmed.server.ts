/**
 * PubMed, through NCBI's E-utilities: the biomedical literature's own index
 * and its MeSH-aware search. https://www.ncbi.nlm.nih.gov/books/NBK25497/
 *
 * A PubMed search returns PubMed's ranking and metadata; each row is then
 * matched to OpenAlex by PMID (one batched request) so it carries a citation
 * count, a field and an open PDF where OpenAlex knows one. A row OpenAlex has
 * never seen keeps its `pmid:…` address and still opens a work page.
 *
 * Optional configuration: NCBI_API_KEY (raises NCBI's limit from 3 to 10
 * requests a second). Requests are spaced to stay inside the limit.
 */
import { cached } from '@/lib/cached.server';
import { rowsByPmid, ScholarSourceError } from './openalex.server';
import type { WorkSearchResult, WorkSummary } from './types';

const BASE = 'https://eutils.ncbi.nlm.nih.gov/entrez/eutils';
const TOOL = 'rmhstudios-research';
const TIMEOUT_MS = 12_000;

/** The earliest moment the next E-utilities request may leave this process. A spacing gate, not a cache. */
let nextSlotAt = 0;

async function takeSlot(): Promise<void> {
  const gap = process.env.NCBI_API_KEY ? 110 : 350;
  const now = Date.now();
  const at = Math.max(now, nextSlotAt);
  nextSlotAt = at + gap;
  if (at > now) await new Promise((resolve) => setTimeout(resolve, at - now));
}

async function eutil(path: string, params: Record<string, string | number | undefined>): Promise<Response> {
  const url = new URL(`${BASE}/${path}`);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== '') url.searchParams.set(k, String(v));
  url.searchParams.set('tool', TOOL);
  const key = process.env.NCBI_API_KEY;
  if (key) url.searchParams.set('api_key', key);
  for (let attempt = 0; ; attempt++) {
    await takeSlot();
    const res = await fetch(url, {
      headers: { 'user-agent': `${TOOL}/1.0` },
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
    if (res.ok) return res;
    if ((res.status === 429 || res.status >= 500) && attempt < 2) {
      await res.body?.cancel();
      await new Promise((resolve) => setTimeout(resolve, 700 * 2 ** attempt));
      continue;
    }
    throw new ScholarSourceError('pubmed', res.status, `PubMed ${res.status}`);
  }
}

interface ESearch {
  esearchresult?: { count?: string; idlist?: string[] } | null;
}
interface ESummaryDoc {
  uid?: string;
  title?: string;
  pubdate?: string;
  sortpubdate?: string;
  source?: string;
  fulljournalname?: string;
  authors?: { name?: string; authtype?: string }[];
  articleids?: { idtype?: string; value?: string }[];
  pubtype?: string[];
}
interface ESummary {
  result?: (Record<string, ESummaryDoc> & { uids?: string[] }) | null;
}

export interface PubmedQuery {
  q: string;
  page: number;
  perPage: number;
  from?: number | undefined;
  to?: number | undefined;
  sort?: 'relevance' | 'newest' | 'cited' | undefined;
  oa?: boolean | undefined;
}

function term(query: PubmedQuery): string {
  const parts = [`(${query.q})`];
  if (query.from || query.to) parts.push(`("${query.from ?? 1800}"[dp] : "${query.to ?? 3000}"[dp])`);
  if (query.oa) parts.push('"free full text"[sb]');
  return parts.join(' AND ');
}

function yearOf(doc: ESummaryDoc): number | null {
  const m = /(\d{4})/.exec(doc.sortpubdate ?? doc.pubdate ?? '');
  return m?.[1] ? Number(m[1]) : null;
}

function idOf(doc: ESummaryDoc, kind: string): string | null {
  return doc.articleids?.find((a) => a.idtype === kind)?.value ?? null;
}

/**
 * The record's work type from its PubMed publication types, in lower case as `cite.ts` reads it. ESummary lists them
 * alphabetically, so `Case Reports` or `Meta-Analysis` comes before `Journal Article` and the first type is often not
 * the kind of record. A preprint lists both `Journal Article` and `Preprint` and is a preprint; any other record that
 * lists `Journal Article` is a journal article. A record with neither keeps its first type.
 */
export function pubmedType(pubtype: readonly string[] | undefined): string | null {
  const types = (pubtype ?? []).map((t) => t.trim().toLowerCase()).filter(Boolean);
  if (types.includes('preprint')) return 'preprint';
  if (types.includes('journal article')) return 'journal article';
  return types[0] ?? null;
}

function rowFromSummary(doc: ESummaryDoc): WorkSummary {
  const pmid = doc.uid ?? '';
  const authors = (doc.authors ?? []).filter((a) => a.authtype !== 'CollectiveName' || a.name);
  const pmcRaw = idOf(doc, 'pmc');
  return {
    id: `pmid:${pmid}`,
    title: (doc.title ?? '').replace(/\.$/, ''),
    year: yearOf(doc),
    date: null,
    type: pubmedType(doc.pubtype),
    venue: doc.fulljournalname ?? doc.source ?? null,
    authors: authors.slice(0, 8).map((a) => ({ id: null, name: a.name ?? '', orcid: null, institutions: [] })),
    moreAuthors: authors.length > 8,
    citedBy: 0,
    field: null,
    ids: { openalex: null, doi: idOf(doc, 'doi')?.toLowerCase() ?? null, pmid, pmcid: pmcRaw, arxiv: null },
    // PubMed gives no licence, so a paper only PubMed knows is never copied: the reader links to it instead.
    locations: {
      pdfUrl: null,
      landingUrl: `https://pubmed.ncbi.nlm.nih.gov/${pmid}/`,
      isOpenAccess: !!pmcRaw,
      oaStatus: null,
      readable: false,
    },
    source: 'pubmed',
  };
}

/** Search PubMed, then enrich each row from OpenAlex. */
export function searchPubmed(query: PubmedQuery): Promise<WorkSearchResult> {
  return cached(
    `rr:pm:search:${JSON.stringify(query)}`,
    6 * 3_600_000,
    async () => {
      const search = (await (
        await eutil('esearch.fcgi', {
          db: 'pubmed',
          term: term(query),
          retmode: 'json',
          retstart: (query.page - 1) * query.perPage,
          retmax: query.perPage,
          sort: query.sort === 'newest' ? 'pub_date' : 'relevance',
        })
      ).json()) as ESearch;
      const ids = search.esearchresult?.idlist ?? [];
      const total = Number(search.esearchresult?.count ?? 0) || 0;
      if (ids.length === 0) {
        return { kind: 'works' as const, source: 'pubmed' as const, total, page: query.page, perPage: query.perPage, results: [], years: [] };
      }
      const [summary, enriched] = await Promise.all([
        eutil('esummary.fcgi', { db: 'pubmed', id: ids.join(','), retmode: 'json' }).then(
          async (r) => (await r.json()) as ESummary,
        ),
        rowsByPmid(ids),
      ]);
      const results = ids.map((pmid) => {
        const doc = summary.result?.[pmid];
        const base = doc ? rowFromSummary(doc) : null;
        const oa = enriched.get(pmid);
        if (oa) return { ...oa, title: oa.title || base?.title || '', source: 'pubmed' as const };
        return base;
      });
      return {
        kind: 'works' as const,
        source: 'pubmed' as const,
        total,
        page: query.page,
        perPage: query.perPage,
        results: results.filter((r): r is WorkSummary => r != null),
        years: [],
      };
    },
    { shouldCache: (v) => v != null },
  );
}

/** Decode the XML entities E-utilities leaves in abstract text. */
function decodeXml(s: string): string {
  return s
    .replace(/<[^>]+>/g, '')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&#(\d+);/g, (_, n: string) => String.fromCodePoint(Number(n)))
    .replace(/&amp;/g, '&');
}

/**
 * The abstract PubMed holds for a PMID, with its section labels (Background,
 * Methods…) kept as plain lead-ins. OpenAlex leaves out some publishers'
 * abstracts; PubMed usually has them.
 */
export function pubmedAbstract(pmid: string): Promise<string | null> {
  if (!/^\d{1,9}$/.test(pmid)) return Promise.resolve(null);
  return cached(
    `rr:pm:abstract:${pmid}`,
    7 * 24 * 3_600_000,
    async () => {
      const xml = await (await eutil('efetch.fcgi', { db: 'pubmed', id: pmid, rettype: 'abstract', retmode: 'xml' })).text();
      const parts: string[] = [];
      for (const m of xml.matchAll(/<AbstractText([^>]*)>([\s\S]*?)<\/AbstractText>/g)) {
        const label = /Label="([^"]+)"/.exec(m[1] ?? '')?.[1];
        const text = decodeXml(m[2] ?? '').trim();
        if (text) parts.push(label ? `${label.charAt(0)}${label.slice(1).toLowerCase()}. ${text}` : text);
      }
      return parts.length ? parts.join('\n\n') : null;
    },
    { shouldCache: (v) => v != null },
  );
}

/** A minimal record for a PMID OpenAlex does not know, so its page still opens. */
export function pubmedRecord(pmid: string): Promise<WorkSummary | null> {
  if (!/^\d{1,9}$/.test(pmid)) return Promise.resolve(null);
  return cached(
    `rr:pm:record:${pmid}`,
    24 * 3_600_000,
    async () => {
      const summary = (await (await eutil('esummary.fcgi', { db: 'pubmed', id: pmid, retmode: 'json' })).json()) as ESummary;
      const doc = summary.result?.[pmid];
      return doc?.title ? rowFromSummary(doc) : null;
    },
    { shouldCache: (v) => v != null },
  );
}
