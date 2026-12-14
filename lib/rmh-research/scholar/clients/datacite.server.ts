/**
 * DataCite's REST API: the DOI records of datasets and software (Zenodo, Dryad, Figshare and the rest). Keyless, CC0
 * metadata. Asked when the reader filters for datasets or software. https://support.datacite.org/docs/api
 *
 * DataCite's plain relevance search matches any field and is noisy, so the query asks for every term in the title.
 * Descriptions are plain text under CC0 and are read for a single record only, cut to 1,500 characters.
 */
import { sourceJson } from '../net/http.server';
import { PACE } from '../net/pace.server';
import {
  CANDIDATE_AUTHORS,
  cleanTitle,
  doiPath,
  familyOf,
  isOpenLicence,
  normDoi,
  paratextTitle,
  yearIn,
  type Candidate,
  type SourcePage,
} from '../search/candidate';
import type { TypeFilter } from '../sources';
import type { WorkSort } from '../types';

const BASE = 'https://api.datacite.org/dois';
const LIST_FIELDS = 'doi,titles,creators,publicationYear,publisher,types,rightsList,citationCount,relatedIdentifiers,url';
const SINGLE_FIELDS = `${LIST_FIELDS},descriptions`;
const MAX_DESCRIPTION = 1500;

export interface DataciteQuery {
  terms: string[];
  page: number;
  size?: number | undefined;
  sort: WorkSort;
  type: TypeFilter;
  from: number | null;
  to: number | null;
}

interface RawAttributes {
  doi?: string;
  titles?: { title?: string; titleType?: string }[];
  creators?: { name?: string; givenName?: string; familyName?: string; nameIdentifiers?: { nameIdentifierScheme?: string; nameIdentifier?: string }[] }[];
  publicationYear?: number | string;
  publisher?: string | { name?: string };
  types?: { resourceTypeGeneral?: string; resourceType?: string };
  rightsList?: { rightsUri?: string; rightsIdentifier?: string }[];
  citationCount?: number;
  relatedIdentifiers?: { relationType?: string; relatedIdentifier?: string; relatedIdentifierType?: string }[];
  url?: string;
  descriptions?: { description?: string; descriptionType?: string }[];
}
interface RawList {
  data?: { id?: string; attributes?: RawAttributes }[];
  meta?: { total?: number };
}
interface RawOne {
  data?: { id?: string; attributes?: RawAttributes } | null;
}

/** Lucene's special characters, removed so a term cannot change DataCite's query syntax. */
function clean(term: string): string {
  return term.replace(/[+\-&|!(){}[\]^"~*?:\\/]/g, ' ').trim();
}

/** `titles.title:(t1 AND t2 …)`, with the year window. Exported for the tests. */
export function dataciteQueryString(q: Pick<DataciteQuery, 'terms' | 'from' | 'to'>): string {
  const terms = q.terms.map(clean).filter(Boolean);
  if (terms.length === 0) return '';
  const parts = [`titles.title:(${terms.join(' AND ')})`];
  if (q.from || q.to) parts.push(`publicationYear:[${q.from ?? 1000} TO ${q.to ?? 3000}]`);
  return parts.join(' AND ');
}

function openRights(a: RawAttributes): boolean {
  return (a.rightsList ?? []).some((r) => isOpenLicence(r.rightsUri) || /^cc(0|-by)/i.test(r.rightsIdentifier ?? ''));
}

/** One DataCite record as a candidate. Exported for the tests. */
export function dataciteCandidate(a: RawAttributes, rank: number, maxYear: number, withDescription = false): Candidate | null {
  const doi = normDoi(a.doi);
  const titleRow = a.titles?.find((t) => !t.titleType) ?? a.titles?.[0];
  const subtitle = a.titles?.find((t) => t.titleType === 'Subtitle')?.title ?? null;
  const title = cleanTitle(titleRow?.title ?? '');
  if (!doi || !title) return null;
  const general = (a.types?.resourceTypeGeneral ?? '').toLowerCase();
  const kind = general === 'software' ? 'software' : general === 'dataset' ? 'dataset' : general.includes('text') || general === 'journalarticle' ? 'article' : general === 'preprint' ? 'preprint' : 'other';
  const authors = (a.creators ?? []).map((c) => {
    const name = c.givenName && c.familyName ? `${c.givenName} ${c.familyName}` : (c.name ?? '');
    const orcidRaw = c.nameIdentifiers?.find((n) => n.nameIdentifierScheme === 'ORCID')?.nameIdentifier;
    const orcid = orcidRaw ? (/(\d{4}-\d{4}-\d{4}-\d{3}[\dX])/i.exec(orcidRaw)?.[1]?.toUpperCase() ?? null) : null;
    return { name: name.trim(), family: c.familyName ?? familyOf(name), orcid };
  });
  const links: string[] = [];
  for (const r of a.relatedIdentifiers ?? []) {
    if (r.relationType !== 'IsVersionOf' || r.relatedIdentifierType !== 'DOI') continue;
    const linked = normDoi(r.relatedIdentifier);
    if (linked && linked !== doi) links.push(`doi:${linked}`);
  }
  const publisher = typeof a.publisher === 'string' ? a.publisher : (a.publisher?.name ?? null);
  const description = withDescription
    ? (a.descriptions?.find((d) => d.descriptionType === 'Abstract') ?? a.descriptions?.[0])?.description?.replace(/<[^>]+>/g, '').trim() ?? null
    : null;
  return {
    source: 'datacite',
    rank,
    keys: [`doi:${doi}`],
    links,
    title,
    subtitle: subtitle ? cleanTitle(subtitle) : null,
    abstract: description ? (description.length > MAX_DESCRIPTION ? `${description.slice(0, MAX_DESCRIPTION - 1).trimEnd()}…` : description) : null,
    authors: authors.filter((x) => x.name).slice(0, CANDIDATE_AUTHORS),
    moreAuthors: authors.length > CANDIDATE_AUTHORS,
    venue: publisher,
    year: yearIn(a.publicationYear, maxYear),
    date: null,
    type: general || null,
    kind: paratextTitle(title) ? 'other' : kind,
    paratext: paratextTitle(title),
    citedBy: typeof a.citationCount === 'number' ? a.citationCount : null,
    isOpenAccess: openRights(a),
    landingUrl: `https://doi.org/${doi}`,
    arxivCategory: null,
    retracted: false,
    publisher,
  };
}

const rule = () => PACE.datacite!;

/** DataCite search, page `page` (25 rows by default), datasets or software or both. */
export async function dataciteSearch(q: DataciteQuery, signal?: AbortSignal): Promise<SourcePage> {
  const query = dataciteQueryString(q);
  if (!query) return { source: 'datacite', total: 0, candidates: [] };
  const size = q.size ?? 25;
  const url = new URL(BASE);
  url.searchParams.set('query', query);
  url.searchParams.set('resource-type-id', q.type === 'software' ? 'software' : q.type === 'dataset' ? 'dataset' : 'dataset,software');
  if (q.sort === 'cited') url.searchParams.set('sort', '-citation-count');
  if (q.sort === 'newest') url.searchParams.set('sort', '-published');
  url.searchParams.set('page[number]', String(q.page));
  url.searchParams.set('page[size]', String(size));
  url.searchParams.set('fields[dois]', LIST_FIELDS);
  const res = await sourceJson<RawList>(url, { source: 'datacite', timeoutMs: rule().timeoutMs, maxWaitMs: rule().fillMaxWaitMs, retries: 1, signal });
  const maxYear = new Date().getUTCFullYear();
  const start = (q.page - 1) * size;
  const candidates: Candidate[] = [];
  for (const row of res?.data ?? []) {
    const c = row.attributes ? dataciteCandidate(row.attributes, start + candidates.length + 1, maxYear) : null;
    if (c) candidates.push(c);
  }
  return { source: 'datacite', total: res?.meta?.total ?? null, candidates };
}

/** One DataCite record by DOI, with its description. Null when DataCite does not know the DOI. */
export async function dataciteWork(doi: string, signal?: AbortSignal): Promise<Candidate | null> {
  const path = doiPath(doi);
  if (!path) return null;
  const url = new URL(`${BASE}/${path}`);
  url.searchParams.set('fields[dois]', SINGLE_FIELDS);
  const res = await sourceJson<RawOne>(url, { source: 'datacite', timeoutMs: rule().timeoutMs, maxWaitMs: rule().fillMaxWaitMs, retries: 1, signal });
  const a = res?.data?.attributes;
  return a ? dataciteCandidate(a, 1, new Date().getUTCFullYear(), true) : null;
}
