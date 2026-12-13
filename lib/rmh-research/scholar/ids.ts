/**
 * Recognise what a reader typed into the one search field: a DOI, a PubMed or
 * PMC id, an arXiv id, an OpenAlex work or author id, an ORCID, or words.
 * Each identifier opens its record directly; words are searched.
 *
 * Client-safe and pure, so the field can say what it will do before the
 * request is sent.
 */
import type { QueryIntent } from './types';

const DOI_RE = /\b(10\.\d{4,9}\/[^\s"<>]+)/i;
const ORCID_RE = /\b(\d{4}-\d{4}-\d{4}-\d{3}[\dX])\b/i;
const ARXIV_NEW_RE = /^(?:arxiv:\s*)?(\d{4}\.\d{4,5})(v\d+)?$/i;
const ARXIV_OLD_RE = /^(?:arxiv:\s*)?([a-z-]+(?:\.[a-z]{2})?\/\d{7})(v\d+)?$/i;
const PMID_RE = /^(?:pmid:?\s*)(\d{1,9})$/i;
const PMCID_RE = /^(?:pmcid:?\s*)?(pmc\d{3,9})$/i;
const W_RE = /^(?:https?:\/\/openalex\.org\/)?(w\d{2,12})$/i;
const A_RE = /^(?:https?:\/\/openalex\.org\/)?(a\d{2,12})$/i;

/** Trim trailing punctuation a DOI copied out of running text tends to carry. */
export function cleanDoi(raw: string): string {
  return raw
    .replace(/^https?:\/\/(dx\.)?doi\.org\//i, '')
    .replace(/^doi:\s*/i, '')
    .replace(/[.,;)\]]+$/, '')
    .toLowerCase();
}

export function parseQuery(input: string): QueryIntent {
  const q = input.trim();
  if (!q) return { kind: 'text', value: '' };
  const pmid = PMID_RE.exec(q);
  if (pmid?.[1]) return { kind: 'pmid', value: pmid[1] };
  const pmc = PMCID_RE.exec(q);
  if (pmc?.[1]) return { kind: 'pmcid', value: pmc[1].toUpperCase() };
  const w = W_RE.exec(q);
  if (w?.[1]) return { kind: 'openalex-work', value: w[1].toUpperCase() };
  const a = A_RE.exec(q);
  if (a?.[1]) return { kind: 'openalex-author', value: a[1].toUpperCase() };
  const arxiv = ARXIV_NEW_RE.exec(q) ?? ARXIV_OLD_RE.exec(q);
  if (arxiv?.[1]) return { kind: 'arxiv', value: arxiv[1].toLowerCase() };
  const arxivUrl = /arxiv\.org\/(?:abs|pdf)\/([^\s?#]+?)(?:v\d+)?(?:\.pdf)?$/i.exec(q);
  if (arxivUrl?.[1]) return { kind: 'arxiv', value: arxivUrl[1].toLowerCase() };
  // A DOI only when the input is essentially the DOI (or its URL), not words around one.
  const doi = DOI_RE.exec(q);
  if (doi?.[1] && q.replace(doi[1], '').replace(/https?:\/\/(dx\.)?doi\.org\/|doi:/gi, '').trim().length < 3) {
    return { kind: 'doi', value: cleanDoi(doi[1]) };
  }
  const orcid = ORCID_RE.exec(q);
  if (orcid?.[1] && q.replace(orcid[1], '').replace(/https?:\/\/orcid\.org\//i, '').trim().length < 3) {
    return { kind: 'orcid', value: orcid[1].toUpperCase() };
  }
  // A bare number is most often a PubMed id.
  if (/^\d{5,9}$/.test(q)) return { kind: 'pmid', value: q };
  return { kind: 'text', value: q.slice(0, 300) };
}

/** OpenAlex's short id from any of its URL forms: `https://openalex.org/W123` → `W123`. */
export function shortId(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const m = /([WAISCFTP]\d+)\s*$/i.exec(raw);
  return m?.[1] ? m[1].toUpperCase() : null;
}

/** Whether `id` is an address the work page can open: an OpenAlex work id, `doi:…`, `pmid:…` or `arxiv:…`. */
export function isWorkAddress(id: string): boolean {
  return /^W\d{2,12}$/i.test(id) || /^(doi|pmid|arxiv|pmcid):.+/i.test(id);
}

export function isAuthorAddress(id: string): boolean {
  return /^A\d{2,12}$/i.test(id) || /^orcid:\d{4}-\d{4}-\d{4}-\d{3}[\dX]$/i.test(id);
}

/** The work-page address for a recognised identifier, or null for words. */
export function workAddressFor(intent: QueryIntent): string | null {
  switch (intent.kind) {
    case 'openalex-work':
      return intent.value;
    case 'doi':
      return `doi:${intent.value}`;
    case 'pmid':
      return `pmid:${intent.value}`;
    case 'pmcid':
      return `pmcid:${intent.value}`;
    case 'arxiv':
      return `arxiv:${intent.value}`;
    default:
      return null;
  }
}

export function authorAddressFor(intent: QueryIntent): string | null {
  if (intent.kind === 'openalex-author') return intent.value;
  if (intent.kind === 'orcid') return `orcid:${intent.value}`;
  return null;
}
