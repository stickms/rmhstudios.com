/**
 * Joining the indexes' answers: candidates that are the same paper (or versions of one paper) become one cluster,
 * and each cluster becomes one row. Pure.
 *
 * Two candidates join when they share an identifier (a DOI in lower case, an arXiv id without its version, a PMID, a
 * PMC id, an OpenAlex W id, which enrichment adds), when one names the other as a version (Crossref's preprint
 * relations, Europe PMC's "Preprint of", arXiv's DOI field, DataCite's IsVersionOf), or when their titles, first
 * authors and years agree closely and the join cannot merge two different published papers.
 */
import { stem, words } from './query';
import { candidateToRow, keyValue, rowAddress, workIdOf, type Candidate } from './candidate';
import type { IndexId, WorkSource } from '../sources';
import type { FoundIn, WorkSummary, WorkVersion } from '../types';

export interface Cluster {
  members: Candidate[];
  /** The OpenAlex row of the cluster's primary record, when OpenAlex knows it. */
  row: WorkSummary | null;
  /** Every OpenAlex row found for a member (several when a preprint and its article are both in OpenAlex). */
  rows: WorkSummary[];
  keys: Set<string>;
}

/** The join keys an OpenAlex row brings: its W id and its identifiers. */
export function rowKeys(row: WorkSummary): string[] {
  const keys: string[] = [];
  if (row.ids.openalex) keys.push(row.ids.openalex);
  if (row.ids.doi) keys.push(`doi:${row.ids.doi.toLowerCase()}`);
  if (row.ids.pmid) keys.push(`pmid:${row.ids.pmid}`);
  if (row.ids.pmcid) keys.push(`pmcid:${row.ids.pmcid.toUpperCase()}`);
  if (row.ids.arxiv) keys.push(`arxiv:${row.ids.arxiv.toLowerCase().replace(/v\d+$/, '')}`);
  return keys;
}

/** The OpenAlex rows enrichment found for a candidate (`rows` is keyed by candidate key: 'doi:…', 'pmid:…', 'W…'). */
function rowsOf(c: Candidate, rows: Map<string, WorkSummary>): WorkSummary[] {
  const out: WorkSummary[] = [];
  for (const k of c.keys) {
    const row = rows.get(k);
    if (row && !out.some((r) => r.id === row.id)) out.push(row);
  }
  return out;
}

/** A title folded for comparison: case, accents, punctuation and LaTeX markup gone. */
export function titleSignature(title: string): string {
  return words(title.replace(/\\[a-z]+\{([^}]*)\}/gi, '$1').replace(/[$^_{}\\]/g, ' ')).join(' ');
}

const folded = (s: string | null | undefined) => (s ? words(s).join(' ') : '');

function hasDoi(c: Candidate): boolean {
  return c.keys.some((k) => k.startsWith('doi:') && !k.startsWith('doi:10.48550/'));
}

function titlesJoin(a: Candidate, b: Candidate): boolean {
  if (a.year == null || b.year == null || Math.abs(a.year - b.year) > 1) return false;
  if (!hasDoi(a) || !hasDoi(b)) return true;
  if (a.kind === 'preprint' || b.kind === 'preprint') return true;
  const data = (c: Candidate) => c.kind === 'dataset' || c.kind === 'software';
  return data(a) && data(b) && !!a.publisher && folded(a.publisher) === folded(b.publisher);
}

/** Cluster candidates (union-find over keys, version links and title signatures). */
export function cluster(cands: readonly Candidate[], rows: Map<string, WorkSummary>): Cluster[] {
  const parent = cands.map((_, i) => i);
  const find = (i: number): number => {
    while (parent[i] !== i) {
      parent[i] = parent[parent[i]!]!;
      i = parent[i]!;
    }
    return i;
  };
  const union = (a: number, b: number) => {
    const ra = find(a);
    const rb = find(b);
    if (ra !== rb) parent[Math.max(ra, rb)] = Math.min(ra, rb);
  };

  const keysOf = cands.map((c) => {
    const set = new Set(c.keys);
    for (const row of rowsOf(c, rows)) for (const k of rowKeys(row)) set.add(k);
    return set;
  });
  const owner = new Map<string, number>();
  keysOf.forEach((set, i) => {
    for (const k of set) {
      const j = owner.get(k);
      if (j == null) owner.set(k, i);
      else union(i, j);
    }
  });
  cands.forEach((c, i) => {
    for (const link of c.links) {
      const j = owner.get(link);
      if (j != null) union(i, j);
    }
  });
  const bySignature = new Map<string, number[]>();
  cands.forEach((c, i) => {
    const sig = titleSignature(c.title);
    const family = folded(c.authors[0]?.family);
    if (sig.length < 30 || !family) return;
    const key = `${sig}|${family}`;
    const list = bySignature.get(key) ?? [];
    for (const j of list) if (titlesJoin(c, cands[j]!)) union(i, j);
    list.push(i);
    bySignature.set(key, list);
  });

  const groups = new Map<number, number[]>();
  cands.forEach((_, i) => {
    const r = find(i);
    groups.set(r, [...(groups.get(r) ?? []), i]);
  });
  return [...groups.values()].map((idx) => {
    const members = idx.map((i) => cands[i]!);
    const keys = new Set<string>();
    for (const i of idx) for (const k of keysOf[i]!) keys.add(k);
    const found: WorkSummary[] = [];
    for (const m of members) for (const row of rowsOf(m, rows)) if (!found.some((r) => r.id === row.id)) found.push(row);
    return { members, rows: found, row: primaryRow(found), keys };
  });
}

/** With several OpenAlex rows, the published one, then the most cited. */
function primaryRow(rows: readonly WorkSummary[]): WorkSummary | null {
  if (rows.length === 0) return null;
  return [...rows].sort((a, b) => {
    const pa = a.kind === 'preprint' ? 1 : 0;
    const pb = b.kind === 'preprint' ? 1 : 0;
    return pa - pb || b.citedBy - a.citedBy;
  })[0]!;
}

const SOURCE_ORDER: (IndexId | 'openalex-titles')[] = ['openalex-titles', 'openalex', 'crossref', 'pubmed', 'europepmc', 'datacite', 'arxiv'];

/** Without OpenAlex: published over preprint, then Crossref, PubMed, Europe PMC, DataCite and arXiv. */
function primaryMember(members: readonly Candidate[]): Candidate {
  return [...members].sort((a, b) => {
    const pa = a.kind === 'preprint' ? 1 : 0;
    const pb = b.kind === 'preprint' ? 1 : 0;
    return pa - pb || SOURCE_ORDER.indexOf(a.source) - SOURCE_ORDER.indexOf(b.source) || a.rank - b.rank;
  })[0]!;
}

const asSource = (s: Candidate['source']): IndexId => (s === 'openalex-titles' ? 'openalex' : s);

/** Each index that returned the cluster, with its best rank. */
export function foundOf(c: Cluster): FoundIn[] {
  const best = new Map<IndexId, number>();
  for (const m of c.members) {
    const s = asSource(m.source);
    best.set(s, Math.min(best.get(s) ?? Infinity, m.rank));
  }
  return [...best.entries()].map(([source, rank]) => ({ source, rank })).sort((a, b) => a.rank - b.rank);
}

function sameWork(m: Candidate, primary: WorkSummary): boolean {
  const doi = primary.ids.doi?.toLowerCase();
  const w = primary.ids.openalex;
  return m.keys.some((k) => (doi && k === `doi:${doi}`) || (w && k === w) || (primary.ids.pmid && k === `pmid:${primary.ids.pmid}`));
}

/** The cluster as one row, with `found`, `versions` and `citedBySource` set. */
export function pickPrimary(c: Cluster, rows?: Map<string, WorkSummary>): WorkSummary {
  const primaryCandidate = c.row ? null : primaryMember(c.members);
  const base: WorkSummary = c.row ? { ...c.row } : candidateToRow(primaryCandidate!);
  const ids = { ...base.ids };
  for (const m of c.members) {
    ids.doi ??= keyValue(m, 'doi')?.startsWith('10.48550/') ? null : keyValue(m, 'doi');
    ids.pmid ??= keyValue(m, 'pmid');
    ids.pmcid ??= keyValue(m, 'pmcid')?.toUpperCase() ?? null;
    ids.arxiv ??= keyValue(m, 'arxiv');
  }
  base.ids = ids;

  const versions: WorkVersion[] = [];
  const seen = new Set<string>();
  const addVersion = (v: WorkVersion) => {
    const key = v.doi ?? v.id ?? v.url ?? '';
    if (!key || seen.has(key)) return;
    seen.add(key);
    versions.push(v);
  };
  for (const row of c.rows) {
    if (row.id === base.id) continue;
    addVersion({ id: row.id, kind: row.kind === 'preprint' ? 'preprint' : 'published', source: 'openalex', venue: row.venue, year: row.year, doi: row.ids.doi, url: row.locations.landingUrl });
  }
  for (const m of c.members) {
    if (m === primaryCandidate || sameWork(m, base)) continue;
    const mRow = rows ? rowsOf(m, rows)[0] : undefined;
    if (mRow && (mRow.id === base.id || c.rows.some((r) => r.id === mRow.id))) continue;
    const doi = keyValue(m, 'doi');
    addVersion({
      id: workIdOf(m) ?? rowAddress(m),
      kind: m.kind === 'preprint' ? 'preprint' : 'published',
      source: asSource(m.source) as WorkSource,
      venue: m.venue,
      year: m.year,
      doi: doi?.startsWith('10.48550/') ? null : doi,
      url: m.landingUrl,
    });
  }

  let citedBy = base.citedBy;
  let citedBySource: WorkSummary['citedBySource'] = c.row ? undefined : base.citedBySource;
  if (!c.row) {
    for (const m of c.members) {
      if (m.citedBy != null && m.citedBy > citedBy) {
        citedBy = m.citedBy;
        citedBySource = asSource(m.source);
      }
    }
  }
  const retracted = (base.retracted ?? false) || c.members.some((m) => m.retracted);
  const out: WorkSummary = { ...base, citedBy, retracted, found: foundOf(c) };
  if (citedBySource && citedBySource !== 'openalex') out.citedBySource = citedBySource;
  else delete out.citedBySource;
  if (versions.length) out.versions = versions.slice(0, 8);
  return out;
}

/** Stemmed word set of a text, for matching. */
export function stems(text: string | null | undefined): Set<string> {
  return new Set(words(text ?? '').map(stem));
}
