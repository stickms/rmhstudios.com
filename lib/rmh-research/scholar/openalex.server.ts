/**
 * OpenAlex: the live index behind RMH Research. 250 million works in every
 * field, their authors, their references and who cites them, with open-access
 * PDF locations. https://docs.openalex.org
 *
 * Every call goes through `oaGet`, which names a lane and a kind for the credit
 * gate (`net/budget.server.ts`): keyless OpenAlex gives the server $0.10 a day,
 * and a search costs 10 credits, a list or filter 1, a single record or an
 * autocomplete nothing. `oaGet` asks the gate, sends the request through
 * `sourceFetch` (shared pacing, timeout, health) and reports the response's
 * rate-limit headers back to the gate. This is the only module that names
 * `api.openalex.org`.
 *
 * Optional configuration (never required):
 *   OPENALEX_API_KEY  a free key from openalex.org/settings/api-key: higher limits and deep paging. Sent as
 *                     `api_key` and stripped from every logged URL.
 *
 * No `mailto` is sent. Since February 2026 OpenAlex bills a request that carries one against a separate shared daily
 * allowance instead of the polite pool, so it no longer buys anything.
 */
import { cached } from '@/lib/cached.server';
import { fieldById, parseFieldId } from './fields';
import { shortId } from './ids';
import { doiPath, normArxiv } from './search/candidate';
import type { Lane } from './net/budget-policy';
import { noteJobFreeCall, noteOpenAlexResponse, releaseOpenAlex, repricedKind, reserveOpenAlex, type OaKind } from './net/budget.server';
import { sourceJson, SourceError } from './net/http.server';
import { PACE } from './net/pace.server';
import type { TypeFilter, WorkKind } from './sources';
import type {
  AuthorRef,
  Copy,
  FieldRef,
  InstitutionRef,
  Researcher,
  ResearcherSummary,
  TopicRef,
  Work,
  WorkSort,
  WorkSummary,
  WorkVersion,
  YearCount,
} from './types';

const BASE = 'https://api.openalex.org';
/** Every outbound request of the research sources names the site, never a reader (`net/user-agent.ts`). */
export { USER_AGENT } from './net/user-agent';
/** Authors kept on a list row; the work page keeps them all. */
const ROW_AUTHORS = 8;

/** The old name of `SourceError`, kept for the callers that test `instanceof`. */
export { SourceError as ScholarSourceError } from './net/http.server';
export type { OaKind } from './net/budget.server';

// ── the request layer ─────────────────────────────────────────────────────

/** What each kind of request costs in credits, keyless (measured from `X-RateLimit-Credits-Used`). */
export const KIND_PRICE: Record<OaKind, number> = { single: 0, autocomplete: 0, list: 1, group: 1, search: 10, batch: 1 };

export interface OaGetOptions {
  lane: Lane;
  kind: OaKind;
  signal?: AbortSignal | undefined;
  /** How long to wait for a pacing slot. Page paths 2 s, jobs 30 s. */
  maxWaitMs?: number | undefined;
  /** Retries on 5xx and short 429s. Page paths 1, jobs 3. */
  retries?: number | undefined;
}

/**
 * GET an OpenAlex path through the credit gate. Returns null on 404 and throws `SourceError` on anything else that
 * is not a 2xx, including a closed lane (kind 'budget', with the time it reopens).
 */
export async function oaGet<T>(
  path: string,
  params: Record<string, string | number | undefined>,
  opts: OaGetOptions,
): Promise<T | null> {
  const url = new URL(path, BASE);
  // The path must reach OpenAlex as written: no other host, no dot segment resolved away, no query or fragment
  // smuggled in. Every caller builds its path from validated ids, so this only fails on a bug or a crafted address.
  if (url.origin !== BASE || url.pathname !== path || url.search !== '' || url.hash !== '') {
    throw new SourceError('openalex', 0, 'bad-request', 'OpenAlex path refused');
  }
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== '') url.searchParams.set(k, String(v));
  const key = process.env.OPENALEX_API_KEY;
  if (key) url.searchParams.set('api_key', key);

  // A kind meant to be free that OpenAlex has started to charge for is admitted as a paid call at the price seen.
  const listed = KIND_PRICE[opts.kind];
  const repriced = listed === 0 ? await repricedKind(opts.kind) : null;
  const price = repriced ?? listed;
  const lane: Lane = repriced != null && opts.lane === 'free' ? 'enrich' : opts.lane;
  // A paid call reserves its price before it is sent, so calls in flight count against every cap.
  const reservation = await reserveOpenAlex(lane, price);
  if (lane === 'job' && price === 0) await noteJobFreeCall();

  const job = lane === 'job';
  try {
    return await sourceJson<T>(url, {
      source: 'openalex',
      pool: job ? 'job' : undefined,
      timeoutMs: job ? PACE['openalex:job']!.timeoutMs : PACE.openalex!.timeoutMs,
      maxWaitMs: opts.maxWaitMs ?? (job ? PACE['openalex:job']!.fillMaxWaitMs : PACE.openalex!.pageMaxWaitMs),
      retries: opts.retries ?? (job ? 3 : 1),
      signal: opts.signal,
      onResponse: (status, headers, body) => noteOpenAlexResponse(lane, opts.kind, price, status, headers, body, reservation),
    });
  } catch (err) {
    // No answer came. A request that timed out may still have been charged, so its reservation stands; one that was
    // never sent (our pacing was full, the source resting, the caller gone) or never connected is refunded.
    if (!(err instanceof SourceError && err.kind === 'timeout' && err.status === 0 && !opts.signal?.aborted)) releaseOpenAlex(reservation);
    throw err;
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
  /** submittedVersion (a preprint), acceptedVersion or publishedVersion. */
  version?: string | null;
  source?: RawSource | null;
}
interface RawInstitution {
  id?: string | null;
  ror?: string | null;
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
  /** Every institution the researcher was affiliated with, and the years (page select only). */
  affiliations?: { institution?: RawInstitution | null; years?: number[] | null }[] | null;
  is_claimed?: boolean | null;
  topics?: RawTopic[] | null;
  counts_by_year?: { year: number; cited_by_count?: number; works_count?: number }[] | null;
}
interface RawList<T> {
  meta?: { count?: number; page?: number; per_page?: number } | null;
  results?: T[] | null;
  group_by?: { key: string; key_display_name?: string; count: number }[] | null;
}

export const WORK_ROW_SELECT =
  'id,doi,display_name,publication_year,publication_date,type,cited_by_count,authorships,primary_location,best_oa_location,open_access,primary_topic,ids,is_retracted';
// `related_works` is no longer asked for: it was fetched and never shown. Neither select changes the price.
const WORK_PAGE_SELECT = `${WORK_ROW_SELECT},locations,abstract_inverted_index,topics,keywords,biblio,counts_by_year,referenced_works_count,language`;
const AUTHOR_ROW_SELECT = 'id,display_name,orcid,works_count,cited_by_count,summary_stats,last_known_institutions,topics';
const AUTHOR_PAGE_SELECT = `${AUTHOR_ROW_SELECT},display_name_alternatives,counts_by_year,affiliations,is_claimed`;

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
    kind: openAlexKind(raw.type ?? null),
    retracted: raw.is_retracted ?? false,
  };
}

/** The site's kind for an OpenAlex work type (the table in `search/candidate.ts`). */
export function openAlexKind(type: string | null): WorkKind {
  switch ((type ?? '').toLowerCase()) {
    case 'article':
    case 'review':
    case 'letter':
      return 'article';
    case 'preprint':
      return 'preprint';
    case 'book':
    case 'book-chapter':
    case 'monograph':
    case 'edited-book':
    case 'reference-entry':
      return 'book';
    case 'dataset':
      return 'dataset';
    case 'software':
      return 'software';
    default:
      return 'other';
  }
}

/** A work's other versions, from its locations: a submitted version is a preprint, a published one the record. */
export function versionsOf(raw: RawWork): WorkVersion[] {
  const out: WorkVersion[] = [];
  const seen = new Set<string>();
  for (const loc of raw.locations ?? []) {
    const url = loc.landing_page_url ?? loc.pdf_url ?? null;
    if (!url || seen.has(url)) continue;
    seen.add(url);
    const kind = loc.version === 'submittedVersion' ? 'preprint' : loc.version === 'publishedVersion' ? 'published' : 'version';
    const doi = /^https?:\/\/(dx\.)?doi\.org\//i.test(url) ? url.replace(/^https?:\/\/(dx\.)?doi\.org\//i, '').toLowerCase() : null;
    out.push({ id: '', kind, source: 'openalex', venue: loc.source?.display_name ?? null, year: null, doi, url });
    if (out.length >= 8) break;
  }
  return out;
}

const COPY_VERSIONS: Record<string, Copy['version']> = {
  submittedVersion: 'submitted',
  acceptedVersion: 'accepted',
  publishedVersion: 'published',
};

/** Every copy OpenAlex lists for a work, one per landing page (or PDF when it has none), at most 12. */
export function copiesOf(raw: RawWork): Copy[] {
  const out: Copy[] = [];
  const seen = new Set<string>();
  for (const loc of raw.locations ?? []) {
    const key = loc.landing_page_url ?? loc.pdf_url ?? null;
    if (!key || seen.has(key)) continue;
    seen.add(key);
    const licence = loc.license ? loc.license.trim().toLowerCase().replace(/^https:\/\/openalex\.org\/licenses\//, '') : null;
    out.push({
      host: loc.source?.display_name ?? loc.source?.host_organization_name ?? null,
      version: (loc.version && COPY_VERSIONS[loc.version]) || null,
      licence: licence || null,
      landingUrl: loc.landing_page_url ?? null,
      pdfUrl: loc.pdf_url ?? null,
      free: !!loc.is_oa,
      reusable: mayRedistribute(loc),
    });
    if (out.length >= 12) break;
  }
  return out;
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
    versions: versionsOf(raw),
    copies: copiesOf(raw),
  };
}

function institutionRef(i: RawInstitution): InstitutionRef {
  return { id: shortId(i.id), name: i.display_name ?? '', country: i.country_code ?? null, ror: rorIdOf(i.ror) };
}

/** A last-known institution without a ROR id takes the one its entry in `affiliations` carries. */
function withAffiliationRor(ref: InstitutionRef, affiliations: RawAuthor['affiliations']): InstitutionRef {
  if (ref.ror || !ref.id) return ref;
  const match = (affiliations ?? []).find((a) => shortId(a.institution?.id) === ref.id);
  return { ...ref, ror: rorIdOf(match?.institution?.ror) };
}

/** The bare ROR id from OpenAlex's `https://ror.org/05a28rw58`, or null. */
export function rorIdOf(raw: string | null | undefined): string | null {
  const m = raw ? /(?:ror\.org\/)?(0[a-z0-9]{6}\d{2})\/?$/i.exec(raw.trim()) : null;
  return m?.[1] ? m[1].toLowerCase() : null;
}

/** Affiliations with their years, the most recent first, at most 30. */
function affiliationsOf(rows: RawAuthor['affiliations']): { institution: InstitutionRef; years: number[] }[] {
  return (rows ?? [])
    .filter((a) => a.institution?.display_name)
    .map((a) => ({
      institution: institutionRef(a.institution!),
      years: [...new Set((a.years ?? []).filter((y) => Number.isInteger(y)))].sort((x, y) => y - x),
    }))
    .sort((a, b) => (b.years[0] ?? 0) - (a.years[0] ?? 0))
    .slice(0, 30);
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
    institutions: (raw.last_known_institutions ?? []).map((i) => withAffiliationRor(institutionRef(i), raw.affiliations)),
    worksByYear: yearsOf(raw.counts_by_year, 'works_count'),
    citesByYear: yearsOf(raw.counts_by_year, 'cited_by_count'),
    // All the topics OpenAlex lists (the field mix is summed over them); the Topics tree shows the first 12.
    topics: (raw.topics ?? []).slice(0, 50).map((t) => ({
      name: t.display_name ?? '',
      count: t.count ?? 0,
      field: fieldRef(t.field),
      subfield: t.subfield?.display_name ?? null,
    })),
    alternateNames: (raw.display_name_alternatives ?? []).slice(0, 6),
    affiliations: affiliationsOf(raw.affiliations),
    claimed: raw.is_claimed === true,
  };
}

// ── queries ───────────────────────────────────────────────────────────────

const HOUR = 3_600_000;
const SEARCH_TTL = 6 * HOUR;
const RECORD_TTL = 24 * HOUR;
const LIST_TTL = 12 * HOUR;
/** Rows per OpenAlex batch: a filter takes at most 100 values. */
const BATCH = 100;

const isPresent = (v: unknown) => v != null;

function chunks<T>(list: readonly T[], size: number): T[][] {
  const out: T[][] = [];
  for (let i = 0; i < list.length; i += size) out.push(list.slice(i, i + size));
  return out;
}

/** The search filters OpenAlex can apply natively. */
export interface OaFilterInput {
  from: number | null;
  to: number | null;
  oa: boolean;
  field: number | null;
  type: TypeFilter;
}

const OA_TYPE: Record<TypeFilter, string | null> = {
  any: null,
  article: 'type:article|review',
  preprint: 'type:preprint',
  book: 'type:book|book-chapter',
  dataset: 'type:dataset',
  // OpenAlex is not offered for software; the joined list asks DataCite.
  software: null,
};

/** OpenAlex's `filter=` for a search's year, type, open-access and field filters ('' when there are none). */
export function oaWorkFilter(f: OaFilterInput): string {
  const parts: string[] = [];
  if (f.from && f.to) parts.push(`publication_year:${f.from}-${f.to}`);
  else if (f.from) parts.push(`publication_year:>${f.from - 1}`);
  else if (f.to) parts.push(`publication_year:<${f.to + 1}`);
  const type = OA_TYPE[f.type];
  if (type) parts.push(type);
  if (f.oa) parts.push('is_oa:true');
  if (f.field) parts.push(`primary_topic.field.id:${f.field}`);
  return parts.join(',');
}

const SORTS: Record<WorkSort, string | undefined> = {
  relevance: undefined,
  cited: 'cited_by_count:desc',
  newest: 'publication_date:desc',
};

interface RawAutocomplete {
  meta?: { count?: number } | null;
  results?:
    | {
        id?: string;
        display_name?: string;
        hint?: string | null;
        entity_type?: string;
        cited_by_count?: number | null;
        works_count?: number | null;
        external_id?: string | null;
      }[]
    | null;
}

/** One row of OpenAlex's free title autocomplete: at most 10, most cited first. */
export interface TitleHit {
  id: string;
  title: string;
  /** The first authors' names, as OpenAlex gives them. */
  hint: string | null;
  citedBy: number;
  doi: string | null;
}

function titleHits(r: RawAutocomplete | null): TitleHit[] {
  return (r?.results ?? []).flatMap((x) => {
    const id = shortId(x.id);
    if (!id?.startsWith('W') || !x.display_name) return [];
    const doi = x.external_id && /doi\.org\//i.test(x.external_id) ? cleanIdUrl(x.external_id, /^https?:\/\/(dx\.)?doi\.org\//i)?.toLowerCase() ?? null : null;
    return [{ id, title: x.display_name.replace(/<\/?[a-z][^>]*>/gi, '').trim(), hint: x.hint ?? null, citedBy: x.cited_by_count ?? 0, doi }];
  });
}

/**
 * Free title matches: `/autocomplete/works`, at most 10 rows by citations. With an empty `q` it is the 10 most cited
 * works matching `filter`, which is how a list that cannot be fetched still shows its top (`lists.server.ts`).
 */
export async function titlesAutocomplete(
  q: string,
  filter: string | null,
  signal?: AbortSignal,
  maxWaitMs?: number,
): Promise<TitleHit[]> {
  const term = q.trim().slice(0, 80);
  const res = await oaGet<RawAutocomplete>(
    '/autocomplete/works',
    { q: term || undefined, filter: filter || undefined },
    { lane: 'free', kind: 'autocomplete', signal, maxWaitMs },
  );
  return titleHits(res);
}

/** How many works match a filter, from autocomplete's exact `meta.count`: free (the r-index counts with it). */
export async function countWorks(filter: string, opts: { lane: Lane; signal?: AbortSignal | undefined }): Promise<number> {
  const res = await oaGet<RawAutocomplete>('/autocomplete/works', { filter }, { lane: opts.lane, kind: 'autocomplete', signal: opts.signal });
  return res?.meta?.count ?? 0;
}

/**
 * OpenAlex rows for DOIs, keyed by each returned row's own DOI (lower case): one `filter=doi:a|b|…` per 100 (1 credit
 * each), with `include_xpac` so datasets and software are found too. A DOI can come back merged into another work, or
 * not at all; the caller looks those up singly.
 */
export async function rowsByDoi(dois: readonly string[], signal?: AbortSignal): Promise<Map<string, WorkSummary>> {
  const out = new Map<string, WorkSummary>();
  const clean = [...new Set(dois.map((d) => d.trim().toLowerCase()).filter((d) => /^10\.\d{4,9}\/[^,|\s]+$/.test(d)))];
  for (const part of chunks(clean, BATCH)) {
    const list = await oaGet<RawList<RawWork>>(
      '/works',
      { filter: `doi:${part.join('|')}`, include_xpac: 'true', 'per-page': BATCH, select: WORK_ROW_SELECT },
      { lane: 'enrich', kind: 'batch', signal },
    );
    for (const raw of list?.results ?? []) {
      const row = toWorkSummary(raw);
      if (row.ids.doi) out.set(row.ids.doi.toLowerCase(), row);
    }
  }
  return out;
}

/** OpenAlex rows for work ids (`W…`), keyed by id: one `filter=openalex_id:…` per 100 (1 credit each). */
export async function rowsByIds(ids: readonly string[], signal?: AbortSignal): Promise<Map<string, WorkSummary>> {
  const out = new Map<string, WorkSummary>();
  const clean = [...new Set(ids.map((i) => shortId(i)).filter((i): i is string => !!i && i.startsWith('W')))];
  for (const part of chunks(clean, BATCH)) {
    const list = await oaGet<RawList<RawWork>>(
      '/works',
      { filter: `openalex_id:${part.join('|')}`, 'per-page': BATCH, select: WORK_ROW_SELECT },
      { lane: 'enrich', kind: 'batch', signal },
    );
    for (const raw of list?.results ?? []) {
      const row = toWorkSummary(raw);
      if (row.id) out.set(row.id, row);
    }
  }
  return out;
}

/** OpenAlex rows for PubMed ids, keyed by PMID: one `filter=pmid:…` per 100 (1 credit each). */
export async function rowsByPmid(pmids: readonly string[], signal?: AbortSignal): Promise<Map<string, WorkSummary>> {
  const out = new Map<string, WorkSummary>();
  const clean = [...new Set(pmids.filter((p) => /^\d{1,9}$/.test(p)))];
  for (const part of chunks(clean, BATCH)) {
    const list = await oaGet<RawList<RawWork>>(
      '/works',
      { filter: `pmid:${part.join('|')}`, 'per-page': BATCH, select: WORK_ROW_SELECT },
      { lane: 'enrich', kind: 'batch', signal },
    );
    for (const raw of list?.results ?? []) {
      const row = toWorkSummary(raw);
      if (row.ids.pmid) out.set(row.ids.pmid, row);
    }
  }
  return out;
}

/** OpenAlex researcher rows for author ids (`A…`), keyed by id: one `filter=openalex_id:…` (1 credit). */
export async function authorRowsByIds(ids: readonly string[], signal?: AbortSignal): Promise<Map<string, ResearcherSummary>> {
  const out = new Map<string, ResearcherSummary>();
  const clean = [...new Set(ids.map((i) => shortId(i)).filter((i): i is string => !!i && i.startsWith('A')))];
  for (const part of chunks(clean, BATCH)) {
    const list = await oaGet<RawList<RawAuthor>>(
      '/authors',
      { filter: `openalex_id:${part.join('|')}`, 'per-page': BATCH, select: AUTHOR_ROW_SELECT },
      { lane: 'enrich', kind: 'batch', signal },
    );
    for (const raw of list?.results ?? []) {
      const row = toResearcherSummary(raw);
      if (row.id) out.set(row.id, row);
    }
  }
  return out;
}

/** One researcher row by id: a single record, free. */
export async function authorRowSingle(id: string, signal?: AbortSignal, maxWaitMs?: number): Promise<ResearcherSummary | null> {
  const path = authorPath(id);
  if (!path) return null;
  const raw = await oaGet<RawAuthor>(path, { select: AUTHOR_ROW_SELECT }, { lane: 'free', kind: 'single', signal, maxWaitMs });
  return raw ? toResearcherSummary(raw) : null;
}

/** The OpenAlex path for a work address (`W…`, `doi:…`, `pmid:…`, `pmcid:…`, `arxiv:…`). */
export function workPath(address: string): string | null {
  const a = address.trim();
  if (/^W\d+$/i.test(a)) return `/works/${a.toUpperCase()}`;
  const m = /^(doi|pmid|pmcid|arxiv):(.+)$/i.exec(a);
  if (!m?.[1] || !m[2]) return null;
  const kind = m[1].toLowerCase();
  const value = m[2].trim();
  if (kind === 'arxiv') {
    // An old-style arXiv id holds a `/` (hep-th/9901001), which stays a path separator in its DOI.
    const id = normArxiv(value);
    const path = id ? doiPath(`10.48550/arxiv.${id}`) : null;
    return path ? `/works/doi:${path}` : null;
  }
  if (kind === 'doi') {
    // Every segment encoded and dot segments refused, so the address can never leave `/works/doi:`.
    const path = doiPath(value);
    return path ? `/works/doi:${path}` : null;
  }
  if (kind === 'pmid') return /^\d{1,9}$/.test(value) ? `/works/pmid:${value}` : null;
  if (kind === 'pmcid') return /^pmc\d{1,12}$/i.test(value) ? `/works/pmcid:${value.toUpperCase()}` : null;
  return null;
}

/** One row by any work address: a single record, free. Null when OpenAlex does not know it. */
export async function rowSingle(address: string, signal?: AbortSignal, maxWaitMs?: number): Promise<WorkSummary | null> {
  const path = workPath(address);
  if (!path) return null;
  const raw = await oaGet<RawWork>(path, { select: WORK_ROW_SELECT }, { lane: 'free', kind: 'single', signal, maxWaitMs });
  return raw ? toWorkSummary(raw) : null;
}

/**
 * One paper's full record by any work address: a single record, free. Uncached: `fullWork` (`service.server.ts`)
 * keeps it stale-while-revalidate. Null when OpenAlex does not know it.
 */
export async function fetchWork(address: string, signal?: AbortSignal): Promise<Work | null> {
  const path = workPath(address);
  if (!path) return null;
  const raw = await oaGet<RawWork>(path, { select: WORK_PAGE_SELECT }, { lane: 'free', kind: 'single', signal });
  return raw ? toWork(raw) : null;
}

/** What OpenAlex search needs from a one-index search (`search/single.server.ts`). */
export interface OpenAlexSearchInput {
  q: string;
  page: number;
  sort: WorkSort;
  filter: OaFilterInput;
}

/**
 * OpenAlex `search=`: 10 credits a page, in the capped `search` lane, run only when the reader picks the OpenAlex
 * index. No year `group_by` any more (it cost 10 more): the year ruler counts the page's own rows.
 */
export async function searchWorksOpenAlex(input: OpenAlexSearchInput, signal?: AbortSignal): Promise<{ total: number; rows: WorkSummary[] }> {
  const list = await oaGet<RawList<RawWork>>(
    '/works',
    {
      search: input.q,
      filter: oaWorkFilter(input.filter) || undefined,
      sort: SORTS[input.sort],
      page: input.page,
      'per-page': 20,
      select: WORK_ROW_SELECT,
    },
    { lane: 'search', kind: 'search', signal },
  );
  return { total: list?.meta?.count ?? 0, rows: (list?.results ?? []).map((w) => toWorkSummary(w)) };
}

/** Researcher search beyond the free autocomplete top 10: `/authors?search=`, 10 credits, `search` lane. */
export function searchAuthorsPage(q: string, page: number, field: number | null): Promise<{ total: number; rows: ResearcherSummary[] }> {
  return cached(
    `rr:oa:authors:v2:${JSON.stringify({ q: q.toLowerCase(), page, field })}`,
    SEARCH_TTL,
    async () => {
      const list = await oaGet<RawList<RawAuthor>>(
        '/authors',
        {
          search: q,
          filter: field ? `topics.field.id:${field}` : undefined,
          page,
          'per-page': 20,
          select: AUTHOR_ROW_SELECT,
        },
        { lane: 'search', kind: 'search' },
      );
      return { total: list?.meta?.count ?? 0, rows: (list?.results ?? []).map(toResearcherSummary) };
    },
    { shouldCache: isPresent },
  );
}

/** One row of OpenAlex's free researcher autocomplete. */
export interface AuthorHit {
  id: string;
  name: string;
  hint: string | null;
  works: number;
  citations: number;
}

/** Free researcher matches: `/autocomplete/authors`, at most 10, with an optional field filter. */
export async function authorsAutocomplete(q: string, field: number | null, signal?: AbortSignal, maxWaitMs?: number): Promise<AuthorHit[]> {
  const res = await oaGet<RawAutocomplete>(
    '/autocomplete/authors',
    { q: q.trim().slice(0, 80), filter: field ? `topics.field.id:${field}` : undefined },
    { lane: 'free', kind: 'autocomplete', signal, maxWaitMs },
  );
  return (res?.results ?? []).flatMap((x) => {
    const id = shortId(x.id);
    return id?.startsWith('A') && x.display_name
      ? [{ id, name: x.display_name, hint: x.hint ?? null, works: x.works_count ?? 0, citations: x.cited_by_count ?? 0 }]
      : [];
  });
}

const foldName = (s: string) =>
  s
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();

/**
 * Researcher autocomplete re-ranked: drop one-paper profiles whose name has words beyond the query (autocomplete's
 * strays, such as a prize citation filed as a person), then exact name matches first, then works, then citations.
 */
export function rerankAuthorHits(q: string, hits: readonly AuthorHit[]): AuthorHit[] {
  const query = foldName(q);
  const qWords = new Set(query.split(' ').filter(Boolean));
  const kept = hits.filter((h) => {
    if (h.works > 1) return true;
    const extra = foldName(h.name)
      .split(' ')
      .filter((w) => w && !qWords.has(w));
    return extra.length === 0;
  });
  return kept
    .map((h, i) => ({ h, i, exact: foldName(h.name) === query ? 1 : 0 }))
    .sort((a, b) => b.exact - a.exact || b.h.works - a.h.works || b.h.citations - a.h.citations || a.i - b.i)
    .map((x) => x.h);
}

export interface WorkListPage {
  total: number;
  page: number;
  perPage: number;
  results: WorkSummary[];
}

/** Papers that cite a work (`cited-by`), or the papers it cites (`references`), most cited first: 1 credit. */
export async function fetchCitations(workId: string, dir: 'cited-by' | 'references', page: number, perPage = 20, signal?: AbortSignal): Promise<WorkListPage> {
  const id = shortId(workId);
  if (!id) return { total: 0, page, perPage, results: [] };
  const list = await oaGet<RawList<RawWork>>(
    '/works',
    {
      filter: citationsFilter(id, dir),
      sort: 'cited_by_count:desc',
      page,
      'per-page': perPage,
      select: WORK_ROW_SELECT,
    },
    { lane: 'page', kind: 'list', signal },
  );
  return { total: list?.meta?.count ?? 0, page, perPage, results: (list?.results ?? []).map((w) => toWorkSummary(w)) };
}

export function citationsFilter(workId: string, dir: 'cited-by' | 'references'): string {
  return dir === 'cited-by' ? `cites:${workId}` : `cited_by:${workId}`;
}

export function authorPath(address: string): string | null {
  const a = address.trim();
  if (/^A\d+$/i.test(a)) return `/authors/${a.toUpperCase()}`;
  const m = /^orcid:(\d{4}-\d{4}-\d{4}-\d{3}[\dX])$/i.exec(a);
  return m?.[1] ? `/authors/orcid:${m[1].toUpperCase()}` : null;
}

/** One researcher, by OpenAlex id or ORCID: a single record, free, cached for 12 hours. */
export function getResearcher(address: string): Promise<Researcher | null> {
  const path = authorPath(address);
  if (!path) return Promise.resolve(null);
  return cached(
    // v2: institutions carry their ROR id.
    `rr:oa:author:v3:${path}`,
    LIST_TTL,
    async () => {
      const raw = await oaGet<RawAuthor>(path, { select: AUTHOR_PAGE_SELECT }, { lane: 'free', kind: 'single' });
      return raw ? toResearcher(raw) : null;
    },
    { shouldCache: isPresent },
  );
}

/** A researcher's papers, most cited or newest first: 1 credit. */
export async function fetchAuthorWorks(authorId: string, page: number, sort: 'cited' | 'newest', perPage = 20, signal?: AbortSignal): Promise<WorkListPage> {
  const id = shortId(authorId);
  if (!id) return { total: 0, page, perPage, results: [] };
  const list = await oaGet<RawList<RawWork>>(
    '/works',
    {
      filter: `author.id:${id}`,
      sort: sort === 'cited' ? 'cited_by_count:desc' : 'publication_date:desc',
      page,
      'per-page': perPage,
      select: WORK_ROW_SELECT,
    },
    { lane: 'page', kind: 'list', signal },
  );
  return { total: list?.meta?.count ?? 0, page, perPage, results: (list?.results ?? []).map((w) => toWorkSummary(w)) };
}

export interface FieldFeed {
  fieldId: number;
  since: string;
  total: number;
  results: WorkSummary[];
  topTopics: { name: string; count: number }[];
}

/** The filter a field's feed reads: articles and reviews of the field published since `since`. */
export function fieldFeedFilter(fieldId: number, since: string): string {
  // Articles and reviews only: OpenAlex also files whole journals and front matter as works, and a journal's
  // record would otherwise top its field's list.
  return `primary_topic.field.id:${fieldId},from_publication_date:${since},type:article|review,is_paratext:false`;
}

/**
 * What a field has been citing lately: its most cited papers published since `since` (an ISO date the caller picks,
 * so this module never reads the clock), and its busiest topics in that window. 2 credits.
 */
export async function fetchFieldFeed(fieldId: number, since: string, perPage = 12): Promise<FieldFeed> {
  const filter = fieldFeedFilter(fieldId, since);
  const [list, topics] = await Promise.all([
    oaGet<RawList<RawWork>>('/works', { filter, sort: 'cited_by_count:desc', 'per-page': perPage, select: WORK_ROW_SELECT }, { lane: 'page', kind: 'list' }),
    oaGet<RawList<never>>('/works', { filter, group_by: 'primary_topic.id' }, { lane: 'page', kind: 'group' }),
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
}

export interface Suggestion {
  kind: 'work' | 'author';
  id: string;
  label: string;
  hint: string | null;
}

/** Type-ahead over works and authors: free autocomplete, waiting at most 300 ms for a slot (none when busy). */
export function suggest(q: string): Promise<Suggestion[]> {
  const term = q.trim().slice(0, 80);
  if (term.length < 2) return Promise.resolve([]);
  return cached(
    `rr:oa:suggest:v2:${term.toLowerCase()}`,
    HOUR,
    async () => {
      const busy = (err: unknown) => {
        if (err instanceof SourceError) return null;
        throw err;
      };
      const [works, authors] = await Promise.all([
        titlesAutocomplete(term, null, undefined, 300).catch(busy),
        authorsAutocomplete(term, null, undefined, 300).catch(busy),
      ]);
      const people: Suggestion[] = rerankAuthorHits(term, authors ?? [])
        .slice(0, 3)
        .map((a) => ({ kind: 'author', id: a.id, label: a.name, hint: a.hint }));
      const papers: Suggestion[] = (works ?? []).slice(0, 5).map((w) => ({ kind: 'work', id: w.id, label: w.title, hint: w.hint }));
      return { list: [...people, ...papers], complete: works != null && authors != null };
    },
    // An answer cut short by a busy source is not kept.
    { shouldCache: (v) => (v as { complete?: boolean } | null)?.complete === true },
  ).then((v) => v.list);
}

export interface PulseData {
  since: string;
  total: number;
  results: WorkSummary[];
  fields: { id: number; count: number }[];
}

/** The filter the pulse reads: articles published since `since`. */
export function pulseFilter(since: string): string {
  return `from_publication_date:${since},type:article,is_paratext:false`;
}

/**
 * The whole index lately: the most cited papers published since `since`, and how many papers each field published
 * in that window. What the home page's folders and front table show. 2 credits.
 */
export async function fetchPulse(since: string, perPage = 10): Promise<PulseData> {
  const filter = pulseFilter(since);
  const [list, fields] = await Promise.all([
    oaGet<RawList<RawWork>>('/works', { filter, sort: 'cited_by_count:desc', 'per-page': perPage, select: WORK_ROW_SELECT }, { lane: 'page', kind: 'list' }),
    oaGet<RawList<never>>('/works', { filter, group_by: 'primary_topic.field.id' }, { lane: 'page', kind: 'group' }),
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
export const ARXIV_ID_RE = /^(?:\d{4}\.\d{4,5}|[a-z-]+(?:\.[a-z]{2})?\/\d{7})(?:v\d+)?$/i;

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
      const raw = await oaGet<RawWork>(`/works/${id}`, { select: PDF_SELECT }, { lane: 'free', kind: 'single' });
      return raw ? pdfCandidatesOf(raw) : null;
    },
    { shouldCache: isPresent },
  );
}

/**
 * How many works match an OpenAlex filter, per publication year, oldest first: one `group_by` call, 1 credit in the
 * page lane (the credit gate may refuse it with a `budget` SourceError).
 */
export async function fetchYearCounts(filter: string, signal?: AbortSignal): Promise<YearCount[]> {
  const list = await oaGet<RawList<never>>('/works', { filter, group_by: 'publication_year' }, { lane: 'page', kind: 'group', signal });
  return (list?.group_by ?? [])
    .flatMap((g) => {
      const year = Number(g.key);
      return Number.isInteger(year) && g.count > 0 ? [{ year, count: g.count }] : [];
    })
    .sort((a, b) => a.year - b.year);
}
