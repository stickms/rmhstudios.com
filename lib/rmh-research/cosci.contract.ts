/**
 * Contracts of the co-scientist tools, which are for signed-in members. Client-safe: types only. The schemas are in
 * `cosci/schemas.ts`, the handlers in `api/research.work.neighbours.server.ts`, the logic in `cosci/`.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { FollowupMatch } from './cosci/followup';
import type { followupsBody, neighboursQuery } from './cosci/schemas';
import type { ExplainedRow, OrderRule, SourceStatus } from './cosci/signals';

export type { FollowupMatch } from './cosci/followup';
export type { ExplainedRow, OrderRule, Signal, SourceStatus } from './cosci/signals';

export type Strand = 'related' | 'cocited';

/** OpenAlex list calls (1 credit each) one member may spend a day on these tools. */
export const COSCI_MEMBER_CREDITS_PER_DAY = 30;
/** How many of the most cited citing papers "Cited together with it" reads. */
export const COCITED_CITERS = 100;
/** How many of the most cited citing papers "Find later papers" reads. */
export const FOLLOWUP_CITERS = 100;

export interface NeighboursResponse {
  seed: { id: string; label: string; refs: number; refsKnown: boolean; citedBy: number };
  strand: Strand;
  rows: ExplainedRow[];
  order: OrderRule;
  /** 'not-in-graph': OpenAlex does not hold the paper, and the panel hides. */
  reason: null | 'none' | 'too-few-citers' | 'not-in-graph';
  /** For `cocited`: how many citers' reference lists were read. */
  among: number | null;
  status: SourceStatus;
  /** ISO time OpenAlex was read. */
  readAt: string;
}

/**
 * Papers like this one, for a member: OpenAlex's related works checked against the paper (`related`), or the works
 * most often cited alongside it (`cocited`). `private, no-store`. 401 signed out, 503 when OpenAlex answered nothing.
 */
export const workNeighboursApi = endpoint<{
  query: z.infer<typeof neighboursQuery>;
  res: NeighboursResponse;
}>()({ method: 'GET', path: '/api/research/work/neighbours' });

export interface FollowupsResponse {
  /** How many citing papers were read; null when OpenAlex was not asked. */
  among: number | null;
  /** For each sentence, in the order sent: the citing papers that use its words, best first. */
  matches: FollowupMatch[][];
  status: { openalex: 'ok' | 'shut' | 'lane-spent' | 'member-spent'; until: string | null };
  /** ISO time of the answer. */
  readAt: string;
}

/**
 * Later papers that use a stated limitation's words, for a member in the reader: among the 100 most cited papers that
 * cite this one. The sentences are matched and dropped, never stored. `private, no-store`. 401 signed out, 503 when
 * OpenAlex did not answer.
 */
export const workFollowupsApi = endpoint<{
  body: z.infer<typeof followupsBody>;
  res: FollowupsResponse;
}>()({ method: 'POST', path: '/api/research/work/followups' });
