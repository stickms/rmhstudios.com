/**
 * PubMed, through NCBI's E-utilities: the biomedical literature's own index
 * and its MeSH-aware search. https://www.ncbi.nlm.nih.gov/books/NBK25497/
 *
 * Keyless: every request names the site in the User-Agent (through `sourceFetch`) and sends `tool=rmhstudios-research`,
 * and nothing else: no email, no key. Requests are paced to stay inside NCBI's three a second.
 *
 * A search returns candidates in PubMed's own order (`search/candidate.ts`); the joined search enriches them from
 * OpenAlex by PMID or DOI. A paper OpenAlex has never seen keeps its `pmid:…` address and still opens a work page.
 * NCBI asks that its disclaimer and copyright notice be evident to users: the footer and the source notes carry them.
 */
import { cached, cachedNullable } from '@/lib/cached.server';
import { SourceError, sourceFetch } from './net/http.server';
import { PACE } from './net/pace.server';
import {
  CANDIDATE_AUTHORS,
  candidateToRow,
  cleanTitle,
  familyOf,
  normDoi,
  paratextTitle,
  yearIn,
  type Candidate,
  type SourcePage,
} from './search/candidate';
import { groupSafe } from './search/query';
import type { TypeFilter } from './sources';
import type { WorkSummary } from './types';

const BASE = 'https://eutils.ncbi.nlm.nih.gov/entrez/eutils';
const TOOL = 'rmhstudios-research';

async function eutil(path: string, params: Record<string, string | number | undefined>, signal?: AbortSignal, page = true): Promise<string> {
  const url = new URL(`${BASE}/${path}`);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== '') url.searchParams.set(k, String(v));
  url.searchParams.set('tool', TOOL);
  const rule = PACE.pubmed!;
  const res = await sourceFetch(url, {
    source: 'pubmed',
    timeoutMs: rule.timeoutMs,
    maxWaitMs: page ? rule.pageMaxWaitMs : rule.fillMaxWaitMs,
    retries: 1,
    signal,
    accept: params.retmode === 'xml' ? 'xml' : 'json',
  });
  return res?.body ?? '';
}

/**
 * An E-utilities answer parsed as JSON. A 200 whose body is not JSON (a maintenance page, a proxy's error page) is the
 * source being down, a `SourceError`, so the paper API answers 503 and not 500. An empty body (a 404) is `{}`.
 */
function eutilJson<T>(body: string): T {
  if (!body) return {} as T;
  try {
    return JSON.parse(body) as T;
  } catch {
    throw new SourceError('pubmed', 200, 'down', 'pubmed answered with a body that is not JSON');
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
  error?: string;
}
interface ESummary {
  result?: (Record<string, ESummaryDoc> & { uids?: string[] }) | null;
}

export interface PubmedQuery {
  q: string;
  retstart: number;
  retmax: number;
  sort: 'relevance' | 'newest';
  from: number | null;
  to: number | null;
  type: TypeFilter;
  oaOnly: boolean;
}

/** The E-utilities `term`: the query as typed, then the filters. */
export function pubmedTerm(query: Pick<PubmedQuery, 'q' | 'from' | 'to' | 'type' | 'oaOnly'>): string {
  const parts = [`(${groupSafe(query.q)})`];
  if (query.from || query.to) parts.push(`${query.from ?? 1800}:${query.to ?? 3000}[dp]`);
  if (query.type === 'article') parts.push('journal article[pt]');
  if (query.type === 'preprint') parts.push('preprint[pt]');
  if (query.oaOnly) parts.push('"free full text"[sb]');
  return parts.join(' AND ');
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

function isoDate(doc: ESummaryDoc): string | null {
  const m = /^(\d{4})\/(\d{2})\/(\d{2})/.exec(doc.sortpubdate ?? '');
  return m ? `${m[1]}-${m[2]}-${m[3]}` : null;
}

/** One ESummary record as a candidate. Exported for the tests. */
export function pubmedCandidate(doc: ESummaryDoc, rank: number, maxYear: number): Candidate | null {
  const pmid = doc.uid ?? '';
  if (!/^\d{1,9}$/.test(pmid) || doc.error) return null;
  const title = cleanTitle(doc.title ?? '');
  if (!title) return null;
  const types = (doc.pubtype ?? []).map((t) => t.toLowerCase());
  const type = pubmedType(doc.pubtype);
  const paratext = paratextTitle(title) || types.some((t) => t === 'published erratum' || t === 'retraction of publication');
  const kind = paratext ? 'other' : type === 'preprint' ? 'preprint' : type === 'journal article' || types.includes('review') ? 'article' : 'other';
  const authors = (doc.authors ?? []).filter((a) => a.name).map((a) => ({ name: a.name ?? '', family: familyOf(a.name ?? ''), orcid: null }));
  const doi = normDoi(idOf(doc, 'doi'));
  const pmcRaw = idOf(doc, 'pmc') ?? idOf(doc, 'pmcid');
  const pmcid = pmcRaw ? /pmc\d+/i.exec(pmcRaw)?.[0]?.toUpperCase() ?? null : null;
  const keys = [`pmid:${pmid}`];
  if (doi) keys.push(`doi:${doi}`);
  if (pmcid) keys.push(`pmcid:${pmcid}`);
  return {
    source: 'pubmed',
    rank,
    keys,
    links: [],
    title,
    subtitle: null,
    abstract: null,
    authors: authors.slice(0, CANDIDATE_AUTHORS),
    moreAuthors: authors.length > CANDIDATE_AUTHORS,
    venue: doc.fulljournalname ?? doc.source ?? null,
    year: yearIn(doc.sortpubdate ?? doc.pubdate, maxYear),
    date: isoDate(doc),
    type,
    kind,
    paratext,
    citedBy: null,
    // PubMed gives no licence. A PMC copy means it is free to read; the site still never copies it from here.
    isOpenAccess: !!pmcid,
    landingUrl: `https://pubmed.ncbi.nlm.nih.gov/${pmid}/`,
    arxivCategory: null,
    retracted: types.includes('retracted publication'),
    publisher: null,
  };
}

/** Search PubMed: esearch for the ids in PubMed's order, then esummary for their records. */
export async function pubmedSearch(q: PubmedQuery, signal?: AbortSignal): Promise<SourcePage> {
  const search = eutilJson<ESearch>(
    await eutil(
      'esearch.fcgi',
      {
        db: 'pubmed',
        term: pubmedTerm(q),
        retmode: 'json',
        retstart: q.retstart,
        retmax: q.retmax,
        sort: q.sort === 'newest' ? 'pub_date' : 'relevance',
      },
      signal,
    ),
  );
  const ids = search.esearchresult?.idlist ?? [];
  const total = Number(search.esearchresult?.count ?? 0) || 0;
  if (ids.length === 0) return { source: 'pubmed', total, candidates: [] };
  const summary = eutilJson<ESummary>(await eutil('esummary.fcgi', { db: 'pubmed', id: ids.join(','), retmode: 'json' }, signal));
  const maxYear = new Date().getUTCFullYear();
  const candidates: Candidate[] = [];
  ids.forEach((pmid, i) => {
    const doc = summary.result?.[pmid];
    const c = doc ? pubmedCandidate(doc, q.retstart + i + 1, maxYear) : null;
    if (c) candidates.push(c);
  });
  return { source: 'pubmed', total, candidates };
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
  // A record with no abstract is remembered for 6 hours, so a page that looks again on each view costs NCBI nothing.
  return cachedNullable(
    `rr:pm:abstract:v2:${pmid}`,
    7 * 24 * 3_600_000,
    async () => {
      const xml = await eutil('efetch.fcgi', { db: 'pubmed', id: pmid, rettype: 'abstract', retmode: 'xml' }, undefined, false);
      const parts: string[] = [];
      for (const m of xml.matchAll(/<AbstractText([^>]*)>([\s\S]*?)<\/AbstractText>/g)) {
        const label = /Label="([^"]+)"/.exec(m[1] ?? '')?.[1];
        const text = decodeXml(m[2] ?? '').trim();
        if (text) parts.push(label ? `${label.charAt(0)}${label.slice(1).toLowerCase()}. ${text}` : text);
      }
      return parts.length ? parts.join('\n\n') : null;
    },
    { negativeTtlMs: 6 * 3_600_000 },
  );
}

/** A record for a PMID OpenAlex does not know, so its page still opens. */
export function pubmedRecord(pmid: string): Promise<WorkSummary | null> {
  if (!/^\d{1,9}$/.test(pmid)) return Promise.resolve(null);
  return cached(
    `rr:pm:record:v2:${pmid}`,
    24 * 3_600_000,
    async () => {
      const summary = eutilJson<ESummary>(await eutil('esummary.fcgi', { db: 'pubmed', id: pmid, retmode: 'json' }, undefined, false));
      const doc = summary.result?.[pmid];
      const c = doc ? pubmedCandidate(doc, 1, new Date().getUTCFullYear()) : null;
      return c ? candidateToRow(c) : null;
    },
    { shouldCache: (v) => v != null },
  );
}
