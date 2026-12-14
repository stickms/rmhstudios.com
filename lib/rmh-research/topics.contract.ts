/**
 * Contract of "Papers on a topic" (PR3, F8), for signed-in members. Client-safe: types only. Kept apart from
 * `cosci.contract.ts` so the topics page alone loads it. The schema is in `cosci/schemas.ts`, the logic in
 * `cosci/topic.ts` and `scholar/topics.server.ts`, the handler in `api/research.topic.server.ts`.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { topicQuery } from './cosci/schemas';
import type { WorkSummary } from './scholar/types';

export interface TopicPickRef {
  kind: 'keyword' | 'topic';
  /** A topic id (`T10682`) or a keyword slug (`medieval-trade`). */
  id: string;
}

/** An OpenAlex keyword or topic offered for the member's words. */
export interface TopicMatch extends TopicPickRef {
  /** The name OpenAlex displays. */
  name: string;
  /** When the match came by the slug or a short hint rather than the name: the words that matched ("also called"). */
  alias: string | null;
  /** Papers OpenAlex tags with it. */
  works: number;
  /** Named with every one of the member's words (in its name, its slug or a short hint). */
  exact: boolean;
}

export interface TopicMatches {
  exact: TopicMatch[];
  /** The rest, at most five of each kind: offered as near, never as the member's. */
  nearest: TopicMatch[];
}

export interface TopicPick extends TopicPickRef {
  name: string;
  works: number;
}

export interface TopicRow {
  work: WorkSummary;
  /** In the member's library. */
  saved: boolean;
  /** How many of the member's saved papers it cites. */
  citesSaved: number;
}

export type TopicListStatus = 'ok' | 'shut' | 'lane-spent' | 'member-spent';

export interface TopicList {
  order: 'cited' | 'newest';
  page: number;
  /** Papers carrying every pick; null when OpenAlex was not asked. */
  total: number | null;
  rows: TopicRow[];
  /** Two or more picks leaving fewer than five papers: the pick to drop, offered, never dropped on its own. */
  narrow: { drop: TopicPick } | null;
  status: TopicListStatus;
  /** When a refusal lifts. */
  until: string | null;
}

export interface TopicResponse {
  /** The words as asked, normalised; null when only picks were given. */
  query: string | null;
  /** Free: OpenAlex's autocompletes, judged exact or near. Null when no words were given. */
  matches: TopicMatches | null;
  picks: TopicPick[];
  /** Picks OpenAlex does not hold. */
  missing: string[];
  /** The papers carrying every pick (1 credit, kept a day); null when nothing was picked. */
  list: TopicList | null;
}

/**
 * Words and picks to papers. `q` alone costs nothing; `pick` lists the papers OpenAlex tags with every pick, 25 a
 * page, pages 1 to 4. One of the two is required (400). `private, no-store`. 503 when OpenAlex answered nothing.
 */
export const topicApi = endpoint<{
  query: z.infer<typeof topicQuery>;
  res: TopicResponse;
}>()({ method: 'GET', path: '/api/research/topic' });
