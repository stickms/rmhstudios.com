/**
 * Per-source health: a small breaker that rests a source after repeated failures, so a page stops waiting on an index
 * that is down, and the snapshot the sources page shows.
 *
 * Three failures within 60 s rest a source for 60 s (arXiv 90 s). A 429 that names a Retry-After rests it that long,
 * at most 10 minutes; an arXiv 429 (which never names one) rests it 60 s. Refusals that say nothing about the source's
 * health (a bad request, the OpenAlex day running out, our own pacing being full, a source already resting, a 404)
 * never count.
 *
 * State lives on the Redis state plane so every process sees the same rest; with Redis off each process keeps its own.
 */
import { redisIncrBy, redisStateGet, redisStateMGet, redisStateSet } from '@/lib/redis.server';
import { SOURCE_IDS, type SourceId } from '../sources';

export type FailureKind = 'budget' | 'rate-limit' | 'busy' | 'cooling' | 'down' | 'timeout' | 'bad-request';

export interface SourceHealth {
  id: SourceId;
  state: 'ok' | 'resting';
  until: number | null;
  lastOkAt: number | null;
  lastFailAt: number | null;
  lastFailKind: FailureKind | null;
}

const FAIL_WINDOW_MS = 60_000;
const FAILS_TO_REST = 3;
const REST_MS = 60_000;
const ARXIV_REST_MS = 90_000;
const ARXIV_429_REST_MS = 60_000;
const MAX_RETRY_REST_MS = 10 * 60_000;
const KEEP_MS = 7 * 24 * 3_600_000;
/** A successful call is written at most this often per source and process: health is not a request log. */
const OK_WRITE_EVERY_MS = 10_000;

const NOT_FAILURES: ReadonlySet<FailureKind> = new Set(['bad-request', 'budget', 'busy', 'cooling']);

const keys = (id: SourceId) => ({
  fails: `rr:src:${id}:fails`,
  cool: `rr:src:${id}:cool`,
  ok: `rr:src:${id}:ok`,
  fail: `rr:src:${id}:fail`,
});

/** In-process state: the fallback without Redis, and a 1 s read cache of the rest with it. */
interface LocalHealth {
  fails: number[];
  coolUntil: number | null;
  okAt: number | null;
  okWrittenAt: number;
  failAt: number | null;
  failKind: FailureKind | null;
  coolReadAt: number;
}
const local = new Map<SourceId, LocalHealth>();

function localOf(id: SourceId): LocalHealth {
  let h = local.get(id);
  if (!h) {
    h = { fails: [], coolUntil: null, okAt: null, okWrittenAt: 0, failAt: null, failKind: null, coolReadAt: 0 };
    local.set(id, h);
  }
  return h;
}

/** When a resting source may be asked again (epoch ms), or null when it is not resting. Read at most once a second. */
export async function restingUntil(id: SourceId): Promise<number | null> {
  const h = localOf(id);
  const now = Date.now();
  if (now - h.coolReadAt >= 1000) {
    h.coolReadAt = now;
    const raw = await redisStateGet(keys(id).cool);
    const remote = raw ? Number(raw) : null;
    if (remote && Number.isFinite(remote)) h.coolUntil = Math.max(h.coolUntil ?? 0, remote);
  }
  return h.coolUntil && h.coolUntil > now ? h.coolUntil : null;
}

export async function recordOk(id: SourceId): Promise<void> {
  const h = localOf(id);
  const now = Date.now();
  h.okAt = now;
  if (now - h.okWrittenAt < OK_WRITE_EVERY_MS) return;
  h.okWrittenAt = now;
  await redisStateSet(keys(id).ok, String(now), KEEP_MS);
}

async function rest(id: SourceId, ms: number): Promise<void> {
  const until = Date.now() + ms;
  const h = localOf(id);
  h.coolUntil = Math.max(h.coolUntil ?? 0, until);
  await redisStateSet(keys(id).cool, String(h.coolUntil), ms);
}

export async function recordFailure(id: SourceId, kind: FailureKind, retryAfterMs?: number): Promise<void> {
  if (NOT_FAILURES.has(kind)) return;
  const h = localOf(id);
  const now = Date.now();
  h.failAt = now;
  h.failKind = kind;
  const k = keys(id);
  void redisStateSet(k.fail, JSON.stringify({ at: now, kind }), KEEP_MS);

  if (kind === 'rate-limit') {
    if (retryAfterMs && retryAfterMs > 0) return rest(id, Math.min(retryAfterMs, MAX_RETRY_REST_MS));
    if (id === 'arxiv') return rest(id, ARXIV_429_REST_MS);
  }
  h.fails = [...h.fails.filter((t) => now - t < FAIL_WINDOW_MS), now];
  const shared = await redisIncrBy(k.fails, 1, FAIL_WINDOW_MS);
  const count = shared ?? h.fails.length;
  if (count >= FAILS_TO_REST) {
    h.fails = [];
    await rest(id, id === 'arxiv' ? ARXIV_REST_MS : REST_MS);
  }
}

function num(raw: string | null | undefined): number | null {
  const n = raw ? Number(raw) : NaN;
  return Number.isFinite(n) ? n : null;
}

/** Every source's state for the sources page. Reads only the state plane (or this process without Redis). */
export async function healthSnapshot(): Promise<SourceHealth[]> {
  const now = Date.now();
  const flat = SOURCE_IDS.flatMap((id) => {
    const k = keys(id);
    return [k.cool, k.ok, k.fail];
  });
  const remote = await redisStateMGet(flat);
  return SOURCE_IDS.map((id, i) => {
    const h = localOf(id);
    let cool = h.coolUntil;
    let okAt = h.okAt;
    let failAt = h.failAt;
    let failKind = h.failKind;
    if (remote) {
      cool = num(remote[i * 3]) ?? cool;
      okAt = num(remote[i * 3 + 1]) ?? okAt;
      try {
        const fail = remote[i * 3 + 2] ? (JSON.parse(remote[i * 3 + 2] as string) as { at?: number; kind?: FailureKind }) : null;
        if (fail?.at) {
          failAt = fail.at;
          failKind = fail.kind ?? null;
        }
      } catch {
        /* an unreadable entry is no entry */
      }
    }
    const resting = cool != null && cool > now;
    return {
      id,
      state: resting ? 'resting' : 'ok',
      until: resting ? cool : null,
      lastOkAt: okAt,
      lastFailAt: failAt,
      lastFailKind: failKind,
    };
  });
}

/** Tests only: forget every process-local record. */
export function resetHealthForTests(): void {
  local.clear();
}
