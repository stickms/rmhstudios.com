/**
 * Record checks: the notices Crossref holds about a paper (retractions, expressions of concern, corrections), most of
 * them recorded by Retraction Watch and the rest deposited by publishers. Pure and client-safe; the read is in
 * `notices.server.ts`.
 *
 * A notice is record data: its kind, date and link are the source's, and the source is always named. An empty list
 * means only that Crossref holds no notice, which is never shortened to "not retracted".
 */

export type NoticeKind =
  | 'retraction'
  | 'partial-retraction'
  | 'withdrawal'
  | 'removal'
  | 'expression-of-concern'
  | 'correction'
  | 'erratum'
  | 'addendum'
  | 'reinstatement'
  | 'new-version'
  | 'other';

/** Who recorded the notice: Retraction Watch's database (carried by Crossref) or the publisher's own deposit. */
export type NoticeSource = 'retraction-watch' | 'publisher';

/** The banner a paper's notices call for, most severe first. */
export type NoticeGroup = 'withdrawn' | 'concern' | 'corrected' | 'other';

export interface Notice {
  kind: NoticeKind;
  /** Crossref's own label for the notice, kept for `other`. */
  label: string;
  /** The DOI of the notice itself (or, in `noticeFor`, of the paper it is about), lower case. */
  doi: string | null;
  /** ISO date (YYYY-MM-DD, or shorter when Crossref gives only a year or month). */
  date: string | null;
  source: NoticeSource;
}

export interface NoticesResponse {
  /** The DOI asked about, lower case. */
  doi: string;
  /** False when Crossref does not hold the DOI (it may be registered at DataCite or elsewhere). */
  inCrossref: boolean;
  /** Notices about this paper, oldest first. */
  notices: Notice[];
  /** When this record is itself a notice: the papers it is a notice for. */
  noticeFor: Notice[];
  /** ISO time Crossref was read. */
  readAt: string;
}

const KINDS: Record<string, NoticeKind> = {
  retraction: 'retraction',
  partial_retraction: 'partial-retraction',
  withdrawal: 'withdrawal',
  removal: 'removal',
  expression_of_concern: 'expression-of-concern',
  correction: 'correction',
  corrigendum: 'correction',
  clarification: 'correction',
  erratum: 'erratum',
  addendum: 'addendum',
  reinstatement: 'reinstatement',
  new_version: 'new-version',
};

/** Crossref's update `type` as a notice kind; anything unknown is `other` (its label is kept beside it). */
export function noticeKind(type: string | null | undefined): NoticeKind {
  const key = (type ?? '').trim().toLowerCase().replace(/[\s-]+/g, '_');
  return KINDS[key] ?? 'other';
}

export function groupOf(kind: NoticeKind): NoticeGroup {
  switch (kind) {
    case 'retraction':
    case 'partial-retraction':
    case 'withdrawal':
    case 'removal':
      return 'withdrawn';
    case 'expression-of-concern':
      return 'concern';
    case 'correction':
    case 'erratum':
    case 'addendum':
      return 'corrected';
    default:
      return 'other';
  }
}

const RANK: Record<NoticeGroup, number> = { withdrawn: 0, concern: 1, corrected: 2, other: 3 };

/**
 * The banner for a paper's notices: the most severe group present, or null for none. A withdrawal followed by a
 * later reinstatement no longer calls for the withdrawn banner (both stay in the list).
 */
export function bannerGroup(notices: readonly Notice[]): Exclude<NoticeGroup, 'other'> | null {
  const reinstated = notices
    .filter((n) => n.kind === 'reinstatement' && n.date)
    .map((n) => n.date!)
    .sort()
    .at(-1);
  let best: NoticeGroup | null = null;
  for (const n of notices) {
    let g = groupOf(n.kind);
    if (g === 'withdrawn' && reinstated && n.date && n.date < reinstated) g = 'other';
    if (best === null || RANK[g] < RANK[best]) best = g;
  }
  return best === 'other' ? null : best;
}

interface RawUpdate {
  DOI?: string | null;
  type?: string | null;
  label?: string | null;
  source?: string | null;
  updated?: { 'date-parts'?: (number | null)[][] | null } | null;
}

/** The subset of a Crossref work record this module reads. */
export interface RawNoticeRecord {
  DOI?: string | null;
  'updated-by'?: RawUpdate[] | null;
  'update-to'?: RawUpdate[] | null;
}

function isoOf(parts: (number | null)[] | undefined): string | null {
  if (!parts || typeof parts[0] !== 'number') return null;
  const [y, m, d] = parts;
  const pad = (n: number) => String(n).padStart(2, '0');
  if (typeof m !== 'number') return String(y);
  if (typeof d !== 'number') return `${y}-${pad(m)}`;
  return `${y}-${pad(m)}-${pad(d)}`;
}

function toNotice(u: RawUpdate): Notice {
  const kind = noticeKind(u.type);
  return {
    kind,
    label: (u.label ?? u.type ?? '').trim().slice(0, 80),
    doi: u.DOI ? u.DOI.trim().toLowerCase() : null,
    date: isoOf(u.updated?.['date-parts']?.[0]),
    source: u.source === 'retraction-watch' ? 'retraction-watch' : 'publisher',
  };
}

const byDate = (a: Notice, b: Notice) => (a.date ?? '').localeCompare(b.date ?? '') || RANK[groupOf(a.kind)] - RANK[groupOf(b.kind)];

/** Fold duplicates: the same notice can be listed by both Retraction Watch and the publisher. */
function dedupe(list: Notice[]): Notice[] {
  const seen = new Map<string, Notice>();
  for (const n of list) {
    const key = `${n.kind}|${n.doi ?? ''}|${n.date ?? ''}`;
    const had = seen.get(key);
    // Retraction Watch's record is kept when both list it: it is the curated one.
    if (!had || (had.source === 'publisher' && n.source === 'retraction-watch')) seen.set(key, n);
  }
  return [...seen.values()];
}

/** A Crossref work record's notices, both ways. */
export function noticesFromRecord(raw: RawNoticeRecord, doi: string, readAt: string): NoticesResponse {
  return {
    doi: doi.toLowerCase(),
    inCrossref: true,
    notices: dedupe((raw['updated-by'] ?? []).map(toNotice)).sort(byDate).slice(0, 40),
    noticeFor: dedupe((raw['update-to'] ?? []).map(toNotice)).sort(byDate).slice(0, 20),
    readAt,
  };
}

/** The answer for a DOI Crossref does not hold. */
export function notInCrossref(doi: string, readAt: string): NoticesResponse {
  return { doi: doi.toLowerCase(), inCrossref: false, notices: [], noticeFor: [], readAt };
}

/** True when OpenAlex's retracted flag has no retraction-group notice in Crossref to back it. */
export function flagWithoutNotice(retracted: boolean, notices: readonly Notice[]): boolean {
  return retracted && !notices.some((n) => groupOf(n.kind) === 'withdrawn');
}
