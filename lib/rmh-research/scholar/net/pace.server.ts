/**
 * Pacing for the outbound sources: each upstream gets a minimum gap between requests and, where its terms or its
 * behaviour call for it, a cap on requests in flight. Both are shared by every process through Redis (a Lua slot and
 * a sorted-set lease), so two web workers never add up to twice a source's rate. With Redis off each process paces
 * itself, which is right for local development and the one exception below.
 *
 * arXiv asks for one request every 3 seconds from the whole site, which separate processes cannot keep without a
 * shared clock: in production without Redis, arXiv calls are refused as busy instead. The sources whose terms set a
 * site-wide rate (arXiv, NCBI, Crossref's pools: `siteWide`) are also refused as busy when Redis is configured but a
 * pacing or lease call fails, rather than each process pacing itself and the site sending N times the rate.
 *
 * A lease lives as long as the wait that may follow it plus the request's timeout and two seconds, so it never expires
 * while its request is still out.
 */
import { CACHE_PROCESS_ID } from '@/lib/cached.server';
import { redisEnabled, redisLeaseAcquire, redisLeaseRelease, redisPaceSlot, redisStateConfigured } from '@/lib/redis.server';

export interface PaceRule {
  gapMs: number;
  concurrency?: number;
  leaseHoldMs?: number;
  /** The source's terms set a rate for the whole site: never paced per process while Redis is configured. */
  siteWide?: boolean;
  timeoutMs: number;
  pageMaxWaitMs: number;
  fillMaxWaitMs: number;
}

export const PACE: Record<string, PaceRule> = {
  openalex: { gapMs: 120, timeoutMs: 8_000, pageMaxWaitMs: 2_000, fillMaxWaitMs: 10_000 },
  'openalex:job': { gapMs: 250, timeoutMs: 12_000, pageMaxWaitMs: 30_000, fillMaxWaitMs: 30_000 },
  'crossref:list': { gapMs: 1_050, concurrency: 1, siteWide: true, leaseHoldMs: 15_000, timeoutMs: 8_000, pageMaxWaitMs: 2_500, fillMaxWaitMs: 10_000 },
  'crossref:single': { gapMs: 220, concurrency: 1, siteWide: true, leaseHoldMs: 10_000, timeoutMs: 8_000, pageMaxWaitMs: 2_000, fillMaxWaitMs: 5_000 },
  pubmed: { gapMs: 350, siteWide: true, timeoutMs: 8_000, pageMaxWaitMs: 2_000, fillMaxWaitMs: 5_000 },
  europepmc: { gapMs: 150, concurrency: 2, leaseHoldMs: 35_000, timeoutMs: 30_000, pageMaxWaitMs: 2_000, fillMaxWaitMs: 10_000 },
  arxiv: { gapMs: 3_100, concurrency: 1, siteWide: true, leaseHoldMs: 30_000, timeoutMs: 25_000, pageMaxWaitMs: 8_000, fillMaxWaitMs: 20_000 },
  datacite: { gapMs: 650, concurrency: 2, leaseHoldMs: 10_000, timeoutMs: 8_000, pageMaxWaitMs: 2_000, fillMaxWaitMs: 5_000 },
  opencitations: { gapMs: 350, concurrency: 2, leaseHoldMs: 12_000, timeoutMs: 12_000, pageMaxWaitMs: 2_000, fillMaxWaitMs: 5_000 },
  ror: { gapMs: 6_000, timeoutMs: 10_000, pageMaxWaitMs: 0, fillMaxWaitMs: 0 },
  wikidata: { gapMs: 1_000, concurrency: 2, leaseHoldMs: 15_000, timeoutMs: 10_000, pageMaxWaitMs: 2_000, fillMaxWaitMs: 5_000 },
};

/** The rule for a pacing key; an unknown pool falls back to its source's rule. */
export function paceRule(key: string): PaceRule {
  const rule = PACE[key] ?? PACE[key.split(':')[0] ?? ''];
  if (!rule) throw new Error(`No pacing rule for ${key}`);
  return rule;
}

function gapOf(key: string, rule: PaceRule): number {
  // A free OpenAlex key raises the per-second limit, so the shared gap narrows with one.
  if (key === 'openalex' && process.env.OPENALEX_API_KEY) return 40;
  return rule.gapMs;
}

/** Thrown when a slot or a lease cannot be had within the caller's maximum wait. */
export class PaceBusyError extends Error {
  constructor(readonly key: string) {
    super(`${key} is busy`);
    this.name = 'PaceBusyError';
  }
}

export type Release = () => Promise<void>;

const LEASE_POLL_MS = 150;

function sleep(ms: number, signal?: AbortSignal): Promise<void> {
  if (ms <= 0) return Promise.resolve();
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      signal?.removeEventListener('abort', onAbort);
      resolve();
    }, ms);
    const onAbort = () => {
      clearTimeout(timer);
      reject(signal?.reason instanceof Error ? signal.reason : new DOMException('Aborted', 'AbortError'));
    };
    if (signal) {
      if (signal.aborted) return onAbort();
      signal.addEventListener('abort', onAbort, { once: true });
    }
  });
}

// ── the in-process fallback ───────────────────────────────────────────────

const nextAt = new Map<string, number>();
const inFlight = new Map<string, number>();
let tokenSeq = 0;

/** A lease token unique to this process and call: a counter, since the token only has to be distinct. */
function newToken(): string {
  tokenSeq = (tokenSeq + 1) % Number.MAX_SAFE_INTEGER;
  return `${CACHE_PROCESS_ID}:${tokenSeq}`;
}

function localSlot(key: string, gapMs: number, maxWaitMs: number): number {
  const now = Date.now();
  const slot = Math.max(now, nextAt.get(key) ?? 0);
  const wait = slot - now;
  if (wait > maxWaitMs) return -1;
  nextAt.set(key, slot + gapMs);
  return wait;
}

async function acquireLease(key: string, rule: PaceRule, deadline: number, signal?: AbortSignal): Promise<Release> {
  const limit = rule.concurrency;
  if (!limit) return async () => {};
  // The lease covers the slot wait that follows it and the request itself, whatever the rule's own figure says.
  const holdMs = Math.max(rule.leaseHoldMs ?? 0, Math.max(0, deadline - Date.now()) + rule.timeoutMs + 2_000);
  const token = newToken();
  const leaseKey = `rr:lease:${key}`;
  for (;;) {
    const shared = await redisLeaseAcquire(leaseKey, token, limit, holdMs);
    if (shared === true) return () => redisLeaseRelease(leaseKey, token);
    // Redis is configured but failed: a site-wide source is refused rather than paced per process.
    if (shared === null && rule.siteWide && redisStateConfigured()) throw new PaceBusyError(key);
    if (shared === null) {
      const held = inFlight.get(key) ?? 0;
      if (held < limit) {
        inFlight.set(key, held + 1);
        let released = false;
        return async () => {
          if (released) return;
          released = true;
          inFlight.set(key, Math.max(0, (inFlight.get(key) ?? 1) - 1));
        };
      }
    }
    const left = deadline - Date.now();
    if (left <= 0) throw new PaceBusyError(key);
    await sleep(Math.min(LEASE_POLL_MS, left), signal);
  }
}

async function slot(key: string, rule: PaceRule, deadline: number, signal?: AbortSignal): Promise<void> {
  const maxWait = Math.max(0, deadline - Date.now());
  const gap = gapOf(key, rule);
  const shared = await redisPaceSlot(`rr:pace:${key}`, gap, maxWait);
  if (shared === null && rule.siteWide && redisStateConfigured()) throw new PaceBusyError(key);
  const wait = shared ?? localSlot(key, gap, maxWait);
  if (wait < 0) throw new PaceBusyError(key);
  await sleep(wait, signal);
}

/**
 * Wait for the right to send one request under `key` (`openalex`, `crossref:list`, `arxiv`…). Resolves with the
 * function that gives the lease back once the response has been read. Throws `PaceBusyError` when the wait would pass
 * `maxWaitMs`, and the signal's reason when it aborts.
 */
export async function takeSlot(key: string, opts: { maxWaitMs: number; signal?: AbortSignal | undefined }): Promise<Release> {
  const rule = paceRule(key);
  if (key === 'arxiv' && process.env.NODE_ENV === 'production' && !redisEnabled()) throw new PaceBusyError(key);
  const deadline = Date.now() + Math.max(0, opts.maxWaitMs);
  const release = await acquireLease(key, rule, deadline, opts.signal);
  try {
    await slot(key, rule, deadline, opts.signal);
    // A job call to OpenAlex is paced on its own pool and then on the shared OpenAlex pace as well.
    if (key === 'openalex:job') await slot('openalex', paceRule('openalex'), deadline, opts.signal);
  } catch (err) {
    await release();
    throw err;
  }
  return release;
}

/** Tests only: forget every process-local slot and lease. */
export function resetPaceForTests(): void {
  nextAt.clear();
  inFlight.clear();
}
