/**
 * "Find later papers" on a limitation the authors state, for a member in the reader. The most cited papers that cite
 * the open one are read once (1 credit) and kept for a week as word stems only: the abstract text itself is never
 * stored. The limitation sentences come from the member's browser, are matched in memory and are never stored, logged
 * or sent outward. There is no free path: when the gate is shut or the member's credits are spent, the status says
 * why. A refusal is never cached.
 */
import { cached } from '@/lib/cached.server';
import { abstractFromIndex } from '../scholar/openalex.server';
import { citerText, matchFollowups, type CiterText } from './followup';
import { oaPaid } from './openalex.server';
import { FOLLOWUP_CITERS, type FollowupsResponse } from '../cosci.contract';

const WEEK_MS = 7 * 86_400_000;
const OA = /^https?:\/\/openalex\.org\//i;

interface RawCiter {
  id?: string | null;
  display_name?: string | null;
  publication_year?: number | null;
  cited_by_count?: number | null;
  keywords?: { display_name?: string | null }[] | null;
  abstract_inverted_index?: Record<string, number[]> | null;
}

type CitersRead =
  | { ok: true; citers: CiterText[] }
  | { ok: false; reason: 'shut' | 'lane-spent' | 'member-spent'; until: string | null };

/** One citer reduced to what matching needs. Exported for the tests. */
export function toCiterText(raw: RawCiter): CiterText | null {
  const id = (raw.id ?? '').replace(OA, '');
  if (!/^W\d+$/.test(id)) return null;
  const keywords = (raw.keywords ?? []).flatMap((k) => (k.display_name ? [k.display_name] : []));
  return citerText(
    { id, title: raw.display_name ?? '', year: raw.publication_year ?? null, citedBy: raw.cited_by_count ?? 0 },
    keywords,
    abstractFromIndex(raw.abstract_inverted_index),
  );
}

async function citersText(id: string, who: { userId: string }): Promise<CitersRead> {
  return cached<CitersRead>(
    `rr:cs:citers-text:v1:${id}`,
    WEEK_MS,
    async () => {
      const res = await oaPaid<{ results?: RawCiter[] | null }>(
        '/works',
        {
          filter: `cites:${id},type:article|review|book-chapter|preprint`,
          sort: 'cited_by_count:desc',
          'per-page': FOLLOWUP_CITERS,
          select: 'id,display_name,publication_year,cited_by_count,primary_topic,keywords,abstract_inverted_index',
        },
        who,
      );
      if (!res.ok) return { ok: false, reason: res.reason, until: res.until };
      return { ok: true, citers: (res.value?.results ?? []).flatMap((r) => toCiterText(r) ?? []) };
    },
    { shouldCache: (v) => (v as CitersRead).ok },
  );
}

/** The matches for each sentence, in the order given. Throws `SourceError` when OpenAlex did not answer. */
export async function followups(id: string, sentences: readonly string[], who: { userId: string }): Promise<FollowupsResponse> {
  const readAt = new Date().toISOString();
  const read = await citersText(id, who);
  if (!read.ok) {
    return { among: null, matches: sentences.map(() => []), status: { openalex: read.reason, until: read.until }, readAt };
  }
  return {
    among: read.citers.length,
    matches: matchFollowups(sentences, read.citers),
    status: { openalex: 'ok', until: null },
    readAt,
  };
}
