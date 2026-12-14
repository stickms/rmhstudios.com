/**
 * A candidate is one index's answer for one paper, in one shape whatever the index: its identifiers as join keys, its
 * version links, and the metadata a row needs when OpenAlex does not know the paper. Pure and client-safe; the clients
 * (`../clients/*.server.ts`) build candidates, the merge (`merge.ts`) joins them.
 *
 * Rows built from a candidate are never `readable`: only OpenAlex location data, read under PR2's licence rule
 * (`REDISTRIBUTABLE_LICENCES`), can open a copy in the site's reader.
 */
import { cleanDoi } from '../ids';
import { arxivAbsUrl, type IndexId, type WorkKind } from '../sources';
import type { AuthorRef, WorkSummary } from '../types';

export interface CandidateAuthor {
  name: string;
  family: string | null;
  orcid: string | null;
}

export interface Candidate {
  source: IndexId | 'openalex-titles';
  /** 1-based in its list. */
  rank: number;
  /** 'doi:<lower>', 'pmid:<n>', 'pmcid:PMC<n>', 'arxiv:<id without vN>', 'W<n>'. */
  keys: string[];
  /** Keys of other versions (preprint-of, has-preprint, arxiv:doi, IsVersionOf). */
  links: string[];
  title: string;
  subtitle: string | null;
  /** PubMed (from the record page only), arXiv, DataCite single. Never Crossref's. */
  abstract: string | null;
  authors: CandidateAuthor[];
  /** True when the byline was cut. */
  moreAuthors: boolean;
  venue: string | null;
  year: number | null;
  date: string | null;
  /** The index's own type word, kept for citations (`cite.ts` reads it). */
  type: string | null;
  kind: WorkKind;
  paratext: boolean;
  citedBy: number | null;
  isOpenAccess: boolean;
  landingUrl: string | null;
  arxivCategory: string | null;
  retracted: boolean;
  publisher: string | null;
}

export interface SourcePage {
  source: IndexId | 'openalex-titles';
  /** The index's own count for the query, when it gives one. */
  total: number | null;
  candidates: Candidate[];
}

/** Authors kept on a candidate. */
export const CANDIDATE_AUTHORS = 8;

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ' };

/** Decode the few HTML entities titles carry. */
export function decodeEntities(s: string): string {
  return s
    .replace(/&#x([0-9a-f]+);/gi, (_, h: string) => String.fromCodePoint(parseInt(h, 16)))
    .replace(/&#(\d+);/g, (_, n: string) => String.fromCodePoint(Number(n)))
    .replace(/&([a-z]+);/gi, (m, name: string) => ENTITIES[name.toLowerCase()] ?? m);
}

/**
 * A title as a row shows it: tags stripped (Crossref's `<i>`, JATS), entities decoded, whitespace and no-break spaces
 * collapsed, and a trailing full stop dropped (PubMed and Europe PMC end titles with one). LaTeX stays as text.
 */
export function cleanTitle(raw: string): string {
  const text = decodeEntities(raw.replace(/<\/?[a-z][^>]*>/gi, ''))
    .replace(/[\s ]+/g, ' ')
    .trim();
  return /[^.]\.$/.test(text) ? text.slice(0, -1) : text;
}

/** A DOI in lower case with any `https://doi.org/` or `doi:` prefix removed, or null when it is not a DOI. */
export function normDoi(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const doi = cleanDoi(raw.trim());
  return /^10\.\d{4,9}\/\S+$/.test(doi) ? doi : null;
}

/**
 * A DOI as a URL path, every segment percent-encoded (`?`, `#`, `\` and `%` included), or null when it is not a DOI or
 * holds a `.` or `..` segment. A DOI goes into a path at Crossref, DataCite, OpenCitations and OpenAlex, and URL
 * parsing resolves dot segments, so a DOI like `10.1/x/../../works?search=…` must never reach one: it would ask a
 * different path on that host.
 */
export function doiPath(raw: string | null | undefined): string | null {
  const doi = normDoi(raw);
  if (!doi) return null;
  const segments = doi.split('/');
  if (segments.some((s) => s === '.' || s === '..')) return null;
  return segments.map(encodeURIComponent).join('/');
}

/** An arXiv id without its version suffix, lower case. */
export function normArxiv(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const id = raw
    .trim()
    .replace(/^https?:\/\/(www\.|export\.)?arxiv\.org\/abs\//i, '')
    .replace(/^arxiv:/i, '')
    .replace(/v\d+$/i, '')
    .toLowerCase();
  return /^(?:\d{4}\.\d{4,5}|[a-z-]+(?:\.[a-z]{2})?\/\d{7})$/.test(id) ? id : null;
}

/** Email addresses removed from affiliation strings and bylines. */
export function stripEmails(s: string): string {
  return s.replace(/\s*\S+@\S+\.\S+/g, '').trim();
}

const PARATEXT_TITLE = /^(correction to|corrigendum|erratum|errata|retraction|retracted:|expression of concern)/i;

/** True for a title that marks a correction, an erratum or a retraction notice rather than a paper. */
export function paratextTitle(title: string): boolean {
  return PARATEXT_TITLE.test(title.trim());
}

const PARATEXT_TYPES = new Set([
  'erratum',
  'correction',
  'editorial',
  'peer-review',
  'component',
  'grant',
  'retraction',
  'supplementary-materials',
  'paratext',
]);

function kindOf(t: string): { kind: WorkKind; paratext: boolean } {
  switch (t) {
    case 'journal-article':
    case 'proceedings-article':
    case 'article':
    case 'review':
    case 'letter':
      return { kind: 'article', paratext: false };
    case 'posted-content':
    case 'preprint':
      return { kind: 'preprint', paratext: false };
    case 'book':
    case 'book-chapter':
    case 'monograph':
    case 'edited-book':
    case 'reference-entry':
    case 'reference-book':
      return { kind: 'book', paratext: false };
    case 'dataset':
      return { kind: 'dataset', paratext: false };
    case 'software':
      return { kind: 'software', paratext: false };
    default:
      return { kind: 'other', paratext: PARATEXT_TYPES.has(t) };
  }
}

export function kindFromCrossref(t: string): { kind: WorkKind; paratext: boolean } {
  return kindOf(t.trim().toLowerCase());
}

export function kindFromOpenAlex(t: string | null): { kind: WorkKind; paratext: boolean } {
  return kindOf((t ?? '').trim().toLowerCase());
}

/** The first key with this prefix, without the prefix. */
export function keyValue(c: { keys: readonly string[] }, prefix: 'doi' | 'pmid' | 'pmcid' | 'arxiv'): string | null {
  const key = c.keys.find((k) => k.startsWith(`${prefix}:`));
  return key ? key.slice(prefix.length + 1) : null;
}

/** The candidate's OpenAlex work id, when it has one. */
export function workIdOf(c: { keys: readonly string[] }): string | null {
  return c.keys.find((k) => /^W\d+$/.test(k)) ?? null;
}

/** A site address the paper page can open: no whitespace, no `<>"`, 2 to 200 characters (`schemas.ts` `address`). */
function safeAddress(a: string): string {
  return a.length >= 2 && a.length <= 200 && !/[\s<>"]/.test(a) ? a : '';
}

/**
 * The address a row from this candidate links to: `W…` when it has one, the arXiv id for an arXiv record (old ids
 * with a slash have no address and link to arXiv), the PMID for a PubMed record, else the DOI. '' when none is safe.
 */
export function rowAddress(c: Candidate): string {
  const w = workIdOf(c);
  if (w) return w;
  const arxiv = keyValue(c, 'arxiv');
  const pmid = keyValue(c, 'pmid');
  const doi = keyValue(c, 'doi');
  if (c.source === 'arxiv') return arxiv && !arxiv.includes('/') ? safeAddress(`arxiv:${arxiv}`) : '';
  if ((c.source === 'pubmed' || c.source === 'europepmc') && pmid) return safeAddress(`pmid:${pmid}`);
  if (doi) return safeAddress(`doi:${doi}`);
  if (pmid) return safeAddress(`pmid:${pmid}`);
  if (arxiv && !arxiv.includes('/')) return safeAddress(`arxiv:${arxiv}`);
  return '';
}

function authorRef(a: CandidateAuthor): AuthorRef {
  return { id: null, name: a.name, orcid: a.orcid, institutions: [] };
}

/** A list row from a candidate alone, for a paper OpenAlex does not know (or has not been asked about yet). */
export function candidateToRow(c: Candidate): WorkSummary {
  const doi = keyValue(c, 'doi');
  const arxiv = keyValue(c, 'arxiv');
  const pmcid = keyValue(c, 'pmcid');
  const source: IndexId = c.source === 'openalex-titles' ? 'openalex' : c.source;
  const landing = c.landingUrl ?? (arxiv ? arxivAbsUrl(arxiv) : doi ? `https://doi.org/${doi}` : null);
  return {
    id: rowAddress(c),
    title: c.title,
    year: c.year,
    date: c.date,
    type: c.type,
    venue: c.venue,
    authors: c.authors.slice(0, CANDIDATE_AUTHORS).map(authorRef),
    moreAuthors: c.moreAuthors || c.authors.length > CANDIDATE_AUTHORS,
    citedBy: c.citedBy ?? 0,
    field: null,
    ids: { openalex: workIdOf(c), doi, pmid: keyValue(c, 'pmid'), pmcid: pmcid ? pmcid.toUpperCase() : null, arxiv },
    locations: { pdfUrl: null, landingUrl: landing, isOpenAccess: c.isOpenAccess, oaStatus: null, readable: false },
    source,
    kind: c.kind,
    retracted: c.retracted,
    ...(c.citedBy != null && source !== 'openalex' ? { citedBySource: source } : {}),
  };
}

/** Parse a year from a date string or number; a year after `maxYear` (Crossref's 2060 records) is no year. */
export function yearIn(value: string | number | null | undefined, maxYear: number): number | null {
  const m = /(\d{4})/.exec(String(value ?? ''));
  const y = m?.[1] ? Number(m[1]) : null;
  return y && y >= 1000 && y <= maxYear ? y : null;
}

/** The family name from "Given Family" or "Family, Given" or PubMed's "Family GI". */
export function familyOf(name: string): string | null {
  const n = name.trim();
  if (!n) return null;
  if (n.includes(',')) return n.split(',')[0]?.trim() || null;
  const parts = n.split(/\s+/);
  // PubMed writes "Doudna JA": the initials come last.
  if (parts.length > 1 && /^[A-Z]{1,3}$/.test(parts[parts.length - 1] ?? '')) return parts.slice(0, -1).join(' ');
  return parts[parts.length - 1] ?? null;
}

/** The bylines in OpenAlex autocomplete's hint ("A. One, B. Two, et al."). */
export function authorsFromHint(hint: string | null): { authors: CandidateAuthor[]; more: boolean } {
  if (!hint) return { authors: [], more: false };
  const more = /\bet al\.?$/i.test(hint.trim());
  const names = hint
    .replace(/,?\s*et al\.?$/i, '')
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean);
  return { authors: names.map((name) => ({ name, family: familyOf(name), orcid: null })), more };
}

/** True for a Creative Commons licence or public-domain mark URL. */
export function isOpenLicence(url: string | null | undefined): boolean {
  return !!url && /creativecommons\.org\/(licenses|publicdomain)\//i.test(url);
}

/** arXiv's category, mapped to an OpenAlex field where one fits. */
export function fieldOfArxivCategory(cat: string | null): number | null {
  if (!cat) return null;
  const c = cat.toLowerCase();
  if (c.startsWith('cs.')) return 17;
  if (c.startsWith('math.') || c.startsWith('stat.')) return 26;
  if (/^(physics\.|astro-ph|hep-|cond-mat|gr-qc$|quant-ph$|nucl-)/.test(c)) return 31;
  if (c.startsWith('econ.') || c.startsWith('q-fin.')) return 20;
  if (c.startsWith('eess.')) return 22;
  return null;
}

/** One hit of OpenAlex's free title autocomplete, as `titlesAutocomplete` returns it. */
export interface TitleHitLike {
  id: string;
  title: string;
  hint: string | null;
  citedBy: number;
  doi: string | null;
}

/**
 * A title-autocomplete hit as a candidate. The hit says nothing about the paper's type, so the kind is the type filter
 * the request sent OpenAlex (which applied it), or 'other' until enrichment brings the OpenAlex row.
 */
export function titleCandidate(hit: TitleHitLike, rank: number, kind: WorkKind): Candidate {
  const byline = authorsFromHint(hit.hint);
  const doi = normDoi(hit.doi);
  const title = cleanTitle(hit.title);
  return {
    source: 'openalex-titles',
    rank,
    keys: [hit.id, ...(doi ? [`doi:${doi}`] : [])],
    links: [],
    title,
    subtitle: null,
    abstract: null,
    authors: byline.authors,
    moreAuthors: byline.more,
    venue: null,
    year: null,
    date: null,
    type: null,
    kind,
    paratext: paratextTitle(title),
    citedBy: hit.citedBy,
    isOpenAccess: false,
    landingUrl: null,
    arxivCategory: null,
    retracted: false,
    publisher: null,
  };
}
