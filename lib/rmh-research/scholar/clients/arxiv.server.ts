/**
 * arXiv's API: e-prints in physics, mathematics, computing and more. Metadata only: arXiv's terms make the metadata
 * CC0 but not the e-prints, so this client never fetches, keeps or links a PDF. Rows from arXiv link to the abstract
 * page (`https://arxiv.org/abs/<id>`). arXiv asks for one request every three seconds from the whole site
 * (`net/pace.server.ts` holds that across processes) and for its sentence of thanks on the product (the footer).
 * https://info.arxiv.org/help/api/
 */
import { XMLParser } from 'fast-xml-parser';
import { cachedNullable } from '@/lib/cached.server';
import { ARXIV_ID_RE } from '../openalex.server';
import { sourceFetch } from '../net/http.server';
import { PACE } from '../net/pace.server';
import {
  CANDIDATE_AUTHORS,
  cleanTitle,
  familyOf,
  normArxiv,
  normDoi,
  paratextTitle,
  yearIn,
  type Candidate,
  type SourcePage,
} from '../search/candidate';
import { arxivAbsUrl } from '../sources';

const BASE = 'https://export.arxiv.org/api/query';
const MAX_TERMS = 6;
const RECORD_TTL_MS = 30 * 24 * 3_600_000;

export interface ArxivQuery {
  terms: string[];
  phrases: string[];
  start: number;
  sort: 'relevance' | 'newest';
  from: number | null;
  to: number | null;
}

const parser = new XMLParser({
  ignoreAttributes: false,
  attributeNamePrefix: '',
  attributesGroupName: '$',
  textNodeName: '_',
  parseTagValue: false,
  trimValues: true,
  htmlEntities: true,
  isArray: (name) => name === 'entry' || name === 'author' || name === 'category' || name === 'link',
});

interface XNode {
  _?: string;
  $?: Record<string, string>;
}
type XText = string | XNode | undefined;
interface RawEntry {
  id?: XText;
  title?: XText;
  summary?: XText;
  published?: XText;
  author?: { name?: XText }[];
  category?: XNode[];
  'arxiv:primary_category'?: XNode;
  'arxiv:doi'?: XText;
  'arxiv:journal_ref'?: XText;
}
interface RawFeed {
  feed?: { 'opensearch:totalResults'?: XText; entry?: RawEntry[] };
}

function text(node: XText): string {
  if (node == null) return '';
  if (typeof node === 'string') return node;
  return node._ ?? '';
}

/** Lucene's special characters, removed from terms so a query cannot change arXiv's query syntax. */
function clean(term: string): string {
  return term.replace(/[+\-&|!(){}[\]^"~*?:\\/]/g, ' ').trim();
}

/** `all:t1 AND all:t2 … AND all:"a phrase"`, with the year window. Exported for the tests. */
export function arxivSearchQuery(q: Pick<ArxivQuery, 'terms' | 'phrases' | 'from' | 'to'>): string {
  const parts = [
    ...q.terms
      .map(clean)
      .filter(Boolean)
      .slice(0, MAX_TERMS)
      .map((t) => `all:${t}`),
    ...q.phrases
      .map(clean)
      .filter(Boolean)
      .map((p) => `all:"${p}"`),
  ];
  if (q.from || q.to) parts.push(`submittedDate:[${q.from ?? 1991}01010000 TO ${q.to ?? 2100}12312359]`);
  return parts.join(' AND ');
}

/** One Atom entry as a candidate. Exported for the tests. */
export function arxivCandidate(e: RawEntry, rank: number, maxYear: number): Candidate | null {
  const rawId = text(e.id).replace(/^https?:\/\/(www\.|export\.)?arxiv\.org\/abs\//i, '');
  if (!ARXIV_ID_RE.test(rawId)) return null;
  const id = normArxiv(rawId);
  const title = cleanTitle(text(e.title));
  if (!id || !title) return null;
  const doi = normDoi(text(e['arxiv:doi']));
  const authors = (e.author ?? []).map((a) => {
    const name = text(a.name).replace(/\s+/g, ' ').trim();
    return { name, family: familyOf(name), orcid: null };
  });
  const published = text(e.published);
  const category = e['arxiv:primary_category']?.$?.term ?? e.category?.[0]?.$?.term ?? null;
  const summary = text(e.summary).replace(/\s+/g, ' ').trim();
  return {
    source: 'arxiv',
    rank,
    keys: [`arxiv:${id}`, `doi:10.48550/arxiv.${id}`],
    // arXiv's DOI field names the published version: the e-print is its preprint.
    links: doi ? [`doi:${doi}`] : [],
    title,
    subtitle: null,
    abstract: summary || null,
    authors: authors.filter((a) => a.name).slice(0, CANDIDATE_AUTHORS),
    moreAuthors: authors.length > CANDIDATE_AUTHORS,
    venue: 'arXiv',
    year: yearIn(published, maxYear),
    date: /^\d{4}-\d{2}-\d{2}/.test(published) ? published.slice(0, 10) : null,
    type: 'preprint',
    kind: paratextTitle(title) ? 'other' : 'preprint',
    paratext: paratextTitle(title),
    citedBy: null,
    isOpenAccess: true,
    landingUrl: arxivAbsUrl(id),
    arxivCategory: category,
    retracted: false,
    publisher: null,
  };
}

/** Parse an arXiv Atom feed. Exported for the tests. */
export function parseArxivFeed(xml: string, start: number, maxYear: number): { total: number | null; candidates: Candidate[] } {
  const feed = (parser.parse(xml) as RawFeed).feed;
  const total = Number(text(feed?.['opensearch:totalResults']));
  const candidates: Candidate[] = [];
  for (const e of feed?.entry ?? []) {
    const c = arxivCandidate(e, start + candidates.length + 1, maxYear);
    if (c) candidates.push(c);
  }
  return { total: Number.isFinite(total) ? total : null, candidates };
}

async function query(params: Record<string, string>, maxWaitMs: number, signal?: AbortSignal): Promise<string | null> {
  const url = new URL(BASE);
  for (const [k, v] of Object.entries(params)) url.searchParams.set(k, v);
  const res = await sourceFetch(url, {
    source: 'arxiv',
    timeoutMs: PACE.arxiv!.timeoutMs,
    maxWaitMs,
    // arXiv's 429s are slow and carry no Retry-After: the source rests instead of retrying.
    retries: 0,
    signal,
    accept: 'xml',
  });
  return res?.body ?? null;
}

/** arXiv search, 20 entries from `start`, by relevance or by submission date. */
export async function arxivSearch(q: ArxivQuery, signal?: AbortSignal): Promise<SourcePage> {
  const search = arxivSearchQuery(q);
  if (!search) return { source: 'arxiv', total: 0, candidates: [] };
  const xml = await query(
    {
      search_query: search,
      start: String(q.start),
      max_results: '20',
      sortBy: q.sort === 'newest' ? 'submittedDate' : 'relevance',
      sortOrder: 'descending',
    },
    PACE.arxiv!.fillMaxWaitMs,
    signal,
  );
  const parsed = parseArxivFeed(xml ?? '', q.start, new Date().getUTCFullYear());
  return { source: 'arxiv', ...parsed };
}

/** One arXiv record by id (`id_list`), cached for 30 days; waits at most 6 s for arXiv's pace. */
export function arxivById(id: string, signal?: AbortSignal): Promise<Candidate | null> {
  const clean = normArxiv(id);
  if (!clean) return Promise.resolve(null);
  return cachedNullable(
    `rr:arxiv:rec:${clean}`,
    RECORD_TTL_MS,
    async () => {
      const xml = await query({ id_list: clean, max_results: '1' }, 6_000, signal);
      return parseArxivFeed(xml ?? '', 0, new Date().getUTCFullYear()).candidates[0] ?? null;
    },
    { negativeTtlMs: 3_600_000 },
  );
}
