/**
 * The OpenAlex credit gate's rules, pure and clock-free so the tests pin them exactly.
 *
 * Keyless OpenAlex gives each server network $0.10 a day: 1,000 credits, read from `X-RateLimit-Limit` (10,000 with a
 * free key). A search costs 10, a list or filter 1, single records and autocomplete 0. Every paid call belongs to a
 * lane, and each lane runs only while enough of the day is left, so a burst of one kind of request can never spend
 * what another needs: lists keep running to the last 5%, enrichment to 10% and within its own share of the day and the
 * hour, OpenAlex search only above half and within its own shares, r-index jobs within theirs, and a member's
 * co-scientist lists (`cosci`) above a fifth of the day and within a fifth of it. A paid call reserves its price before
 * it is sent (`reserveLimits`), so calls still in flight count against every cap. A `daily_budget` 429 closes every
 * paid lane until OpenAlex's reset (midnight UTC) plus a minute, and is never retried.
 */
import type { BudgetLevel } from '../sources';

export type Lane = 'free' | 'page' | 'enrich' | 'search' | 'job' | 'cosci';
export const LANES: readonly Lane[] = ['free', 'page', 'enrich', 'search', 'job', 'cosci'];

export const LANE_PRICE: Record<Lane, number> = { free: 0, page: 1, enrich: 1, search: 10, job: 1, cosci: 1 };

export const FLOORS = {
  /** Lists run while remaining >= 5% of the limit. */
  page: 0.05,
  /** DOI, PMID, W and author batches run while remaining >= 10% … */
  enrich: 0.1,
  /** … the enrich lane has spent under 35% of the limit today … */
  enrichDayShare: 0.35,
  /** … and under 6% this UTC hour, so a burst of cold searches cannot spend the day's share in minutes. */
  enrichHourShare: 0.06,
  /** OpenAlex search= runs while remaining >= 50% … */
  search: 0.5,
  /** … the search lane has spent under 20% of the limit today … */
  searchDayShare: 0.2,
  /** … and under 5% this UTC hour. */
  searchHourShare: 0.05,
  /** Every paid job call needs remaining >= 25%. */
  jobCall: 0.25,
  /** A run starts only if remaining - estimate >= 30% … */
  jobStart: 0.3,
  /** … and the job lane stays within 20% of the limit today. */
  jobDayShare: 0.2,
  /** A member's co-scientist list calls (papers like this one, cited together) run while remaining >= 20% … */
  cosci: 0.2,
  /** … and the cosci lane stays within 20% of the limit today (200 credits keyless). */
  cosciDayShare: 0.2,
  /** r-index reach runs only while remaining >= 40%. */
  reach: 0.4,
  /** The page loads citing papers by itself while remaining >= 25%. */
  citationsOnView: 0.25,
} as const;

/** Free job calls (r-index autocomplete counts) a day, a guard against an unpublished request cap. */
export const JOB_FREE_CALLS_PER_DAY = 20_000;
/** The keyless limit, assumed until a response names one. */
export const DEFAULT_LIMIT = 1000;

export interface BudgetSnapshot {
  /** yyyymmdd UTC. */
  day: string;
  /** L, from X-RateLimit-Limit; 1000 until one is seen. */
  limit: number;
  spent: number;
  /** Lowest X-RateLimit-Remaining seen today. */
  lowRemaining: number | null;
  /** Credits spent per lane today. */
  lane: Record<Lane, number>;
  searchThisHour: number;
  enrichThisHour: number;
  jobFreeCalls: number;
  out: { until: number; scope: 'paid' | 'all' } | null;
}

export type AdmitResult = { ok: true } | { ok: false; reason: 'out' | 'floor' | 'cap'; until: number };

export function emptySnapshot(now: number): BudgetSnapshot {
  return {
    day: dayKey(now),
    limit: DEFAULT_LIMIT,
    spent: 0,
    lowRemaining: null,
    lane: { free: 0, page: 0, enrich: 0, search: 0, job: 0, cosci: 0 },
    searchThisHour: 0,
    enrichThisHour: 0,
    jobFreeCalls: 0,
    out: null,
  };
}

/** max(0, min(L - spent, lowRemaining ?? L)) */
export function remaining(s: BudgetSnapshot): number {
  return Math.max(0, Math.min(s.limit - s.spent, s.lowRemaining ?? s.limit));
}

export function remainingShare(s: BudgetSnapshot): number {
  return s.limit > 0 ? remaining(s) / s.limit : 0;
}

function outActive(s: BudgetSnapshot, now: number): boolean {
  return s.out != null && s.out.until > now;
}

/** normal >= 50%, frugal 25-50%, reserve 5-25%, resting under 5% or out. */
export function level(s: BudgetSnapshot, now: number): BudgetLevel {
  if (outActive(s, now)) return 'resting';
  const share = remainingShare(s);
  if (share >= 0.5) return 'normal';
  if (share >= 0.25) return 'frugal';
  if (share >= FLOORS.page) return 'reserve';
  return 'resting';
}

const DAY_MS = 86_400_000;
const HOUR_MS = 3_600_000;

/** The next 00:00 UTC after `now`, OpenAlex's reset. */
export function nextMidnightUtc(now: number): number {
  return Math.floor(now / DAY_MS) * DAY_MS + DAY_MS;
}

function nextHourUtc(now: number): number {
  return Math.floor(now / HOUR_MS) * HOUR_MS + HOUR_MS;
}

/** Whether `lane` may spend `price` credits now, and if not, why and until when. */
export function admit(s: BudgetSnapshot, lane: Lane, price: number, now: number): AdmitResult {
  // Refused for the day: paid calls always; free ones (records, autocomplete, r-index counts) only when OpenAlex
  // refused a free call too (scope 'all').
  if (outActive(s, now) && s.out) {
    if (price > 0 || s.out.scope === 'all') return { ok: false, reason: 'out', until: s.out.until };
  }
  const midnight = nextMidnightUtc(now);
  const share = remainingShare(s);
  const L = s.limit;
  switch (lane) {
    case 'free':
      return { ok: true };
    case 'page':
      return share >= FLOORS.page ? { ok: true } : { ok: false, reason: 'floor', until: midnight };
    case 'enrich':
      if (share < FLOORS.enrich) return { ok: false, reason: 'floor', until: midnight };
      if (s.lane.enrich + price > FLOORS.enrichDayShare * L) return { ok: false, reason: 'cap', until: midnight };
      if (s.enrichThisHour + price > FLOORS.enrichHourShare * L) return { ok: false, reason: 'cap', until: nextHourUtc(now) };
      return { ok: true };
    case 'search':
      if (share < FLOORS.search) return { ok: false, reason: 'floor', until: midnight };
      if (s.lane.search + price > FLOORS.searchDayShare * L) return { ok: false, reason: 'cap', until: midnight };
      if (s.searchThisHour + price > FLOORS.searchHourShare * L) return { ok: false, reason: 'cap', until: nextHourUtc(now) };
      return { ok: true };
    case 'job':
      if (price <= 0) {
        return s.jobFreeCalls < JOB_FREE_CALLS_PER_DAY ? { ok: true } : { ok: false, reason: 'cap', until: midnight };
      }
      if (share < FLOORS.jobCall) return { ok: false, reason: 'floor', until: midnight };
      if (s.lane.job + price > FLOORS.jobDayShare * L) return { ok: false, reason: 'cap', until: midnight };
      return { ok: true };
    case 'cosci':
      if (share < FLOORS.cosci) return { ok: false, reason: 'floor', until: midnight };
      if (s.lane.cosci + price > FLOORS.cosciDayShare * L) return { ok: false, reason: 'cap', until: midnight };
      return { ok: true };
  }
}

/**
 * The bounds a paid call's reservation is checked against atomically (on Redis, in one script with the increment):
 * total spent must still be at most `spentMax` before the call (the lane's floor), and the lane's day and hour totals
 * plus the price at most `laneMax` and `hourMax`. Null means no bound. `admit` checks the same rules on a snapshot
 * first (with the lowest Remaining seen, which only the snapshot has); this closes the gap between that read and the
 * spend, so a burst of calls in flight cannot pass a cap together.
 */
export function reserveLimits(lane: Lane, limit: number): { spentMax: number | null; laneMax: number | null; hourMax: number | null } {
  const L = limit;
  switch (lane) {
    case 'free':
      return { spentMax: null, laneMax: null, hourMax: null };
    case 'page':
      return { spentMax: L * (1 - FLOORS.page), laneMax: null, hourMax: null };
    case 'enrich':
      return { spentMax: L * (1 - FLOORS.enrich), laneMax: FLOORS.enrichDayShare * L, hourMax: FLOORS.enrichHourShare * L };
    case 'search':
      return { spentMax: L * (1 - FLOORS.search), laneMax: FLOORS.searchDayShare * L, hourMax: FLOORS.searchHourShare * L };
    case 'job':
      return { spentMax: L * (1 - FLOORS.jobCall), laneMax: FLOORS.jobDayShare * L, hourMax: null };
    case 'cosci':
      return { spentMax: L * (1 - FLOORS.cosci), laneMax: FLOORS.cosciDayShare * L, hourMax: null };
  }
}

/** Whether an r-index run of about `estimate` credits may start now. */
export function admitJobStart(s: BudgetSnapshot, estimate: number, now: number): AdmitResult {
  if (outActive(s, now) && s.out) return { ok: false, reason: 'out', until: s.out.until };
  const midnight = nextMidnightUtc(now);
  if (s.limit <= 0 || (remaining(s) - estimate) / s.limit < FLOORS.jobStart) return { ok: false, reason: 'floor', until: midnight };
  if (s.lane.job + estimate > FLOORS.jobDayShare * s.limit) return { ok: false, reason: 'cap', until: midnight };
  return { ok: true };
}

export interface RateHeaders {
  limit: number | null;
  remaining: number | null;
  used: number | null;
  required: number | null;
  resetSec: number | null;
  retryAfterSec: number | null;
}

function headerOf(h: Headers | Record<string, string>, name: string): string | null {
  if (typeof (h as Headers).get === 'function') return (h as Headers).get(name);
  const rec = h as Record<string, string>;
  for (const [k, v] of Object.entries(rec)) if (k.toLowerCase() === name) return String(v);
  return null;
}

function numberHeader(h: Headers | Record<string, string>, name: string): number | null {
  const raw = headerOf(h, name);
  if (raw == null || raw.trim() === '') return null;
  const n = Number(raw);
  return Number.isFinite(n) ? n : null;
}

export function readRateHeaders(h: Headers | Record<string, string>): RateHeaders {
  return {
    limit: numberHeader(h, 'x-ratelimit-limit'),
    remaining: numberHeader(h, 'x-ratelimit-remaining'),
    used: numberHeader(h, 'x-ratelimit-credits-used'),
    required: numberHeader(h, 'x-ratelimit-credits-required'),
    resetSec: numberHeader(h, 'x-ratelimit-reset'),
    retryAfterSec: numberHeader(h, 'retry-after'),
  };
}

/** Lanes whose spending this UTC hour is capped (and so counted per hour). */
export const HOURLY_LANES: readonly Lane[] = ['search', 'enrich'];

export type OpenAlex429 =
  | 'daily_budget'
  | 'requests_per_second'
  | 'broad_boolean_query'
  | 'wide_or_filter'
  | 'semantic_search'
  | 'unknown';

const KNOWN_429: readonly OpenAlex429[] = ['daily_budget', 'requests_per_second', 'broad_boolean_query', 'wide_or_filter', 'semantic_search'];

export function classifyOpenAlex429(body: string): OpenAlex429 {
  try {
    const parsed = JSON.parse(body) as { reason?: unknown };
    if (typeof parsed.reason === 'string' && (KNOWN_429 as readonly string[]).includes(parsed.reason)) {
      return parsed.reason as OpenAlex429;
    }
  } catch {
    /* not JSON: look for the reason in the text */
  }
  return KNOWN_429.find((r) => body.includes(r)) ?? 'unknown';
}

/**
 * A 429 that says the request itself is too broad (a long OR list, a broad boolean, semantic search keyless), not
 * that OpenAlex is overloaded: a bad request, never a health failure.
 */
export function isShapeRefusal(body: string): boolean {
  const reason = classifyOpenAlex429(body);
  return reason === 'wide_or_filter' || reason === 'broad_boolean_query' || reason === 'semantic_search';
}

/** A daily_budget 429, or Remaining 0 with Credits-Required above 0. */
export function isBudgetRefusal(status: number, h: RateHeaders, body: string): boolean {
  if (status !== 429) return false;
  if (classifyOpenAlex429(body) === 'daily_budget') return true;
  return h.remaining === 0 && (h.required ?? 0) > 0;
}

export function dayKey(now: number): string {
  return new Date(now).toISOString().slice(0, 10).replaceAll('-', '');
}

/** When OpenAlex's day resets: from X-RateLimit-Reset when present, else the next 00:00 UTC. */
export function nextResetMs(now: number, resetSec: number | null): number {
  return resetSec != null && resetSec >= 0 ? now + resetSec * 1000 : nextMidnightUtc(now);
}

/** ceil(min(n, 2000) / 200) + (withReach ? 12 : 0), at least one list page: at most 22. */
export function estimateRIndex(citedWorks: number, withReach: boolean): number {
  const pages = Math.max(1, Math.ceil(Math.min(Math.max(0, citedWorks), 2000) / 200));
  return pages + (withReach ? 12 : 0);
}
