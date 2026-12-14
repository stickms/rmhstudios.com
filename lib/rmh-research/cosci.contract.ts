/**
 * Contracts of the co-scientist tools, which are for signed-in members. Client-safe: types only. The schemas are in
 * `cosci/schemas.ts`, the handlers in `api/research.work.neighbours.server.ts`, the logic in `cosci/`.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { FollowupMatch } from './cosci/followup';
import type { connectionsQuery, followupsBody, neighboursQuery } from './cosci/schemas';
import type { WorkSummary } from './scholar/types';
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

/** A candidate from the library's connections: the saved papers behind it, by label, most recently touched first. */
export interface ConnectionRow {
  work: WorkSummary;
  label: string;
  /** How many saved papers point at it, and the labels of the first few. */
  n: number;
  seeds: string[];
}

/** Two saved papers sharing references. */
export interface ConnectionPair {
  a: { id: string; label: string; title: string };
  b: { id: string; label: string; title: string };
  shared: number;
  /** Shared over the union of both lists, 0 to 1. */
  jaccard: number;
}

export type MapEdgeKind = 'cites' | 'shared-refs' | 'related';

/** A paper on the library map: one of the member's (`mine`) or a candidate from the lists. */
export interface MapNode {
  id: string;
  label: string;
  title: string;
  year: number | null;
  mine: boolean;
  /** Index into `LibraryMap.groups`. */
  group: number;
}

/**
 * A link between two map nodes, by index. `cites`: a cites b. `shared-refs`: a and b share `n` references (3 or more).
 * `related`: OpenAlex lists b as related to a, which is one of the member's papers.
 */
export interface MapEdge {
  a: number;
  b: number;
  kind: MapEdgeKind;
  n: number;
}

/**
 * The library map (F7): the member's papers and the strongest candidates, grouped by OpenAlex subfield, with typed
 * links. Nodes come in group order, so a group's links are short and links between groups are long.
 */
export interface LibraryMap {
  nodes: MapNode[];
  edges: MapEdge[];
  /** A subfield's name, or null for papers OpenAlex gives no topic. */
  groups: { name: string | null; size: number }[];
  /** The share of links that are citations or shared references; below 0.2 the map leans on related lists. */
  citationShare: number;
  /** True when more links were found than the 400 drawn. */
  edgesCapped: boolean;
}

export interface ConnectionsResult {
  basis: {
    /** The tag the papers were read under, or null for the whole library. */
    tag: string | null;
    /** Saved papers OpenAlex addresses (W ids) under the scope, and how many of them were read. */
    seeds: number;
    read: number;
    /** Saved papers only PubMed knows, which OpenAlex cannot connect. */
    outside: number;
    /** True when the scope holds more than the 200 most recently touched. */
    capped: boolean;
  };
  /** 'need-two': fewer than two saved papers OpenAlex knows, and nothing was asked. */
  reason: null | 'need-two';
  /** Works several saved papers cite. */
  foundations: ConnectionRow[];
  /** Papers citing several saved papers; empty with `citingSkipped` set when OpenAlex was not asked. */
  citing: ConnectionRow[];
  citingSkipped: null | 'shut' | 'lane-spent' | 'member-spent';
  /** Works OpenAlex lists as related to several saved papers. */
  related: ConnectionRow[];
  pairs: ConnectionPair[];
  /** Null when nothing was read. */
  map: LibraryMap | null;
  status: SourceStatus;
  /** ISO time the connections were worked out. */
  foundAt: string;
}

export interface ConnectionsResponse {
  /** Null from a peek when nothing is kept for this set of papers. */
  result: ConnectionsResult | null;
}

/**
 * How the member's saved papers connect, worked out on request. `peek=1` answers only what is kept (a day) for this
 * exact set of papers and asks nothing. `private, no-store`. 503 when OpenAlex answered nothing.
 */
export const libraryConnectionsApi = endpoint<{
  query: z.infer<typeof connectionsQuery>;
  res: ConnectionsResponse;
}>()({ method: 'GET', path: '/api/research/library/connections' });
