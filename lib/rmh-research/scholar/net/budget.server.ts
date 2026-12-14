/**
 * The OpenAlex credit gate's accounting on the Redis state plane (the rules are in `budget-policy.ts`).
 *
 * Every OpenAlex call asks `reserveOpenAlex(lane, price)` first. A paid call's price is reserved before it is sent:
 * one Redis script checks the lane's caps and adds the price to today's counters in the same step, so calls still in
 * flight, in this process or any other, count against every cap. `noteOpenAlexResponse` then corrects the reservation
 * by `X-RateLimit-Credits-Used` (or refunds it when nothing was charged), keeps the lowest `X-RateLimit-Remaining`
 * seen, learns the limit, and closes the gate on a `daily_budget` refusal until OpenAlex's reset plus a minute.
 * `releaseOpenAlex` refunds a reservation whose request was never answered. The day key changes at 00:00 UTC, OpenAlex's own reset,
 * so nothing has to be reset by a job. Without Redis each process keeps the same counters for itself; the
 * header-based low-water mark still catches the real figure.
 */
import { redisIncrBy, redisMinWithTtl, redisReserve, redisStateGet, redisStateMGet, redisStateSet } from '@/lib/redis.server';
import type { BudgetLevel } from '../sources';
import {
  admit,
  dayKey,
  DEFAULT_LIMIT,
  emptySnapshot,
  isBudgetRefusal,
  LANES,
  level,
  nextMidnightUtc,
  nextResetMs,
  readRateHeaders,
  remainingShare,
  reserveLimits,
  type BudgetSnapshot,
  type Lane,
} from './budget-policy';
import { SourceError } from './http.server';

/** The kinds of OpenAlex request, each with its price in credits (`openalex.server.ts`). */
export type OaKind = 'single' | 'autocomplete' | 'list' | 'group' | 'search' | 'batch';

/** The kinds meant to be free: the only ones a charge can re-price. */
const FREE_KINDS: ReadonlySet<OaKind> = new Set(['single', 'autocomplete']);

/** One JSON line per warning. The SSR build leaves `server/shared` out, so this cannot use its logger. */
const log = {
  warn: (fields: Record<string, unknown>) =>
    console.warn(JSON.stringify({ level: 'warn', service: 'rmh-research', ...fields })),
};
const KEEP_MS = 48 * 3_600_000;
const HOUR_KEEP_MS = 2 * 3_600_000;
const PRICE_KEEP_MS = 24 * 3_600_000;
const SNAPSHOT_TTL_MS = 2_000;
const OUT_KEY = 'rr:oa:b:out';

const dayKeys = (day: string, hour: string) => ({
  spent: `rr:oa:b:${day}:spent`,
  lane: (l: Lane) => `rr:oa:b:${day}:lane:${l}`,
  /** A lane's spending this UTC hour (`rr:oa:b:<day>:<hh>:search`, `…:enrich`). */
  hourOf: (l: Lane) => `rr:oa:b:${day}:${hour}:${l}`,
  low: `rr:oa:b:${day}:low`,
  limit: `rr:oa:b:${day}:limit`,
  jobfree: `rr:oa:b:${day}:jobfree`,
});

const hourOf = (now: number) => String(new Date(now).getUTCHours()).padStart(2, '0');

/** This process's own counters: the whole truth without Redis, and the 2 s read cache with it. */
let local: BudgetSnapshot = emptySnapshot(Date.now());
let localHour = hourOf(Date.now());
let cachedAt = 0;
let cachedSnapshot: BudgetSnapshot | null = null;

function rollLocal(now: number): void {
  const day = dayKey(now);
  if (local.day !== day) {
    const out = local.out && local.out.until > now ? local.out : null;
    local = { ...emptySnapshot(now), limit: local.limit, out };
  }
  const hour = hourOf(now);
  if (hour !== localHour) {
    localHour = hour;
    local.searchThisHour = 0;
    local.enrichThisHour = 0;
  }
}

function num(raw: string | null | undefined): number | null {
  if (raw == null) return null;
  const n = Number(raw);
  return Number.isFinite(n) ? n : null;
}

/** Today's figures: one state-plane MGET, cached in this process for 2 s. */
export async function budgetSnapshot(): Promise<BudgetSnapshot> {
  const now = Date.now();
  rollLocal(now);
  if (cachedSnapshot && now - cachedAt < SNAPSHOT_TTL_MS && cachedSnapshot.day === local.day) return cachedSnapshot;
  const k = dayKeys(local.day, hourOf(now));
  const list = [k.spent, ...LANES.map(k.lane), k.hourOf('search'), k.low, k.limit, k.jobfree, OUT_KEY, k.hourOf('enrich')];
  const raw = await redisStateMGet(list);
  let snap: BudgetSnapshot;
  if (!raw) {
    snap = { ...local, lane: { ...local.lane } };
  } else {
    const lane = Object.fromEntries(LANES.map((l, i) => [l, num(raw[1 + i]) ?? 0])) as Record<Lane, number>;
    const at = 1 + LANES.length;
    let out: BudgetSnapshot['out'] = null;
    try {
      const parsed = raw[at + 4] ? (JSON.parse(raw[at + 4] as string) as BudgetSnapshot['out']) : null;
      if (parsed && typeof parsed.until === 'number' && parsed.until > now) out = parsed;
    } catch {
      out = null;
    }
    snap = {
      day: local.day,
      spent: num(raw[0]) ?? 0,
      lane,
      searchThisHour: num(raw[at]) ?? 0,
      enrichThisHour: num(raw[at + 5]) ?? 0,
      lowRemaining: num(raw[at + 1]),
      limit: num(raw[at + 2]) ?? local.limit ?? DEFAULT_LIMIT,
      jobFreeCalls: num(raw[at + 3]) ?? 0,
      out: out ?? (local.out && local.out.until > now ? local.out : null),
    };
  }
  cachedSnapshot = snap;
  cachedAt = now;
  return snap;
}

/** Apply a change to this process's counters and to the cached snapshot, so the next admit sees it at once. */
function applyLocal(change: (s: BudgetSnapshot) => void): void {
  change(local);
  if (cachedSnapshot) change(cachedSnapshot);
}

/** Throws `SourceError('openalex', 0, 'budget', …, until)` when the lane is closed for this price. */
export async function admitOpenAlex(lane: Lane, price: number): Promise<void> {
  const now = Date.now();
  const res = admit(await budgetSnapshot(), lane, price, now);
  if (!res.ok) throw new SourceError('openalex', 0, 'budget', `OpenAlex ${lane} lane closed (${res.reason})`, res.until);
}

/** A paid call's reserved price, settled by its first response or released when none came. */
export interface Reservation {
  lane: Lane;
  price: number;
  day: string;
  hour: string;
  settled: boolean;
  /** True when the price was added on Redis by the reservation script (false without Redis or when it failed). */
  shared: boolean;
}

/**
 * Add `by` (negative for a refund) to this process's counters, and `remoteBy` to the Redis counters of the same day,
 * lane and hour. The two differ only for a reservation that Redis never saw.
 */
function adjust(r: Pick<Reservation, 'lane' | 'day' | 'hour'>, by: number, remoteBy = by): void {
  if (by !== 0 && r.day === local.day) {
    applyLocal((s) => {
      s.spent = Math.max(0, s.spent + by);
      s.lane[r.lane] = Math.max(0, s.lane[r.lane] + by);
      if (r.hour === localHour && r.lane === 'search') s.searchThisHour = Math.max(0, s.searchThisHour + by);
      if (r.hour === localHour && r.lane === 'enrich') s.enrichThisHour = Math.max(0, s.enrichThisHour + by);
    });
  }
  if (remoteBy === 0) return;
  const k = dayKeys(r.day, r.hour);
  void redisIncrBy(k.spent, remoteBy, KEEP_MS);
  void redisIncrBy(k.lane(r.lane), remoteBy, KEEP_MS);
  void redisIncrBy(k.hourOf(r.lane), remoteBy, HOUR_KEEP_MS);
}

/**
 * Admit a call and, when it is paid, reserve its price before it is sent. Throws the same budget `SourceError` as
 * `admitOpenAlex` when the lane is closed, including when the atomic reservation finds a cap already reached by calls
 * in flight elsewhere. Without Redis (or when the script fails) the check and the reservation happen together in this
 * process, with no await between them.
 */
export async function reserveOpenAlex(lane: Lane, price: number): Promise<Reservation> {
  const snap = await budgetSnapshot();
  const now = Date.now();
  rollLocal(now);
  const res = admit(snap, lane, price, now);
  if (!res.ok) throw new SourceError('openalex', 0, 'budget', `OpenAlex ${lane} lane closed (${res.reason})`, res.until);
  const r: Reservation = { lane, price: Math.max(0, price), day: local.day, hour: hourOf(now), settled: price <= 0, shared: false };
  if (price <= 0) return r;
  const bounds = reserveLimits(lane, snap.limit);
  const k = dayKeys(r.day, r.hour);
  const shared = await redisReserve({ spent: k.spent, lane: k.lane(lane), hour: k.hourOf(lane) }, price, {
    ...bounds,
    keepMs: KEEP_MS,
    hourKeepMs: HOUR_KEEP_MS,
  });
  if (shared != null && shared < 0) {
    const until = shared === -3 ? Math.floor(now / 3_600_000) * 3_600_000 + 3_600_000 : nextMidnightUtc(now);
    throw new SourceError('openalex', 0, 'budget', `OpenAlex ${lane} lane closed (${shared === -1 ? 'floor' : 'cap'})`, until);
  }
  r.shared = shared === 1;
  if (!r.shared) {
    // No Redis: check again against this process's figures, which other calls may have changed during the awaits
    // above, and reserve in the same synchronous step.
    const again = admit(cachedSnapshot ?? local, lane, price, Date.now());
    if (!again.ok) throw new SourceError('openalex', 0, 'budget', `OpenAlex ${lane} lane closed (${again.reason})`, again.until);
  }
  // Count it here too, so this process's next admit sees it at once.
  applyLocal((s) => {
    s.spent += price;
    s.lane[lane] += price;
    if (lane === 'search') s.searchThisHour += price;
    if (lane === 'enrich') s.enrichThisHour += price;
  });
  return r;
}

/** Give back a reservation whose request was never answered (refused by our pacing, cancelled, or no connection). */
export function releaseOpenAlex(r: Reservation): void {
  if (r.settled) return;
  r.settled = true;
  adjust(r, -r.price, r.shared ? -r.price : 0);
}

/** Free kinds OpenAlex has started to charge for, with the price seen; read at most once a minute per process. */
// One slot per kind: OaKind is a closed union of six, so these are fixed records, not caches that can grow.
let priceSeen: Partial<Record<OaKind, { price: number | null; readAt: number }>> = {};
let priceLoggedOn: Partial<Record<OaKind, string>> = {};

/** The price OpenAlex now charges for a kind that is meant to be free, or null while it is still free. */
export async function repricedKind(kind: OaKind): Promise<number | null> {
  const now = Date.now();
  const seen = priceSeen[kind];
  if (seen && now - seen.readAt < 60_000) return seen.price;
  const raw = await redisStateGet(`rr:oa:price:${kind}`);
  const remote = num(raw);
  // A stored 0 means a later free answer cleared the price; no stored value falls back to what this process saw.
  const price = remote != null ? (remote > 0 ? remote : null) : (seen?.price ?? null);
  priceSeen[kind] = { price, readAt: now };
  return price;
}

/** Account for one OpenAlex response (any status), from its rate-limit headers. */
export async function noteOpenAlexResponse(
  lane: Lane,
  kind: OaKind,
  expected: number,
  status: number,
  headers: Headers,
  body: string,
  reservation?: Reservation,
): Promise<void> {
  const now = Date.now();
  rollLocal(now);
  const h = readRateHeaders(headers);
  const k = dayKeys(local.day, hourOf(now));
  if (h.limit != null && h.limit > 0) {
    const limit = h.limit;
    applyLocal((s) => {
      s.limit = limit;
    });
    void redisStateSet(k.limit, String(limit), KEEP_MS);
  }
  if (h.remaining != null) {
    const remaining = h.remaining;
    applyLocal((s) => {
      s.lowRemaining = s.lowRemaining == null ? remaining : Math.min(s.lowRemaining, remaining);
    });
    void redisMinWithTtl(k.low, remaining, KEEP_MS);
  }

  // The first response settles the reservation: the credits it says it used replace the price reserved (a refusal or
  // an error that names no charge refunds it). Later responses of the same call (retries) are counted in full.
  const settling = reservation != null && !reservation.settled;
  if (reservation) reservation.settled = true;
  const ok = status >= 200 && status < 300;
  const used = ok ? (h.used ?? expected) : (h.used ?? 0);
  if (settling) adjust(reservation, used - reservation.price, reservation.shared ? used - reservation.price : used);

  if (isBudgetRefusal(status, h, body)) {
    const until = (h.resetSec != null ? nextResetMs(now, h.resetSec) : nextMidnightUtc(now)) + 60_000;
    const out = { until, scope: lane === 'free' ? ('all' as const) : ('paid' as const) };
    // Another process may have stored a scope-'all' refusal: a paid refusal here must not narrow it.
    let stored: BudgetSnapshot['out'] = null;
    if (out.scope === 'paid') {
      try {
        const raw = await redisStateGet(OUT_KEY);
        stored = raw ? (JSON.parse(raw) as BudgetSnapshot['out']) : null;
      } catch {
        stored = null;
      }
    }
    applyLocal((s) => {
      const prior = [s.out, stored].find((o) => o && o.until > now && o.scope === 'all');
      // A refusal of a free call closes everything; a later paid refusal must not reopen the free lane.
      s.out = prior ? { until: Math.max(prior.until, until), scope: 'all' } : out;
    });
    await redisStateSet(OUT_KEY, JSON.stringify(local.out ?? out), Math.max(1000, (local.out ?? out).until - now));
    log.warn({ event: 'openalex_daily_budget', lane, kind, until: new Date(until).toISOString() });
    return;
  }
  if (!ok) {
    if (!settling && used > 0) adjust({ lane, day: local.day, hour: hourOf(now) }, used);
    return;
  }
  // Without a reservation (a free call, or a retry after the first answer) the credits used are added in full.
  if (!settling && used > 0) adjust({ lane, day: local.day, hour: hourOf(now) }, used);

  // A kind meant to be free that now costs credits: remember the price so the gate admits it as a paid call. Only a
  // single record or an autocomplete can be re-priced (`oaGet` guarantees their path), and a free answer clears it.
  if (FREE_KINDS.has(kind) && h.used != null) {
    const seen = priceSeen[kind]?.price ?? null;
    if (h.used > 0) {
      priceSeen[kind] = { price: h.used, readAt: now };
      void redisStateSet(`rr:oa:price:${kind}`, String(h.used), PRICE_KEEP_MS);
      if (priceLoggedOn[kind] !== local.day) {
        priceLoggedOn[kind] = local.day;
        log.warn({ event: 'openalex_free_kind_charged', kind, credits: h.used });
      }
    } else if (seen != null) {
      priceSeen[kind] = { price: null, readAt: now };
      void redisStateSet(`rr:oa:price:${kind}`, '0', PRICE_KEEP_MS);
    }
  }
}

/** Count one free r-index call against the daily guard. */
export async function noteJobFreeCall(): Promise<void> {
  const now = Date.now();
  rollLocal(now);
  applyLocal((s) => {
    s.jobFreeCalls += 1;
  });
  await redisIncrBy(dayKeys(local.day, hourOf(now)).jobfree, 1, KEEP_MS);
}

/** The day as the reader sees it, with when it changes (the reset) when it is not normal. */
export async function budgetLevel(): Promise<{ level: BudgetLevel; until: number | null; share: number }> {
  const now = Date.now();
  const snap = await budgetSnapshot();
  const lv = level(snap, now);
  const until = snap.out && snap.out.until > now ? snap.out.until : lv === 'normal' ? null : nextMidnightUtc(now) + 60_000;
  return { level: lv, until, share: remainingShare(snap) };
}

/** Tests only: forget every process-local figure. */
export function resetBudgetForTests(): void {
  local = emptySnapshot(Date.now());
  localHour = hourOf(Date.now());
  cachedSnapshot = null;
  cachedAt = 0;
  priceSeen = {};
  priceLoggedOn = {};
}
