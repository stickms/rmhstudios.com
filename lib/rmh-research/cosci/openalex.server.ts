/**
 * The co-scientist tools' only door to OpenAlex. Two kinds of call go through it:
 *
 * - `oaFree`: single records and autocompletes, which cost no credit. They run in the gate's `free` lane.
 * - `oaPaid`: list and filter calls (1 credit each), made for one signed-in member. The order is fixed: the member's
 *   own day count first (at most `COSCI_MEMBER_CREDITS_PER_DAY`), then the gate's `cosci` lane, then the request.
 * - `oaJobStart` and `oaJob`: a background run (the weekly watches) asks once whether it may spend about its estimate
 *   in the gate's `job` lane, then makes its list calls there. No member's allowance is touched.
 *   A refusal at either step comes back as a value with the time it lifts; any other failure throws `SourceError`.
 *
 * Only W ids, topic ids and keyword slugs go into an OpenAlex URL from here, each checked before the call. A
 * member's question, notes or limitation text never leave the server.
 */
import { lruL1 } from '@/lib/cached.server';
import { COSCI_MEMBER_CREDITS_PER_DAY } from '../cosci.contract';
import { redisIncrBy } from '@/lib/redis.server';
import { admit, admitJobStart, dayKey, nextMidnightUtc } from '../scholar/net/budget-policy';
import { budgetSnapshot } from '../scholar/net/budget.server';
import { SourceError } from '../scholar/net/http.server';
import { oaGet, type OaKind } from '../scholar/openalex.server';

export { COSCI_MEMBER_CREDITS_PER_DAY } from '../cosci.contract';

export type SpendRefusal = 'shut' | 'lane-spent' | 'member-spent';
export type Paid<T> = { ok: true; value: T | null } | { ok: false; reason: SpendRefusal; until: string };

export const W_ID = /^W\d{2,12}$/;
export { KEYWORD_SLUG, TOPIC_ID } from './topic';

export function isWorkId(id: string): boolean {
  return W_ID.test(id);
}

const MEMBER_TTL_MS = 26 * 3_600_000;

/**
 * Without Redis, each process counts its own members' credits. Per process on purpose: the count only has to stop
 * one member spending the shared lane, and with Redis off there is no shared place to keep it. A member who lands on
 * two processes gets two allowances, and the lane cap still holds for all of them.
 */
const localCounts = lruL1('rr-cosci-member', { maxEntries: 5000 });

function memberKey(userId: string, now: number): string {
  return `rr:cs:m:${dayKey(now)}:${userId}`;
}

/** Add `by` to the member's count today and return the new total. */
async function bumpMember(userId: string, by: number, now: number): Promise<number> {
  const key = memberKey(userId, now);
  const shared = await redisIncrBy(key, by, MEMBER_TTL_MS);
  if (shared != null) return shared;
  const next = Math.max(0, (localCounts.get<number>(key) ?? 0) + by);
  localCounts.set(key, next, MEMBER_TTL_MS);
  return next;
}

/** A single record or an autocomplete: no credit, no member count. Null on 404; throws `SourceError` otherwise. */
export function oaFree<T>(
  path: string,
  params: Record<string, string | number | undefined>,
  kind: Extract<OaKind, 'single' | 'autocomplete'> = 'single',
): Promise<T | null> {
  return oaGet<T>(path, params, { lane: 'free', kind });
}

function refusalOf(err: SourceError): SpendRefusal {
  // The gate names its reason in the message: a full lane is 'cap', a low day is 'floor', a refused day is 'out'.
  return /\(cap\)/.test(err.message) ? 'lane-spent' : 'shut';
}

function untilIso(ms: number | null, now: number): string {
  return new Date(ms ?? nextMidnightUtc(now)).toISOString();
}

/** A 1-credit list or filter call for one member. See the module comment for the order of checks. */
export async function oaPaid<T>(
  path: string,
  params: Record<string, string | number | undefined>,
  who: { userId: string },
): Promise<Paid<T>> {
  const now = Date.now();
  const price = 1;
  if ((await bumpMember(who.userId, price, now)) > COSCI_MEMBER_CREDITS_PER_DAY) {
    await bumpMember(who.userId, -price, now);
    return { ok: false, reason: 'member-spent', until: untilIso(null, now) };
  }
  // Ask the gate first, so a closed lane is a plain refusal and never a request.
  const gate = admit(await budgetSnapshot(), 'cosci', price, now);
  if (!gate.ok) {
    await bumpMember(who.userId, -price, now);
    return { ok: false, reason: gate.reason === 'cap' ? 'lane-spent' : 'shut', until: untilIso(gate.until, now) };
  }
  try {
    return { ok: true, value: await oaGet<T>(path, params, { lane: 'cosci', kind: 'list' }) };
  } catch (err) {
    await bumpMember(who.userId, -price, now);
    if (err instanceof SourceError && err.kind === 'budget') {
      return { ok: false, reason: refusalOf(err), until: untilIso(err.until, now) };
    }
    throw err;
  }
}

/** Whether a background run of about `estimate` list calls may start now, in the `job` lane. */
export async function oaJobStart(estimate: number): Promise<{ ok: true } | { ok: false; until: string }> {
  const now = Date.now();
  const gate = admitJobStart(await budgetSnapshot(), estimate, now);
  return gate.ok ? { ok: true } : { ok: false, until: untilIso(gate.until, now) };
}

/** A 1-credit list call for a background run, in the `job` lane. Throws `SourceError` (kind `budget` when the lane closes). */
export function oaJob<T>(path: string, params: Record<string, string | number | undefined>): Promise<T | null> {
  return oaGet<T>(path, params, { lane: 'job', kind: 'list' });
}
