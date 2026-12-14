/**
 * Europe PMC's REST search: life-science papers and preprints, with citation counts. Keyless. Asked only when the
 * reader picks it: it is slow (3 to 29 s) and PubMed covers its field in the joined list. EMBL-EBI's terms expect it to
 * be named beside its data. https://europepmc.org/RestfulWebService
 */
import { sourceJson, type FailureKind } from '../net/http.server';
import { PACE } from '../net/pace.server';
import {
  CANDIDATE_AUTHORS,
  cleanTitle,
  familyOf,
  isOpenLicence,
  normDoi,
  paratextTitle,
  yearIn,
  type Candidate,
  type SourcePage,
} from '../search/candidate';
import { groupSafe } from '../search/query';
import type { TypeFilter } from '../sources';
import type { WorkSort } from '../types';

const BASE = 'https://www.ebi.ac.uk/europepmc/webservices/rest/search';
export const EUROPEPMC_PAGE_CAP = 10;
const PER_PAGE = 20;

export interface EuropePmcQuery {
  q: string;
  page: number;
  sort: WorkSort;
  from: number | null;
  to: number | null;
  type: TypeFilter;
  oaOnly: boolean;
}

interface RawResult {
  id?: string;
  source?: string;
  pmid?: string;
  pmcid?: string;
  doi?: string;
  title?: string;
  authorString?: string;
  authorList?: { author?: { fullName?: string; lastName?: string; authorId?: { type?: string; value?: string } }[] };
  journalTitle?: string;
  journalInfo?: { journal?: { title?: string } };
  bookOrReportDetails?: { publisher?: string };
  pubYear?: string;
  pubType?: string;
  isOpenAccess?: string;
  license?: string;
  citedByCount?: number;
  firstPublicationDate?: string;
  commentCorrectionList?: { commentCorrection?: { source?: string; id?: string; type?: string }[] };
}
interface RawSearch {
  hitCount?: number;
  resultList?: { result?: RawResult[] };
  errCode?: number;
  errMsg?: string;
}

/** The Europe PMC query: the query as typed, then the filters. */
export function europepmcQuery(q: Pick<EuropePmcQuery, 'q' | 'from' | 'to' | 'type' | 'oaOnly'>): string {
  const parts = [`(${groupSafe(q.q)})`];
  if (q.from || q.to) parts.push(`PUB_YEAR:[${q.from ?? 1800} TO ${q.to ?? 3000}]`);
  if (q.oaOnly) parts.push('OPEN_ACCESS:y');
  if (q.type === 'preprint') parts.push('SRC:PPR');
  const query = parts.join(' AND ');
  return q.type === 'article' ? `${query} NOT SRC:PPR` : query;
}

/** Europe PMC reports some errors inside a 200 (`errCode`): a malformed request, never worth a retry. */
export function classifyEuropePmc(status: number, body: string): FailureKind | null {
  if (status !== 200 || !body.includes('"errCode"')) return null;
  try {
    const parsed = JSON.parse(body) as RawSearch;
    if (parsed.errCode == null) return null;
    return parsed.errCode >= 500 ? 'down' : 'bad-request';
  } catch {
    return null;
  }
}

/** One Europe PMC result as a candidate. Exported for the tests. */
export function europepmcCandidate(r: RawResult, rank: number, maxYear: number): Candidate | null {
  const title = cleanTitle(r.title ?? '');
  if (!title) return null;
  const doi = normDoi(r.doi);
  const keys: string[] = [];
  if (doi) keys.push(`doi:${doi}`);
  const pmid = r.pmid ?? (r.source === 'MED' ? r.id : undefined);
  if (pmid && /^\d{1,9}$/.test(pmid)) keys.push(`pmid:${pmid}`);
  if (r.pmcid && /^pmc\d+$/i.test(r.pmcid)) keys.push(`pmcid:${r.pmcid.toUpperCase()}`);
  if (keys.length === 0) return null;
  const preprint = r.source === 'PPR' || (r.pubType ?? '').toLowerCase().includes('preprint');
  const links: string[] = [];
  for (const cc of r.commentCorrectionList?.commentCorrection ?? []) {
    if (!/preprint/i.test(cc.type ?? '') || !cc.id) continue;
    if (cc.source === 'MED' && /^\d{1,9}$/.test(cc.id)) links.push(`pmid:${cc.id}`);
  }
  const listed = (r.authorList?.author ?? []).map((a) => {
    const orcid = a.authorId?.type === 'ORCID' ? (a.authorId.value?.toUpperCase() ?? null) : null;
    return { name: a.fullName ?? '', family: a.lastName ?? familyOf(a.fullName ?? ''), orcid };
  });
  const authors = listed.length
    ? listed
    : (r.authorString ?? '')
        .replace(/\.$/, '')
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean)
        .map((name) => ({ name, family: familyOf(name), orcid: null }));
  const licence = (r.license ?? '').toLowerCase();
  return {
    source: 'europepmc',
    rank,
    keys,
    links,
    title,
    subtitle: null,
    abstract: null,
    authors: authors.filter((a) => a.name).slice(0, CANDIDATE_AUTHORS),
    moreAuthors: authors.length > CANDIDATE_AUTHORS,
    venue: r.journalTitle ?? r.journalInfo?.journal?.title ?? r.bookOrReportDetails?.publisher ?? null,
    year: yearIn(r.pubYear ?? r.firstPublicationDate, maxYear),
    date: r.firstPublicationDate ?? null,
    type: preprint ? 'preprint' : (r.pubType ?? null),
    kind: paratextTitle(title) ? 'other' : preprint ? 'preprint' : 'article',
    paratext: paratextTitle(title),
    citedBy: typeof r.citedByCount === 'number' ? r.citedByCount : null,
    isOpenAccess: /^cc[ -]|^cc0|public.?domain/.test(licence) || isOpenLicence(r.license),
    landingUrl: r.source && r.id ? `https://europepmc.org/article/${r.source}/${r.id}` : null,
    arxivCategory: null,
    retracted: false,
    publisher: r.bookOrReportDetails?.publisher ?? null,
  };
}

/**
 * Europe PMC search, page `page` (capped at 10). Europe PMC pages by cursor only, so this asks for `20 * page` rows and
 * keeps the last 20, which is why the page is capped.
 */
export async function europepmcSearch(q: EuropePmcQuery, signal?: AbortSignal): Promise<SourcePage> {
  const page = Math.min(Math.max(1, q.page), EUROPEPMC_PAGE_CAP);
  const url = new URL(BASE);
  url.searchParams.set('query', europepmcQuery(q));
  url.searchParams.set('resultType', q.type === 'preprint' ? 'core' : 'lite');
  url.searchParams.set('format', 'json');
  url.searchParams.set('synonym', 'true');
  url.searchParams.set('pageSize', String(PER_PAGE * page));
  if (q.sort === 'cited') url.searchParams.set('sort', 'CITED desc');
  if (q.sort === 'newest') url.searchParams.set('sort', 'P_PDATE_D desc');
  const rule = PACE.europepmc!;
  const res = await sourceJson<RawSearch>(url, {
    source: 'europepmc',
    timeoutMs: rule.timeoutMs,
    maxWaitMs: rule.fillMaxWaitMs,
    retries: 1,
    signal,
    classify: (status, body) => classifyEuropePmc(status, body),
  });
  const maxYear = new Date().getUTCFullYear();
  const all = res?.resultList?.result ?? [];
  const start = PER_PAGE * (page - 1);
  const candidates: Candidate[] = [];
  all.slice(start).forEach((r, i) => {
    const c = europepmcCandidate(r, start + i + 1, maxYear);
    if (c) candidates.push(c);
  });
  return { source: 'europepmc', total: res?.hitCount ?? null, candidates };
}
