/**
 * OpenAlex: the live index behind RMH Research. 250 million works in every
 * field, their authors, their references and who cites them, with open-access
 * PDF locations. https://docs.openalex.org
 *
 * Every call goes through `oaGet`, which spaces requests to stay inside
 * OpenAlex's polite rate (about 10 a second; we keep under 7 per process),
 * retries a 429 or a 5xx with backoff, and times out. Results are cached with
 * `cached()` so a page a hundred people open costs one request.
 *
 * Optional configuration (never required):
 *   OPENALEX_API_KEY  a free key from openalex.org/settings/api-key: higher limits and deep paging.
 *
 * No `mailto` is sent. Since February 2026 OpenAlex bills a request that carries one against a separate shared daily
 * allowance instead of the polite pool, so it no longer buys anything.
 *
 * Global `fetch` on purpose (not `safeFetch`): the host is fixed, never
 * user-supplied, and the API cache-policy probe stubs global fetch.
 */
import { cached } from '@/lib/cached.server';
import { fieldById, parseFieldId } from './fields';
import { shortId } from './ids';
import type {
  AuthorRef,
  AuthorSearchResult,
  FieldRef,
  InstitutionRef,
  Researcher,
  ResearcherSummary,
  TopicRef,
  Work,
  WorkSearchResult,
  WorkSort,
  WorkSummary,
  YearCount,
} from './types';

const BASE = 'https://api.openalex.org';
/** Every outbound request of the research sources names the site, never a reader. */
export const USER_AGENT = 'rmhstudios-research/1.0 (+https://rmhstudios.com/rmh-research)';
const TIMEOUT_MS = 12_000;
/** Authors kept on a list row; the work page keeps them all. */
const ROW_AUTHORS = 8;

export class ScholarSourceError extends Error {
  constructor(
    readonly source: 'openalex' | 'pubmed' | 'crossref',
    readonly status: number,
    message: string,
  ) {
    super(message);
    this.name = 'ScholarSourceError';
  }
}

// ── the request layer ─────────────────────────────────────────────────────

/** The earliest moment the next request may leave this process. A spacing gate, not a cache. */
let nextSlotAt = 0;

function spacingMs(): number {
  return process.env.OPENALEX_API_KEY ? 110 : 160;
}

async function takeSlot(): Promise<void> {
  const now = Date.now();
  const at = Math.max(now, nextSlotAt);
  nextSlotAt = at + spacingMs();
  if (at > now) await new Promise((resolve) => setTimeout(resolve, at - now));
}

function withCredentials(url: URL): URL {
  const key = process.env.OPENALEX_API_KEY;
  if (key) url.searchParams.set('api_key', key);
  return url;
}

export interface OaGetOptions {
  signal?: AbortSignal | undefined;
  timeoutMs?: number | undefined;
}

/** GET an OpenAlex path. Returns null on 404; throws `ScholarSourceError` on anything else that is not a 200. */
export async function oaGet<T>(
  path: string,
  params: Record<string, string | number | undefined> = {},
  opts: OaGetOptions = {},
): Promise<T | null> {
  const url = new URL(path, BASE);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== '') url.searchParams.set(k, String(v));
  withCredentials(url);
  for (let attempt = 0; ; attempt++) {
    await takeSlot();
    const signals = [AbortSignal.timeout(opts.timeoutMs ?? TIMEOUT_MS)];
    if (opts.signal) signals.push(opts.signal);
    const res = await fetch(url, {
      headers: { accept: 'application/json', 'user-agent': USER_AGENT },
      signal: AbortSignal.any(signals),
    });
    if (res.ok) return (await res.json()) as T;
    if (res.status === 404) return null;
    const retryable = res.status === 429 || res.status >= 500;
    if (retryable && attempt < 3) {
      const after = Number(res.headers.get('retry-after'));
      const wait = Number.isFinite(after) && after > 0 ? Math.min(after * 1000, 8000) : 600 * 2 ** attempt;
      await res.body?.cancel();
      await new Promise((resolve) => setTimeout(resolve, wait));
      continue;
    }
    const text = (await res.text()).slice(0, 200);
    throw new ScholarSourceError('openalex', res.status, `OpenAlex ${res.status}: ${text}`);
  }
}

// ── raw shapes (only what we read) ─────────────────────────────────────────

interface RawField {
  id?: string | null;
  display_name?: string | null;
}
interface RawTopic {
  id?: string | null;
  display_name?: string | null;
  count?: number | null;
  subfield?: RawField | null;
  field?: RawField | null;
}
interface RawSource {
  display_name?: string | null;
  host_organization_name?: string | null;
}
interface RawLocation {
  pdf_url?: string | null;
  landing_page_url?: string | null;
  is_oa?: boolean | null;
  /** The copy's licence as OpenAlex reads it: `cc-by`, `cc-by-nc-nd`, `public-domain`, `other-oa`…, or null. */
  license?: string | null;
  source?: RawSource | null;
}
interface RawInstitution {
  id?: string | null;
  display_name?: string | null;
  country_code?: string | null;
}
interface RawAuthorship {
  author?: { id?: string | null; display_name?: string | null; orcid?: string | null } | null;
  institutions?: RawInstitution[] | null;
  raw_author_name?: string | null;
}
export interface RawWork {
  id?: string | null;
  doi?: string | null;
  display_name?: string | null;
  title?: string | null;
  publication_year?: number | null;
  publication_date?: string | null;
  type?: string | null;
  cited_by_count?: number | null;
  authorships?: RawAuthorship[] | null;
  primary_location?: RawLocation | null;
  best_oa_location?: RawLocation | null;
  locations?: RawLocation[] | null;
  open_access?: { is_oa?: boolean | null; oa_status?: string | null; oa_url?: string | null } | null;
  primary_topic?: RawTopic | null;
  topics?: RawTopic[] | null;
  keywords?: { display_name?: string | null }[] | null;
  ids?: { openalex?: string; doi?: string; pmid?: string; pmcid?: string; arxiv?: string } | null;
  abstract_inverted_index?: Record<string, number[]> | null;
  biblio?: { volume?: string | null; issue?: string | null; first_page?: string | null; last_page?: string | null } | null;
  counts_by_year?: { year: number; cited_by_count?: number; works_count?: number }[] | null;
  related_works?: string[] | null;
  referenced_works_count?: number | null;
  language?: string | null;
  is_retracted?: boolean | null;
}
interface RawAuthor {
  id?: string | null;
  display_name?: string | null;
  display_name_alternatives?: string[] | null;
  orcid?: string | null;
  works_count?: number | null;
  cited_by_count?: number | null;
  summary_stats?: { h_index?: number | null; i10_index?: number | null; '2yr_mean_citedness'?: number | null } | null;
  last_known_institutions?: RawInstitution[] | null;
  topics?: RawTopic[] | null;
  counts_by_year?: { year: number; cited_by_count?: number; works_count?: number }[] | null;
}
interface RawList<T> {
  meta?: { count?: number; page?: number; per_page?: number } | null;
  results?: T[] | null;
  group_by?: { key: string; key_display_name?: string; count: number }[] | null;
}

export const WORK_ROW_SELECT =
  'id,doi,display_name,publication_year,publication_date,type,cited_by_count,authorships,primary_location,best_oa_location,open_access,primary_topic,ids';
const WORK_PAGE_SELECT = `${WORK_ROW_SELECT},locations,abstract_inverted_index,topics,keywords,biblio,counts_by_year,related_works,referenced_works_count,language,is_retracted`;
const AUTHOR_ROW_SELECT = 'id,display_name,orcid,works_count,cited_by_count,summary_stats,last_known_institutions,topics';
const AUTHOR_PAGE_SELECT = `${AUTHOR_ROW_SELECT},display_name_alternatives,counts_by_year`;

// ── mapping ───────────────────────────────────────────────────────────────

function fieldRef(raw: RawField | null | undefined): FieldRef | null {
  const id = parseFieldId(raw?.id);
  if (id == null) return null;
  return { id, name: fieldById(id)?.name ?? raw?.display_name ?? '' };
}

function cleanIdUrl(raw: string | null | undefined, prefix: RegExp): string | null {
  if (!raw) return null;
  return raw.replace(prefix, '') || null;
}

/** Rebuild an abstract from OpenAlex's inverted index (word → positions). */
export function abstractFromIndex(index: Record<string, number[]> | null | undefined): string | null {
  if (!index) return null;
  const words: string[] = [];
  for (const [word, positions] of Object.entries(index)) for (const p of positions) words[p] = word;
  const text = words
    .filter((w) => w !== undefined)
    .join(' ')
    .replace(/\s+([,.;:!?)])/g, '$1')
    .trim();
  return text.length > 0 ? text : null;
}

function authorRef(a: RawAuthorship): AuthorRef {
  return {
    id: shortId(a.author?.id),
    name: a.author?.display_name ?? a.raw_author_name ?? '',
    orcid: cleanIdUrl(a.author?.orcid, /^https?:\/\/orcid\.org\//i),
    institutions: (a.institutions ?? []).map((i) => i.display_name ?? '').filter(Boolean),
  };
}

export function toWorkSummary(raw: RawWork, maxAuthors = ROW_AUTHORS): WorkSummary {
  const id = shortId(raw.id) ?? '';
  const authorships = raw.authorships ?? [];
  const best = raw.best_oa_location ?? null;
  const primary = raw.primary_location ?? null;
  const pdfUrl = best?.pdf_url ?? (primary?.is_oa ? (primary.pdf_url ?? null) : null);
  return {
    id,
    title: (raw.display_name ?? raw.title ?? '').replace(/<\/?[a-z][^>]*>/gi, '').trim(),
    year: raw.publication_year ?? null,
    date: raw.publication_date ?? null,
    type: raw.type ?? null,
    venue: primary?.source?.display_name ?? best?.source?.display_name ?? null,
    authors: authorships.slice(0, maxAuthors).map(authorRef),
    moreAuthors: authorships.length > maxAuthors,
    citedBy: raw.cited_by_count ?? 0,
    field: fieldRef(raw.primary_topic?.field),
    ids: {
      openalex: id || null,
      doi: cleanIdUrl(raw.ids?.doi ?? raw.doi, /^https?:\/\/(dx\.)?doi\.org\//i),
      pmid: cleanIdUrl(raw.ids?.pmid, /^https?:\/\/pubmed\.ncbi\.nlm\.nih\.gov\//i)?.replace(/\/$/, '') ?? null,
      pmcid:
        cleanIdUrl(raw.ids?.pmcid, /^https?:\/\/(www\.)?ncbi\.nlm\.nih\.gov\/pmc\/articles\//i)?.replace(/\/$/, '') ??
        null,
      arxiv: cleanIdUrl(raw.ids?.arxiv, /^https?:\/\/arxiv\.org\/abs\//i),
    },
    locations: {
      pdfUrl,
      landingUrl: primary?.landing_page_url ?? best?.landing_page_url ?? null,
      isOpenAccess: raw.open_access?.is_oa ?? false,
      oaStatus: raw.open_access?.oa_status ?? null,
      // Rows carry only the primary and best locations, so a row can say false where the paper's page says true.
      readable: pdfCandidatesOf(raw).urls.length > 0,
    },
    source: 'openalex',
  };
}

function topicRef(t: RawTopic): TopicRef {
  return {
    id: shortId(t.id) ?? '',
    name: t.display_name ?? '',
    field: fieldRef(t.field),
    subfield: t.subfield?.display_name ?? null,
  };
}

function yearsOf(rows: { year: number; cited_by_count?: number; works_count?: number }[] | null | undefined, key: 'cited_by_count' | 'works_count'): YearCount[] {
  return (rows ?? []).map((r) => ({ year: r.year, count: r[key] ?? 0 })).sort((a, b) => a.year - b.year);
}

export function toWork(raw: RawWork): Work {
  return {
    ...toWorkSummary(raw, 400),
    abstract: abstractFromIndex(raw.abstract_inverted_index),
    topics: (raw.topics ?? []).map(topicRef),
    keywords: (raw.keywords ?? []).map((k) => k.display_name ?? '').filter(Boolean),
    biblio: {
      volume: raw.biblio?.volume ?? null,
      issue: raw.biblio?.issue ?? null,
      firstPage: raw.biblio?.first_page ?? null,
      lastPage: raw.biblio?.last_page ?? null,
    },
    publisher: raw.primary_location?.source?.host_organization_name ?? null,
    citesByYear: yearsOf(raw.counts_by_year, 'cited_by_count'),
    referenceCount: raw.referenced_works_count ?? 0,
    related: (raw.related_works ?? []).map((r) => shortId(r)).filter((r): r is string => !!r),
    language: raw.language ?? null,
    retracted: raw.is_retracted ?? false,
  };
}

function institutionRef(i: RawInstitution): InstitutionRef {
  return { id: shortId(i.id), name: i.display_name ?? '', country: i.country_code ?? null };
}

function authorFields(topics: RawTopic[] | null | undefined): FieldRef[] {
  const weight = new Map<number, number>();
  for (const t of topics ?? []) {
    const f = fieldRef(t.field);
    if (f) weight.set(f.id, (weight.get(f.id) ?? 0) + (t.count ?? 1));
  }
  return [...weight.entries()]
    .sort((a, b) => b[1] - a[1])
    .map(([id]) => fieldById(id))
    .filter((f): f is NonNullable<typeof f> => f != null)
    .map((f) => ({ id: f.id, name: f.name }));
}

export function toResearcherSummary(raw: RawAuthor): ResearcherSummary {
  const inst = raw.last_known_institutions?.[0];
  return {
    id: shortId(raw.id) ?? '',
    name: raw.display_name ?? '',
    orcid: cleanIdUrl(raw.orcid, /^https?:\/\/orcid\.org\//i),
    institution: inst ? institutionRef(inst) : null,
    works: raw.works_count ?? 0,
    citations: raw.cited_by_count ?? 0,
    h: raw.summary_stats?.h_index ?? null,
    fields: authorFields(raw.topics).slice(0, 3),
    topTopics: (raw.topics ?? []).slice(0, 3).map((t) => t.display_name ?? '').filter(Boolean),
  };
}

export function toResearcher(raw: RawAuthor): Researcher {
  return {
    ...toResearcherSummary(raw),
    i10: raw.summary_stats?.i10_index ?? null,
    meanCitedness2y: raw.summary_stats?.['2yr_mean_citedness'] ?? null,
    institutions: (raw.last_known_institutions ?? []).map(institutionRef),
    worksByYear: yearsOf(raw.counts_by_year, 'works_count'),
    citesByYear: yearsOf(raw.counts_by_year, 'cited_by_count'),
    topics: (raw.topics ?? []).slice(0, 12).map((t) => ({
      name: t.display_name ?? '',
      count: t.count ?? 0,
      field: fieldRef(t.field),
    })),
    alternateNames: (raw.display_name_alternatives ?? []).slice(0, 6),
  };
}

// ── queries ───────────────────────────────────────────────────────────────

const HOUR = 3_600_000;
const SEARCH_TTL = 6 * HOUR;
const RECORD_TTL = 24 * HOUR;
const LIST_TTL = 12 * HOUR;

const isPresent = (v: unknown) => v != null;

export interface WorkSearchQuery {
  q: string;
  page: number;
  perPage: number;
  from?: number | undefined;
  to?: number | undefined;
  oa?: boolean | undefined;
  sort?: WorkSort | undefined;
  field?: number | undefined;
}

function workFilter(q: Omit<WorkSearchQuery, 'q' | 'page' | 'perPage' | 'sort'>, extra: string[] = []): string {
  const parts = [...extra];
  if (q.from) parts.push(`from_publication_date:${q.from}-01-01`);
  if (q.to) parts.push(`to_publication_date:${q.to}-12-31`);
  if (q.oa) parts.push('is_oa:true');
  if (q.field) parts.push(`primary_topic.field.id:${q.field}`);
  return parts.join(',');
}

const SORTS: Record<WorkSort, string | undefined> = {
  relevance: undefined,
  cited: 'cited_by_count:desc',
  newest: 'publication_date:desc',
};

export function searchWorks(query: WorkSearchQuery): Promise<WorkSearchResult> {
  const key = `rr:oa:works:${JSON.stringify(query)}`;
  return cached(
    key,
    SEARCH_TTL,
    async () => {
      const filter = workFilter(query);
      const common = { search: query.q, filter: filter || undefined };
      const [list, years] = await Promise.all([
        oaGet<RawList<RawWork>>('/works', {
          ...common,
          sort: SORTS[query.sort ?? 'relevance'],
          page: query.page,
          'per-page': query.perPage,
          select: WORK_ROW_SELECT,
        }),
        // The year ruler counts every match, not just this page; the first page asks once.
        query.page === 1 ? oaGet<RawList<never>>('/works', { ...common, group_by: 'publication_year' }) : null,
      ]);
      return {
        kind: 'works' as const,
        source: 'openalex' as const,
        total: list?.meta?.count ?? 0,
        page: query.page,
        perPage: query.perPage,
        results: (list?.results ?? []).map((w) => toWorkSummary(w)),
        years: (years?.group_by ?? [])
          .map((g) => ({ year: Number(g.key), count: g.count }))
          .filter((y) => Number.isFinite(y.year) && y.year > 1800)
          .sort((a, b) => a.year - b.year),
      };
    },
    { shouldCache: isPresent },
  );
}

export interface AuthorSearchQuery {
  q: string;
  page: number;
  perPage: number;
  field?: number | undefined;
}

export function searchAuthors(query: AuthorSearchQuery): Promise<AuthorSearchResult> {
  return cached(
    `rr:oa:authors:${JSON.stringify(query)}`,
    SEARCH_TTL,
    async () => {
      const list = await oaGet<RawList<RawAuthor>>('/authors', {
        search: query.q,
        filter: query.field ? `topics.field.id:${query.field}` : undefined,
        page: query.page,
        'per-page': query.perPage,
        select: AUTHOR_ROW_SELECT,
      });
      return {
        kind: 'authors' as const,
        source: 'openalex' as const,
        total: list?.meta?.count ?? 0,
        page: query.page,
        perPage: query.perPage,
        results: (list?.results ?? []).map(toResearcherSummary),
        years: [],
      };
    },
    { shouldCache: isPresent },
  );
}

/** The OpenAlex path for a work address (`W…`, `doi:…`, `pmid:…`, `pmcid:…`, `arxiv:…`). */
export function workPath(address: string): string | null {
  const a = address.trim();
  if (/^W\d+$/i.test(a)) return `/works/${a.toUpperCase()}`;
  const m = /^(doi|pmid|pmcid|arxiv):(.+)$/i.exec(a);
  if (!m?.[1] || !m[2]) return null;
  const kind = m[1].toLowerCase();
  const value = m[2].trim();
  if (kind === 'arxiv') return `/works/doi:10.48550/arxiv.${encodeURIComponent(value.toLowerCase())}`;
  if (kind === 'doi') return `/works/doi:${value.toLowerCase()}`;
  return `/works/${kind}:${encodeURIComponent(value)}`;
}

export function getWork(address: string): Promise<Work | null> {
  const path = workPath(address);
  if (!path) return Promise.resolve(null);
  return cached(
    // v2: the select gained `locations` and the record gained `locations.readable`.
    `rr:oa:work:v2:${path}`,
    RECORD_TTL,
    async () => {
      const raw = await oaGet<RawWork>(path, { select: WORK_PAGE_SELECT });
      return raw ? toWork(raw) : null;
    },
    { shouldCache: isPresent },
  );
}

// ── open-access PDFs ──────────────────────────────────────────────────────

/**
 * Where a paper's PDF may be fetched from, in the order to try, and where to send a reader instead. `urls` holds only
 * copies the site may keep and serve (`REDISTRIBUTABLE_LICENCES`). `hostUrl` is a free copy at its host, a PDF or the
 * page it sits on, whatever its licence; it is set whenever the sources list one, so a paper whose free copies may be
 * read but not copied has no `urls` and a `hostUrl`.
 */
export interface PdfCandidates {
  urls: string[];
  landingUrl: string | null;
  hostUrl: string | null;
}

/**
 * The licences under which the site may keep a copy of a paper and serve it from its own storage: the Creative Commons
 * licences that allow redistribution for any purpose, and the public domain. NC licences are left out because the
 * site is commercial. `other-oa`, publisher-specific and unknown licences are left out because free to read is not
 * free to copy: arXiv's default licence, for one, does not let another site store and serve its e-prints, and OpenAlex
 * reads no licence for most arXiv copies. A paper with no copy under one of these is linked to at its host instead.
 */
export const REDISTRIBUTABLE_LICENCES: ReadonlySet<string> = new Set(['cc-by', 'cc-by-sa', 'cc-by-nd', 'cc0', 'public-domain']);

/** True when OpenAlex lists this copy as free under a licence in `REDISTRIBUTABLE_LICENCES`. */
export function mayRedistribute(loc: RawLocation | null | undefined): boolean {
  if (!loc?.is_oa || !loc.license) return false;
  const licence = loc.license.trim().toLowerCase().replace(/^https:\/\/openalex\.org\/licenses\//, '');
  return REDISTRIBUTABLE_LICENCES.has(licence);
}

function hostIs(loc: RawLocation, pattern: RegExp): boolean {
  return pattern.test(loc.landing_page_url ?? '') || pattern.test(loc.pdf_url ?? '');
}
const ARXIV_HOST_RE = /^https?:\/\/(www\.|export\.)?arxiv\.org\//i;
const PMC_HOST_RE = /^https?:\/\/((www\.)?ncbi\.nlm\.nih\.gov\/pmc\/|(www\.)?europepmc\.org\/|pmc\.ncbi\.nlm\.nih\.gov\/)/i;

/** URLs tried per paper. The fetcher's own deadline bounds the time they take together. */
export const MAX_PDF_CANDIDATES = 6;
const PDF_SELECT = 'id,doi,ids,best_oa_location,primary_location,locations,open_access';
const ARXIV_ID_RE = /^(?:\d{4}\.\d{4,5}|[a-z-]+(?:\.[a-z]{2})?\/\d{7})(?:v\d+)?$/i;

/** The arXiv id in OpenAlex's `ids.arxiv` (`https://arxiv.org/abs/1706.03762`), or null when it is not one. */
function arxivIdOf(raw: string | null | undefined): string | null {
  const id = cleanIdUrl(raw, /^https?:\/\/(www\.)?arxiv\.org\/abs\//i)?.trim() ?? null;
  return id && ARXIV_ID_RE.test(id) ? id : null;
}

/**
 * `PMC5815332` from any spelling of a PMC id: OpenAlex gives a URL ending in the bare number, PubMed gives `PMC…`.
 */
export function normalizePmcid(raw: string | null | undefined): string | null {
  const m = raw ? /(?:^|\/)(?:pmc)?(\d{1,10})\/?$/i.exec(raw.trim()) : null;
  return m?.[1] ? `PMC${m[1]}` : null;
}

/**
 * Europe PMC's PDF rendering of a PMC article, the link its own article pages carry. The PMC copy OpenAlex lists sits
 * behind a challenge page for servers, so this is the biomedical fallback. Not reachable from every network either
 * (Europe PMC answers some data-centre addresses with a challenge), which the fetcher reports as a failed candidate.
 */
export function europePmcPdfUrl(pmcid: string | null | undefined): string | null {
  const id = normalizePmcid(pmcid);
  return id ? `https://europepmc.org/articles/${id}?pdf=render` : null;
}

/** Europe PMC's page for a PMC article, the place to send a reader to read it there. */
export function europePmcArticleUrl(pmcid: string | null | undefined): string | null {
  const id = normalizePmcid(pmcid);
  return id ? `https://europepmc.org/article/PMC/${id}` : null;
}

/** The URL itself when it is plain https with no credentials in it; anything else is never fetched. */
function httpsUrl(raw: string | null | undefined): string | null {
  if (!raw) return null;
  try {
    const url = new URL(raw.trim());
    if (url.protocol !== 'https:' || url.username || url.password) return null;
    return url.toString();
  } catch {
    return null;
  }
}

/** A page a reader can be sent to: http or https only, since it ends up in a link. */
function linkUrl(raw: string | null | undefined): string | null {
  if (!raw) return null;
  try {
    const url = new URL(raw.trim());
    return url.protocol === 'https:' || url.protocol === 'http:' ? url.toString() : null;
  } catch {
    return null;
  }
}

/**
 * A work's PDF candidates, in the order to try: arXiv's own copy first (always a PDF, and fast), then OpenAlex's best
 * open-access PDF, then every other open-access location's PDF, then Europe PMC for a PMC article. Each comes only from
 * a location whose own licence allows redistribution (`mayRedistribute`): the arXiv and Europe PMC copies need the
 * arXiv or PMC location to carry one. Deduplicated, https only, at most `MAX_PDF_CANDIDATES`; the last slot is kept for
 * Europe PMC when there is one, so a long list of repository copies cannot push out the one source every PMC article
 * has. Pure, for the tests.
 */
export function pdfCandidatesOf(raw: RawWork): PdfCandidates {
  const all = [raw.best_oa_location, raw.primary_location, ...(raw.locations ?? [])].filter(
    (loc): loc is RawLocation => !!loc,
  );
  const open = all.filter((loc) => loc.is_oa);
  const free = open.filter(mayRedistribute);
  const arxiv = arxivIdOf(raw.ids?.arxiv);
  const pmcid = normalizePmcid(raw.ids?.pmcid);

  const listed: (string | null | undefined)[] = [];
  if (arxiv && free.some((loc) => hostIs(loc, ARXIV_HOST_RE))) listed.push(`https://arxiv.org/pdf/${arxiv}`);
  for (const loc of free) listed.push(loc.pdf_url);
  const europe = free.some((loc) => hostIs(loc, PMC_HOST_RE)) ? europePmcPdfUrl(pmcid) : null;
  const urls: string[] = [];
  for (const candidate of listed) {
    const url = httpsUrl(candidate);
    if (url && url !== europe && !urls.includes(url)) urls.push(url);
  }
  const picked = europe ? [...urls.slice(0, MAX_PDF_CANDIDATES - 1), europe] : urls.slice(0, MAX_PDF_CANDIDATES);

  const doi = cleanIdUrl(raw.ids?.doi ?? raw.doi, /^https?:\/\/(dx\.)?doi\.org\//i);
  const landingUrl =
    linkUrl(raw.primary_location?.landing_page_url) ??
    linkUrl(raw.best_oa_location?.landing_page_url) ??
    linkUrl(raw.open_access?.oa_url) ??
    (doi ? `https://doi.org/${doi}` : null);
  let hostUrl: string | null = null;
  for (const loc of open) hostUrl ??= linkUrl(loc.pdf_url) ?? linkUrl(loc.landing_page_url);
  hostUrl ??= linkUrl(raw.open_access?.oa_url);
  if (arxiv) hostUrl ??= `https://arxiv.org/abs/${arxiv}`;
  hostUrl ??= europePmcArticleUrl(pmcid);
  return { urls: picked, landingUrl, hostUrl };
}

/**
 * The PDF candidates of one OpenAlex work (`W…` only; any other address is null), or null when OpenAlex does not know
 * it. These URLs are the only ones the PDF fetcher (`pdf.server.ts`) ever requests for the paper.
 */
export function pdfCandidates(workId: string): Promise<PdfCandidates | null> {
  const id = workId.trim().toUpperCase();
  if (!/^W\d{2,12}$/.test(id)) return Promise.resolve(null);
  return cached(
    `rr:oa:pdf:${id}`,
    RECORD_TTL,
    async () => {
      const raw = await oaGet<RawWork>(`/works/${id}`, { select: PDF_SELECT });
      return raw ? pdfCandidatesOf(raw) : null;
    },
    { shouldCache: isPresent },
  );
}

/** Rows for up to 50 OpenAlex work ids, in the order given; unknown ids are dropped. */
export async function getWorkRows(ids: readonly string[]): Promise<WorkSummary[]> {
  const clean = [...new Set(ids.map((i) => shortId(i)).filter((i): i is string => !!i && i.startsWith('W')))].slice(0, 50);
  if (clean.length === 0) return [];
  const rows = await cached(
    `rr:oa:rows:${clean.join('|')}`,
    RECORD_TTL,
    async () => {
      const list = await oaGet<RawList<RawWork>>('/works', {
        filter: `openalex_id:${clean.join('|')}`,
        'per-page': 50,
        select: WORK_ROW_SELECT,
      });
      return (list?.results ?? []).map((w) => toWorkSummary(w));
    },
    { shouldCache: isPresent },
  );
  const order = new Map(clean.map((id, i) => [id, i]));
  return [...rows].sort((a, b) => (order.get(a.id) ?? 0) - (order.get(b.id) ?? 0));
}

export interface WorkListPage {
  total: number;
  page: number;
  perPage: number;
  results: WorkSummary[];
}

/** Papers that cite a work (`cited-by`), or the papers it cites (`references`), most cited first. */
export function listCitations(workId: string, dir: 'cited-by' | 'references', page: number, perPage = 20): Promise<WorkListPage> {
  const id = shortId(workId);
  if (!id) return Promise.resolve({ total: 0, page, perPage, results: [] });
  return cached(
    `rr:oa:cites:${dir}:${id}:${page}:${perPage}`,
    LIST_TTL,
    async () => {
      const list = await oaGet<RawList<RawWork>>('/works', {
        filter: dir === 'cited-by' ? `cites:${id}` : `cited_by:${id}`,
        sort: 'cited_by_count:desc',
        page,
        'per-page': perPage,
        select: WORK_ROW_SELECT,
      });
      return {
        total: list?.meta?.count ?? 0,
        page,
        perPage,
        results: (list?.results ?? []).map((w) => toWorkSummary(w)),
      };
    },
    { shouldCache: isPresent },
  );
}

export function authorPath(address: string): string | null {
  const a = address.trim();
  if (/^A\d+$/i.test(a)) return `/authors/${a.toUpperCase()}`;
  const m = /^orcid:(\d{4}-\d{4}-\d{4}-\d{3}[\dX])$/i.exec(a);
  return m?.[1] ? `/authors/orcid:${m[1].toUpperCase()}` : null;
}

export function getResearcher(address: string): Promise<Researcher | null> {
  const path = authorPath(address);
  if (!path) return Promise.resolve(null);
  return cached(
    `rr:oa:author:${path}`,
    LIST_TTL,
    async () => {
      const raw = await oaGet<RawAuthor>(path, { select: AUTHOR_PAGE_SELECT });
      return raw ? toResearcher(raw) : null;
    },
    { shouldCache: isPresent },
  );
}

export function listAuthorWorks(
  authorId: string,
  page: number,
  sort: 'cited' | 'newest',
  perPage = 20,
): Promise<WorkListPage> {
  const id = shortId(authorId);
  if (!id) return Promise.resolve({ total: 0, page, perPage, results: [] });
  return cached(
    `rr:oa:aworks:${id}:${sort}:${page}:${perPage}`,
    LIST_TTL,
    async () => {
      const list = await oaGet<RawList<RawWork>>('/works', {
        filter: `author.id:${id}`,
        sort: sort === 'cited' ? 'cited_by_count:desc' : 'publication_date:desc',
        page,
        'per-page': perPage,
        select: WORK_ROW_SELECT,
      });
      return {
        total: list?.meta?.count ?? 0,
        page,
        perPage,
        results: (list?.results ?? []).map((w) => toWorkSummary(w)),
      };
    },
    { shouldCache: isPresent },
  );
}

export interface FieldFeed {
  fieldId: number;
  since: string;
  total: number;
  results: WorkSummary[];
  topTopics: { name: string; count: number }[];
}

/**
 * What a field has been citing lately: its most cited papers published since
 * `since` (an ISO date the caller picks, so this module never reads the
 * clock), and its busiest topics in that window.
 */
export function fieldFeed(fieldId: number, since: string, perPage = 12): Promise<FieldFeed> {
  return cached(
    `rr:oa:field:${fieldId}:${since}:${perPage}`,
    SEARCH_TTL,
    async () => {
      // Articles and reviews only: OpenAlex also files whole journals and front matter as works, and a journal's
      // record would otherwise top its field's list.
      const filter = `primary_topic.field.id:${fieldId},from_publication_date:${since},type:article|review,is_paratext:false`;
      const [list, topics] = await Promise.all([
        oaGet<RawList<RawWork>>('/works', {
          filter,
          sort: 'cited_by_count:desc',
          'per-page': perPage,
          select: WORK_ROW_SELECT,
        }),
        oaGet<RawList<never>>('/works', { filter, group_by: 'primary_topic.id' }),
      ]);
      return {
        fieldId,
        since,
        total: list?.meta?.count ?? 0,
        results: (list?.results ?? []).map((w) => toWorkSummary(w)),
        topTopics: (topics?.group_by ?? [])
          .slice(0, 10)
          .map((g) => ({ name: g.key_display_name ?? '', count: g.count }))
          .filter((t) => t.name),
      };
    },
    { shouldCache: isPresent },
  );
}

export interface Suggestion {
  kind: 'work' | 'author';
  id: string;
  label: string;
  hint: string | null;
}

interface RawAutocomplete {
  results?: { id?: string; display_name?: string; hint?: string | null; entity_type?: string }[] | null;
}

/** Type-ahead over works and authors. */
export function suggest(q: string): Promise<Suggestion[]> {
  const term = q.trim().slice(0, 80);
  if (term.length < 2) return Promise.resolve([]);
  return cached(
    `rr:oa:suggest:${term.toLowerCase()}`,
    HOUR,
    async () => {
      const [works, authors] = await Promise.all([
        oaGet<RawAutocomplete>('/autocomplete/works', { q: term }),
        oaGet<RawAutocomplete>('/autocomplete/authors', { q: term }),
      ]);
      const map = (kind: Suggestion['kind'], r: RawAutocomplete | null): Suggestion[] =>
        (r?.results ?? []).slice(0, 5).flatMap((x) => {
          const id = shortId(x.id);
          return id && x.display_name ? [{ kind, id, label: x.display_name, hint: x.hint ?? null }] : [];
        });
      return [...map('author', authors).slice(0, 3), ...map('work', works)];
    },
    { shouldCache: isPresent },
  );
}

/** Rows for PubMed ids, keyed by PMID, so a PubMed result can carry OpenAlex's citation count and PDF. */
export async function rowsByPmid(pmids: readonly string[]): Promise<Map<string, WorkSummary>> {
  const clean = [...new Set(pmids.filter((p) => /^\d{1,9}$/.test(p)))].slice(0, 50);
  const out = new Map<string, WorkSummary>();
  if (clean.length === 0) return out;
  const rows = await cached(
    `rr:oa:pmid:${clean.join('|')}`,
    RECORD_TTL,
    async () => {
      const list = await oaGet<RawList<RawWork>>('/works', {
        filter: `pmid:${clean.join('|')}`,
        'per-page': 50,
        select: WORK_ROW_SELECT,
      });
      return (list?.results ?? []).map((w) => toWorkSummary(w));
    },
    { shouldCache: isPresent },
  );
  for (const row of rows) if (row.ids.pmid) out.set(row.ids.pmid, row);
  return out;
}

export interface PulseData {
  since: string;
  total: number;
  results: WorkSummary[];
  fields: { id: number; count: number }[];
}

/**
 * The whole index lately: the most cited papers published since `since`, and how many papers each field published
 * in that window. What the home page's folders and front table show.
 */
export function pulse(since: string, perPage = 10): Promise<PulseData> {
  return cached(
    `rr:oa:pulse:${since}:${perPage}`,
    SEARCH_TTL,
    async () => {
      const filter = `from_publication_date:${since},type:article,is_paratext:false`;
      const [list, fields] = await Promise.all([
        oaGet<RawList<RawWork>>('/works', {
          filter,
          sort: 'cited_by_count:desc',
          'per-page': perPage,
          select: WORK_ROW_SELECT,
        }),
        oaGet<RawList<never>>('/works', { filter, group_by: 'primary_topic.field.id' }),
      ]);
      return {
        since,
        total: list?.meta?.count ?? 0,
        results: (list?.results ?? []).map((w) => toWorkSummary(w)),
        fields: (fields?.group_by ?? []).flatMap((g) => {
          const id = parseFieldId(g.key);
          return id ? [{ id, count: g.count }] : [];
        }),
      };
    },
    { shouldCache: isPresent },
  );
}
