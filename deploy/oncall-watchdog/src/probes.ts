// What the watchdog checks from outside the VPS, once a minute.
//
// Probes: HTTP checks against the public site. Heartbeats: check-ins the VPS
// (status service, nightly backup) POSTs to /v1/heartbeat/<name>; silence past
// maxAgeMs is the alarm. Both use hysteresis so one dropped packet never pages.

import type { AlarmInput, Engine } from './engine';
import type { DurableObjectStorageLike } from './env';

export interface ProbeResult {
  ok: boolean;
  detail: string;
  /**
   * The probe could not tell (e.g. the edge served a bot challenge to the
   * watchdog's own IP). Neither a failure nor a recovery: counters hold.
   */
  inconclusive?: boolean;
}

export interface ProbeDef {
  alarm: Omit<AlarmInput, 'detail'>;
  /** Consecutive failed minutes before paging. Defaults to FAIL_THRESHOLD. */
  failThreshold?: number;
  run(env: { SITE_URL: string; STATUS_URL: string }, fetchImpl: typeof fetch, now: number): Promise<ProbeResult>;
}

/** Consecutive failures before firing / successes before resolving. */
export const FAIL_THRESHOLD = 2;
/** Site-facing probes tolerate a short blip (a restart, a deploy swap, a slow edge). */
export const SITE_FAIL_THRESHOLD = 3;
export const RECOVER_THRESHOLD = 2;
const TIMEOUT_MS = 8_000;
/** A failed probe is retried this many times inside the same minute before it counts. */
export const RETRIES = 2;
export const RETRY_DELAY_MS = 1_500;
const STATUS_STALE_MS = 2 * 60 * 1000;

interface Got {
  status: number;
  body: string;
  ms: number;
  /** True when the CDN/WAF answered with a challenge or rate limit instead of the origin. */
  challenged: boolean;
}

async function get(url: string, fetchImpl: typeof fetch): Promise<Got> {
  const started = Date.now();
  // Follow redirects (http→https, www, locale): a 301 is a working site, not a dead one.
  const res = await fetchImpl(url, {
    headers: { 'user-agent': 'rmh-oncall-watchdog/1', 'cache-control': 'no-cache' },
    signal: AbortSignal.timeout(TIMEOUT_MS),
    redirect: 'follow',
  });
  const body = (await res.text()).slice(0, 200_000);
  // Cloudflare marks challenged requests with `cf-mitigated`; a bare 429 is the
  // edge rate-limiting us. Neither says anything about the origin's health.
  const challenged = res.headers.get('cf-mitigated') === 'challenge' || res.status === 429;
  return { status: res.status, body, ms: Date.now() - started, challenged };
}

const unclear = (r: Got, what: string): ProbeResult => ({
  ok: false,
  inconclusive: true,
  detail: `${what} → HTTP ${r.status}: edge challenge/rate limit, origin health unknown (${r.ms}ms)`,
});

const failure = (err: unknown): ProbeResult => ({
  ok: false,
  detail: err instanceof Error && err.name === 'TimeoutError' ? `timed out after ${TIMEOUT_MS / 1000}s` : `request failed: ${String(err)}`,
});

export const PROBES: ProbeDef[] = [
  {
    alarm: { id: 'A01', sev: 2, title: 'Site down (external check)', source: 'oncall-watchdog' },
    failThreshold: SITE_FAIL_THRESHOLD,
    async run(env, f, now) {
      try {
        // A unique query string per minute so the edge's anonymous-HTML cache
        // can't answer for a dead origin.
        const r = await get(`${env.SITE_URL}/?oncall_probe=${Math.floor(now / 60_000)}`, f);
        if (r.challenged) return unclear(r, 'GET /');
        if (r.status !== 200) return { ok: false, detail: `GET / → HTTP ${r.status} (${r.ms}ms)` };
        // Any real HTML document counts as up. Matching one specific element id
        // paged us whenever the markup changed while the site was fine.
        if (!/<html[\s>]/i.test(r.body) || !/<body[\s>]/i.test(r.body)) {
          return { ok: false, detail: `GET / → 200 but not an HTML page (${r.ms}ms): ${r.body.slice(0, 120).replace(/\s+/g, ' ')}` };
        }
        return { ok: true, detail: `HTTP 200 (${r.ms}ms)` };
      } catch (err) {
        return failure(err);
      }
    },
  },
  {
    alarm: { id: 'A02', sev: 2, title: 'Readiness failing (/api/ready)', source: 'oncall-watchdog' },
    failThreshold: SITE_FAIL_THRESHOLD,
    async run(env, f) {
      try {
        const r = await get(`${env.SITE_URL}/api/ready`, f);
        if (r.challenged) return unclear(r, 'GET /api/ready');
        let status: unknown;
        try {
          status = (JSON.parse(r.body) as { status?: unknown }).status;
        } catch {
          return { ok: false, detail: `GET /api/ready → HTTP ${r.status} (${r.ms}ms), not JSON: ${r.body.slice(0, 200)}` };
        }
        // `degraded` means a dependency is slow but answering: serving users, so not a page
        // (the status service tracks degradation). Only `down` (HTTP 503) is.
        if (r.status === 200 && (status === 'ok' || status === 'degraded')) {
          return { ok: true, detail: `HTTP 200, ${String(status)} (${r.ms}ms)` };
        }
        return { ok: false, detail: `GET /api/ready → HTTP ${r.status} (${r.ms}ms): ${r.body.slice(0, 300)}` };
      } catch (err) {
        return failure(err);
      }
    },
  },
  {
    alarm: { id: 'A03', sev: 2, title: 'Status service stale or unreachable', source: 'oncall-watchdog' },
    async run(env, f, now) {
      try {
        const r = await get(`${env.STATUS_URL}/api/status`, f);
        if (r.challenged) return unclear(r, 'GET /api/status');
        // 503 is a valid answer here ("something is Down"); the status service's
        // own alerts cover that. This probe is about the prober being alive.
        if (r.status !== 200 && r.status !== 503) return { ok: false, detail: `GET /api/status → HTTP ${r.status}` };
        let parsed: { checkedAt?: string };
        try {
          parsed = JSON.parse(r.body) as { checkedAt?: string };
        } catch {
          return { ok: false, detail: `GET /api/status → HTTP ${r.status}, not JSON` };
        }
        const checkedAt = Date.parse(parsed.checkedAt ?? '');
        if (!Number.isFinite(checkedAt)) return { ok: false, detail: 'no checkedAt in /api/status' };
        const age = now - checkedAt;
        if (age > STATUS_STALE_MS) return { ok: false, detail: `last probe cycle ${Math.round(age / 1000)}s ago (prober stalled)` };
        return { ok: true, detail: `fresh (${Math.round(age / 1000)}s)` };
      } catch (err) {
        return failure(err);
      }
    },
  },
];

export interface HeartbeatDef {
  maxAgeMs: number;
  alarm: Omit<AlarmInput, 'detail'>;
}

/**
 * Known check-ins. A heartbeat only arms after its FIRST check-in, so this can
 * ship before the VPS side sends anything without paging for silence.
 */
export const HEARTBEATS: Record<string, HeartbeatDef> = {
  status: {
    maxAgeMs: 3 * 60 * 1000,
    alarm: { id: 'A03', instance: 'heartbeat', sev: 2, title: 'VPS heartbeat lost (status service silent)', source: 'oncall-watchdog' },
  },
  jobs: {
    maxAgeMs: 3 * 60 * 1000,
    alarm: { id: 'A16', sev: 2, title: 'Jobs worker silent (app alarms + background jobs down)', source: 'oncall-watchdog' },
  },
  host: {
    maxAgeMs: 5 * 60 * 1000,
    // Sev3: if the whole VPS is down, A01/A03 already page; this is the
    // timer itself having stopped (disk/memory/OOM checks are then blind).
    alarm: { id: 'B16', sev: 3, title: 'Host health check not running', source: 'oncall-watchdog' },
  },
  'pg-backup': {
    maxAgeMs: 26 * 60 * 60 * 1000,
    alarm: { id: 'A04', sev: 2, title: 'Nightly database backup missed', source: 'oncall-watchdog' },
  },
};

interface Counter {
  fails: number;
  oks: number;
}

const defaultSleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/**
 * One probe, retried within the same minute before a failure counts: a single
 * dropped packet, cold edge or restart blip should not even reach the counters.
 */
async function runWithRetries(
  probe: ProbeDef,
  env: { SITE_URL: string; STATUS_URL: string },
  fetchImpl: typeof fetch,
  now: number,
  sleep: (ms: number) => Promise<void>,
): Promise<ProbeResult> {
  let result = await probe.run(env, fetchImpl, now).catch(failure);
  for (let attempt = 0; attempt < RETRIES && !result.ok && !result.inconclusive; attempt++) {
    await sleep(RETRY_DELAY_MS);
    result = await probe.run(env, fetchImpl, now).catch(failure);
  }
  return result;
}

/** Run every probe and fire/resolve its alarm through the hysteresis counters. */
export async function runProbes(
  engine: Engine,
  storage: DurableObjectStorageLike,
  env: { SITE_URL: string; STATUS_URL: string },
  fetchImpl: typeof fetch,
  now: number,
  sleep: (ms: number) => Promise<void> = defaultSleep,
): Promise<void> {
  const results = await Promise.all(PROBES.map((p) => runWithRetries(p, env, fetchImpl, now, sleep)));
  for (const [i, probe] of PROBES.entries()) {
    const result = results[i]!;
    // Could not tell (edge challenge): hold the counters, neither page nor resolve.
    if (result.inconclusive) continue;
    const key = `probe:${probe.alarm.id}`;
    const prev = (await storage.get<Counter>(key)) ?? { fails: 0, oks: 0 };
    const next: Counter = result.ok ? { fails: 0, oks: prev.oks + 1 } : { fails: prev.fails + 1, oks: 0 };
    const firing = (await engine.get(probe.alarm.id))?.state === 'firing';

    if (!result.ok && next.fails >= (probe.failThreshold ?? FAIL_THRESHOLD)) {
      await engine.fire({ ...probe.alarm, detail: `${result.detail}\nFailing for ${next.fails} consecutive checks (1/min).` }, now);
    } else if (result.ok && firing && next.oks >= RECOVER_THRESHOLD) {
      await engine.resolve(probe.alarm.id, now, result.detail);
    }
    // Only write when the counter moved off the healthy steady state: an idle,
    // healthy watchdog does no storage writes at all.
    if (prev.fails !== 0 || next.fails !== 0 || firing) await storage.put(key, next);
  }
}

export async function recordHeartbeat(storage: DurableObjectStorageLike, engine: Engine, name: string, now: number): Promise<boolean> {
  const def = HEARTBEATS[name];
  if (!def) return false;
  await storage.put(`hb:${name}`, now);
  const key = def.alarm.instance ? `${def.alarm.id}:${def.alarm.instance}` : def.alarm.id;
  if ((await engine.get(key))?.state === 'firing') await engine.resolve(key, now, 'heartbeat received');
  return true;
}

export async function checkHeartbeats(storage: DurableObjectStorageLike, engine: Engine, now: number): Promise<void> {
  for (const [name, def] of Object.entries(HEARTBEATS)) {
    const last = await storage.get<number>(`hb:${name}`);
    if (last === undefined) continue; // not armed yet
    const age = now - last;
    if (age > def.maxAgeMs) {
      await engine.fire(
        { ...def.alarm, detail: `No \`${name}\` check-in for ${Math.round(age / 60_000)}m (expected every ≤ ${Math.round(def.maxAgeMs / 60_000)}m).` },
        now,
      );
    }
  }
}
