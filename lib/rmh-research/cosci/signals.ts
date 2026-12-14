/**
 * What the co-scientist tools say about a row, and the state of the sources behind it. Client-safe.
 *
 * A row never carries a score. It carries signals, each with the numbers behind it, and every list sorts by a stated
 * rule (`OrderRule`) that the page prints in one line.
 */
import type { WorkSummary } from '../scholar/types';

export type Signal =
  /** In the seed's OpenAlex `related_works`. */
  | { kind: 'related' }
  /** References in common with the seed: `n` of the seed's `of`. */
  | { kind: 'shared-refs'; n: number; of: number }
  | { kind: 'cites-seed' }
  | { kind: 'cited-by-seed' }
  /** Cited alongside the seed by `n` of the `among` most cited papers that cite it. */
  | { kind: 'cocited'; n: number; among: number }
  | { kind: 'same-topic'; topic: string }
  | { kind: 'other-field'; field: string }
  | { kind: 'retracted' };

export interface ExplainedRow {
  work: WorkSummary;
  /** "Taheri 2004": first author's family name and year, with a letter when two rows share it. */
  label: string;
  signals: Signal[];
  /** In the member's library. Added per request, never cached. */
  saved: boolean;
}

export type OrderRule = 'shared-refs' | 'cocited';

export type OpenAlexStatus = 'ok' | 'partial' | 'shut' | 'lane-spent' | 'member-spent' | 'down' | 'not-asked';

export interface SourceStatus {
  openalex: OpenAlexStatus;
  /** ISO time a refusal lifts (the next 00:00 UTC for the day's limits). */
  until: string | null;
  /** Ids the tool needed. */
  asked: number;
  /** Ids it got. */
  resolved: number;
}

/** A refusal the member can wait out: the reason is shown with its reset time. */
export function isRefusal(s: OpenAlexStatus): s is 'shut' | 'lane-spent' | 'member-spent' {
  return s === 'shut' || s === 'lane-spent' || s === 'member-spent';
}
