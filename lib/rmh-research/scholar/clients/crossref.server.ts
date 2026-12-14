/**
 * Crossref's REST API: the DOI records of papers, books and datasets in every field. Keyless, no email (the public
 * pool: one list request at a time, about one a second). https://api.crossref.org
 *
 * Metadata only, and never the abstract: Crossref's abstracts are the publishers' copyright text in JATS, so the
 * select leaves them out. Crossref's query matches any word, so its total counts every record sharing one word; the
 * ranking (`search/rank.ts`) drops records that hold too few of the reader's words.
 */
import { sourceJson } from '../net/http.server';
import { PACE } from '../net/pace.server';
import {
  CANDIDATE_AUTHORS,
  cleanTitle,
  doiPath,
  familyOf,
  isOpenLicence,
  kindFromCrossref,
  normDoi,
  paratextTitle,
  stripEmails,
  yearIn,
  type Candidate,
  type SourcePage,
} from '../search/candidate';
import type { RawNoticeRecord } from '../notices';
import type { TypeFilter } from '../sources';
import type { WorkSort } from '../types';

const BASE = 'https://api.crossref.org';
const SELECT =
  'DOI,title,subtitle,container-title,issued,posted,published,type,author,is-referenced-by-count,relation,license,publisher,institution,URL,reference-count,volume,issue,page';

const ANY_TYPES = [
  'journal-article',
  'proceedings-article',
  'book-chapter',
  'book',
  'monograph',
  'edited-book',
  'reference-entry',
  'posted-content',
  'report',
  'dissertation',
  'dataset',
];
const TYPES: Record<Exclude<TypeFilter, 'any'>, string[]> = {
  article: ['journal-article', 'proceedings-article'],
  preprint: ['posted-content'],
  book: ['book', 'book-chapter', 'monograph', 'edited-book', 'reference-entry'],
  dataset: ['dataset'],
  software: [],
};

export interface CrossrefQuery {
  q: string;
  offset: number;
  rows?: number | undefined;
  sort: WorkSort;
  from: number | null;
  to: number | null;
  type: TypeFilter;
  /** Today as yyyy-mm-dd: `until-pub-date` keeps Crossref's records dated in the future out. */
  today: string;
}

interface RawDate {
  'date-parts'?: (number | null)[][] | null;
}
interface RawItem {
  DOI?: string;
  title?: string[];
  subtitle?: string[];
  'container-title'?: string[];
  issued?: RawDate;
  posted?: RawDate;
  published?: RawDate;
  type?: string;
  author?: { given?: string; family?: string; name?: string; ORCID?: string; affiliation?: { name?: string }[] }[];
  'is-referenced-by-count'?: number;
  relation?: Record<string, { 'id-type'?: string; id?: string }[]>;
  license?: { URL?: string; 'content-version'?: string; start?: RawDate }[];
  publisher?: string;
  institution?: { name?: string }[];
  URL?: string;
}
interface RawList {
  message?: { 'total-results'?: number; items?: RawItem[] } | null;
}
interface RawOne {
  message?: RawItem | null;
}

function dateOf(d: RawDate | undefined, maxYear: number): { year: number | null; date: string | null } {
  const parts = d?.['date-parts']?.[0] ?? [];
  const year = yearIn(parts[0] ?? null, maxYear);
  if (!year) return { year: null, date: null };
  const m = parts[1];
  const day = parts[2];
  const date = m && day ? `${year}-${String(m).padStart(2, '0')}-${String(day).padStart(2, '0')}` : null;
  return { year, date };
}

/** Open access means a Creative Commons licence on the version of record that has started by today. */
function openAccess(item: RawItem, today: string): boolean {
  return (item.license ?? []).some((l) => {
    if (l['content-version'] !== 'vor' || !isOpenLicence(l.URL)) return false;
    const p = l.start?.['date-parts']?.[0];
    if (!p?.[0]) return true;
    const start = `${p[0]}-${String(p[1] ?? 1).padStart(2, '0')}-${String(p[2] ?? 1).padStart(2, '0')}`;
    return start <= today;
  });
}

const RELATION_LINKS = ['is-preprint-of', 'has-preprint', 'is-version-of', 'has-version'];

/** One Crossref record as a candidate. Exported for the tests. */
export function crossrefCandidate(item: RawItem, rank: number, today: string): Candidate | null {
  const doi = normDoi(item.DOI);
  const title = cleanTitle(item.title?.[0] ?? '');
  if (!doi || !title) return null;
  const maxYear = Number(today.slice(0, 4));
  const { year, date } = item.type === 'posted-content' && item.posted ? dateOf(item.posted, maxYear) : dateOf(item.issued ?? item.published, maxYear);
  const { kind, paratext } = kindFromCrossref(item.type ?? '');
  const authors = (item.author ?? []).map((a) => {
    const name = stripEmails(a.name ?? [a.given, a.family].filter(Boolean).join(' '));
    const orcid = a.ORCID ? (/(\d{4}-\d{4}-\d{4}-\d{3}[\dX])/i.exec(a.ORCID)?.[1]?.toUpperCase() ?? null) : null;
    return { name, family: a.family ?? familyOf(name), orcid };
  });
  const links: string[] = [];
  for (const rel of RELATION_LINKS) {
    for (const r of item.relation?.[rel] ?? []) {
      const linked = r['id-type'] === 'doi' ? normDoi(r.id) : null;
      if (linked && linked !== doi) links.push(`doi:${linked}`);
    }
  }
  const venue = item['container-title']?.[0] ?? (item.type === 'posted-content' ? (item.institution?.[0]?.name ?? null) : null);
  return {
    source: 'crossref',
    rank,
    keys: [`doi:${doi}`],
    links,
    title,
    subtitle: item.subtitle?.[0] ? cleanTitle(item.subtitle[0]) : null,
    abstract: null,
    authors: authors.filter((a) => a.name).slice(0, CANDIDATE_AUTHORS),
    moreAuthors: authors.length > CANDIDATE_AUTHORS,
    venue: venue ? cleanTitle(venue) : null,
    year,
    date,
    type: item.type ?? null,
    kind: paratextTitle(title) ? 'other' : kind,
    paratext: paratext || paratextTitle(title),
    citedBy: item['is-referenced-by-count'] ?? null,
    isOpenAccess: openAccess(item, today),
    landingUrl: `https://doi.org/${doi}`,
    arxivCategory: null,
    retracted: false,
    publisher: item.publisher ?? null,
  };
}

/** Crossref's list search, paced on its list pool (one at a time). */
export async function crossrefSearch(q: CrossrefQuery, signal?: AbortSignal): Promise<SourcePage> {
  const url = new URL('/works', BASE);
  url.searchParams.set('query.bibliographic', q.q);
  url.searchParams.set('rows', String(q.rows ?? 40));
  url.searchParams.set('offset', String(q.offset));
  url.searchParams.set('select', SELECT);
  const types = q.type === 'any' ? ANY_TYPES : TYPES[q.type];
  const until = q.to && q.to < Number(q.today.slice(0, 4)) ? `${q.to}-12-31` : q.today;
  const filters = [...types.map((t) => `type:${t}`), `until-pub-date:${until}`];
  if (q.from) filters.push(`from-pub-date:${q.from}-01-01`);
  url.searchParams.set('filter', filters.join(','));
  if (q.sort === 'cited') {
    url.searchParams.set('sort', 'is-referenced-by-count');
    url.searchParams.set('order', 'desc');
  } else if (q.sort === 'newest') {
    url.searchParams.set('sort', 'published');
    url.searchParams.set('order', 'desc');
  }
  const res = await sourceJson<RawList>(url, {
    source: 'crossref',
    pool: 'list',
    timeoutMs: PACE['crossref:list']!.timeoutMs,
    maxWaitMs: PACE['crossref:list']!.pageMaxWaitMs,
    retries: 1,
    signal,
  });
  const items = res?.message?.items ?? [];
  const candidates: Candidate[] = [];
  for (const item of items) {
    const c = crossrefCandidate(item, q.offset + candidates.length + 1, q.today);
    if (c) candidates.push(c);
  }
  return { source: 'crossref', total: res?.message?.['total-results'] ?? null, candidates };
}

/** One Crossref record by DOI, paced on its single pool. Null when Crossref does not know the DOI. */
export async function crossrefWork(doi: string, signal?: AbortSignal, today = new Date().toISOString().slice(0, 10)): Promise<Candidate | null> {
  const path = doiPath(doi);
  if (!path) return null;
  const res = await sourceJson<RawOne>(`${BASE}/works/${path}`, {
    source: 'crossref',
    pool: 'single',
    timeoutMs: PACE['crossref:single']!.timeoutMs,
    maxWaitMs: PACE['crossref:single']!.fillMaxWaitMs,
    retries: 1,
    signal,
  });
  return res?.message ? crossrefCandidate(res.message, 1, today) : null;
}

/**
 * The notices on one DOI's Crossref record: `updated-by` (notices about it, Retraction Watch's included) and
 * `update-to` (what it is a notice for). Null when Crossref does not hold the DOI; every other failure throws the
 * source's `SourceError`, so a failure is never taken for "no notice". Paced on the single pool.
 */
export async function crossrefNoticeRecord(doi: string, signal?: AbortSignal): Promise<RawNoticeRecord | null> {
  const path = doiPath(doi);
  if (!path) return null;
  const res = await sourceJson<{ message?: RawNoticeRecord | null }>(`${BASE}/works/${path}`, {
    source: 'crossref',
    pool: 'single',
    timeoutMs: PACE['crossref:single']!.timeoutMs,
    maxWaitMs: PACE['crossref:single']!.fillMaxWaitMs,
    retries: 1,
    signal,
  });
  return res?.message ?? null;
}

/**
 * The notice fields of up to 50 DOIs in one list request (`filter=doi:a,doi:b,…`): `updated-by` survives the select
 * in a batch. Keyed by lower-case DOI; a DOI Crossref does not hold is absent. A DOI holding a comma would split the
 * filter, so the caller asks it singly. Every failure throws the source's `SourceError`. Paced on the list pool.
 */
export async function crossrefNoticeBatch(dois: readonly string[], signal?: AbortSignal): Promise<Map<string, RawNoticeRecord>> {
  const url = new URL(`${BASE}/works`);
  url.searchParams.set('filter', dois.map((d) => `doi:${d}`).join(','));
  url.searchParams.set('select', 'DOI,updated-by,update-to');
  url.searchParams.set('rows', String(dois.length));
  const res = await sourceJson<{ message?: { items?: (RawNoticeRecord & { DOI?: string | null })[] | null } | null }>(url, {
    source: 'crossref',
    pool: 'list',
    timeoutMs: PACE['crossref:list']!.timeoutMs,
    maxWaitMs: PACE['crossref:list']!.fillMaxWaitMs,
    retries: 1,
    signal,
  });
  const out = new Map<string, RawNoticeRecord>();
  for (const item of res?.message?.items ?? []) {
    const doi = normDoi(item.DOI);
    if (doi) out.set(doi, item);
  }
  return out;
}
