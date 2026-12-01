// Application alarm rules — what in the app's own telemetry pages on-call.
//
// Pure: inputs in, alarm transitions out, so every threshold is unit-tested and
// readable in one place (docs/runbooks/oncall/README.md lists the same IDs).
// `checks.server.ts` gathers the inputs once a minute in the jobs worker and
// sends the transitions to the watchdog.
//
// Each rule yields a CONDITION per check; `Debouncer` turns conditions into
// fire/resolve transitions: a condition must hold `forChecks` checks in a row
// to fire and be false `clearChecks` in a row to resolve, so one bad minute
// never pages. A firing alarm is re-sent every REFRESH_MS so the watchdog's
// copy survives a lost request.
//
// Pure and client-safe (type imports only).

import type { PerfOverview } from '../perf/admin-types';
import type { ProcessSnapshot } from '../perf/process-metrics';

export const REFRESH_MS = 10 * 60 * 1000;
export const STRIPE_WEBHOOK_ROUTE = '/api/auth/stripe/webhook';
/** Queues whose failures move money; any failure pages. */
export const MONEY_QUEUE_PREFIX = 'economy.';

export interface QueueFacts {
  name: string;
  failedCount: number;
  readyCount: number;
}

export interface CheckInputs {
  now: number;
  /** null when collection failed: perf rules hold their state this check. */
  overview: PerfOverview | null;
  db: {
    backends: number;
    maxConnections: number;
  } | null;
  queues: QueueFacts[] | null;
  /** Age of the oldest undelivered, not-dead outbox row; 0 when none; null if unknown. */
  outboxOldestPendingMs: number | null;
  /**
   * Consecutive checks each source has failed to collect (absent or 0 = healthy).
   * A source that is down silently disables its rules, so this is what says so.
   */
  blind?: Record<string, number>;
}

/** Consecutive failed collections of one source before on-call hears the checks are blind. */
export const BLIND_AFTER_CHECKS = 5;

export interface Condition {
  id: string;
  instance?: string;
  sev: number;
  title: string;
  active: boolean;
  detail: string;
  forChecks: number;
  clearChecks: number;
}

/** Memory carried between checks (cumulative counters → deltas). */
export interface RuleMemory {
  /** Per process (service:hostname:pid) cumulative counter values last seen. */
  lastCounters: Record<string, Record<string, number>>;
  /** Per queue failedCount last seen. */
  lastFailed: Record<string, number>;
  /** Rolling per-check deltas, newest last. */
  windows: Record<string, number[]>;
}

export const newMemory = (): RuleMemory => ({
  lastCounters: {},
  lastFailed: {},
  windows: {},
});

const pct = (n: number, d: number) => (d > 0 ? (n / d) * 100 : 0);
const round = (n: number) => Math.round(n * 10) / 10;

function pushWindow(mem: RuleMemory, key: string, value: number, size: number): number {
  const w = (mem.windows[key] ??= []);
  w.push(value);
  while (w.length > size) w.shift();
  return w.reduce((a, b) => a + b, 0);
}

/** Increase of a cumulative per-process counter since the last check (a restarted process starts from 0). */
function counterDelta(
  mem: RuleMemory,
  snaps: ProcessSnapshot[],
  read: (s: ProcessSnapshot) => number,
  name: string,
): number {
  let total = 0;
  for (const s of snaps) {
    const key = `${s.service}:${s.hostname}:${s.pid}`;
    const cur = read(s);
    const prev = mem.lastCounters[key]?.[name];
    (mem.lastCounters[key] ??= {})[name] = cur;
    if (prev === undefined) continue; // first sighting: baseline only
    total += cur >= prev ? cur - prev : cur;
  }
  return total;
}

export function evaluate(input: CheckInputs, mem: RuleMemory): Condition[] {
  const out: Condition[] = [];
  const o = input.overview;

  if (o) {
    // Web 5xx, latency, heap and event-loop alarms live in lib/ops/alarm-rules.ts
    // now (thresholds editable from /admin/alarms), over the one-minute history.

    // ── Per-service process health (web, jobs, hubs) ──────────────────────────
    const snaps = [...o.processes, ...o.hubs.filter((h): h is ProcessSnapshot => !('error' in h))];
    // Forget processes that are gone (restarts mint new pids), so memory stays bounded.
    const present = new Set(snaps.map((s) => `${s.service}:${s.hostname}:${s.pid}`));
    for (const key of Object.keys(mem.lastCounters)) if (!present.has(key)) delete mem.lastCounters[key];

    // ── Process-level errors (lib/perf/process-guards.ts counters) ────────────
    const rejections = pushWindow(
      mem,
      'rejections',
      counterDelta(mem, snaps, (s) => s.counters['process.unhandled_rejection'] ?? 0, 'rej'),
      10,
    );
    const uncaught = pushWindow(
      mem,
      'uncaught',
      counterDelta(mem, snaps, (s) => s.counters['process.uncaught_exception'] ?? 0, 'unc'),
      10,
    );
    const poolErrors = pushWindow(
      mem,
      'poolErrors',
      counterDelta(mem, snaps, (s) => s.counters['db.pool_error'] ?? 0, 'pool'),
      10,
    );
    out.push({
      id: 'B14',
      sev: 3,
      title: 'Process errors spiking',
      active: rejections > 20 || uncaught > 0 || poolErrors > 10,
      detail: `Last 10m: ${rejections} unhandled rejections, ${uncaught} uncaught exceptions, ${poolErrors} DB pool errors. Search logs for "unhandled_rejection" / "uncaught_exception" / "db_pool_error".`,
      forChecks: 1,
      clearChecks: 10,
    });

    // ── DB pool saturation (web workers) ──────────────────────────────────────
    const waiting = o.cluster.gauges['db.pool.waiting'];
    if (waiting !== undefined) {
      out.push({
        id: 'A06',
        instance: 'pool',
        sev: 2,
        title: 'Web DB pool saturated',
        active: waiting >= 5,
        detail: `${waiting} requests waiting for a database connection across web workers. Threshold: >=5 for 2m.`,
        forChecks: 2,
        clearChecks: 2,
      });
    }

    // ── Stripe webhook failures ───────────────────────────────────────────────
    // 5xx means our handler is broken; 4xx is usually a bad signature, which an
    // internet scanner POSTing to the public URL produces too, so it takes a
    // sustained burst (a wrong signing secret fails every real event) to page.
    const webOnly = o.processes.filter((s) => s.service === 'web');
    const stripeRoute = (s: ProcessSnapshot) => s.routes.find((x) => x.route === STRIPE_WEBHOOK_ROUTE);
    const stripe5xx = pushWindow(mem, 'stripe5xx', counterDelta(mem, webOnly, (s) => stripeRoute(s)?.errors5xx ?? 0, 'stripe5xx'), 15);
    const stripe4xx = pushWindow(mem, 'stripe4xx', counterDelta(mem, webOnly, (s) => stripeRoute(s)?.errors4xx ?? 0, 'stripe4xx'), 15);
    out.push({
      id: 'A17',
      sev: 2,
      title: 'Stripe webhook failing',
      active: stripe5xx > 3 || stripe4xx > 10,
      detail: `${stripe5xx} server errors (5xx) and ${stripe4xx} rejections (4xx) on ${STRIPE_WEBHOOK_ROUTE} in the last 15m. Stripe retries, then disables the endpoint — check its delivery log. Threshold: >3 5xx or >10 4xx.`,
      forChecks: 1,
      clearChecks: 15,
    });
  }

  // ── Postgres connections ───────────────────────────────────────────────────
  if (input.db && input.db.maxConnections > 0) {
    const used = pct(input.db.backends, input.db.maxConnections);
    out.push({
      id: 'A06',
      instance: 'connections',
      sev: 2,
      title: 'Postgres connections near the limit',
      active: used > 85,
      detail: `${input.db.backends} of max_connections ${input.db.maxConnections} in use (${round(used)}%). Threshold: >85% for 3m.`,
      forChecks: 3,
      clearChecks: 2,
    });
  }

  // ── pg-boss queues ─────────────────────────────────────────────────────────
  if (input.queues) {
    for (const q of input.queues) {
      const prev = mem.lastFailed[q.name];
      mem.lastFailed[q.name] = q.failedCount;
      // failedCount is a retained rolling count, so it can drop as old rows age out.
      const fresh = prev === undefined ? 0 : Math.max(0, q.failedCount - prev);
      const recent = pushWindow(mem, `failed:${q.name}`, fresh, 15);
      const money = q.name.startsWith(MONEY_QUEUE_PREFIX);
      out.push({
        id: money ? 'A15' : 'B13',
        instance: q.name,
        sev: money ? 2 : 3,
        title: money ? `Economy job failing: ${q.name}` : `Background job failing: ${q.name}`,
        active: money ? recent > 0 : recent >= 5,
        detail:
          `${recent} new failed job(s) in ${q.name} in the last 15m (${q.failedCount} retained). ${money ? 'Coins/gifts may not have been applied.' : ''}`.trim(),
        forChecks: 1,
        clearChecks: 15,
      });
      out.push({
        id: 'B13',
        instance: `${q.name}:backlog`,
        sev: 3,
        title: `Job backlog: ${q.name}`,
        active: q.readyCount > 500,
        detail: `${q.readyCount} jobs ready but not picked up in ${q.name}. Threshold: >500 for 15m — is the jobs worker running?`,
        forChecks: 15,
        clearChecks: 3,
      });
    }
  }

  // ── Outbox (webhooks / notifications delivery) ─────────────────────────────
  if (input.outboxOldestPendingMs !== null) {
    out.push({
      id: 'A15',
      instance: 'outbox',
      sev: 2,
      title: 'Outbox delivery stuck',
      active: input.outboxOldestPendingMs > 10 * 60_000,
      detail: `Oldest undelivered outbox event is ${Math.round(input.outboxOldestPendingMs / 60_000)}m old. Threshold: >10m.`,
      forChecks: 2,
      clearChecks: 2,
    });
  }

  // ── Blind checks ───────────────────────────────────────────────────────────
  // A source that cannot be read makes its rules go silent (they hold state), so
  // without this a broken database or Redis path would look like a quiet system.
  for (const [source, streak] of Object.entries(input.blind ?? {})) {
    out.push({
      id: 'B17',
      instance: source,
      sev: 3,
      title: `On-call checks blind: ${source}`,
      active: streak >= BLIND_AFTER_CHECKS,
      detail: `Could not read "${source}" for ${streak} consecutive checks, so the alarms that depend on it are not being evaluated. See docs/runbooks/oncall/B17.md.`,
      forChecks: 1,
      clearChecks: 2,
    });
  }

  return out;
}

export interface Transition {
  state: 'firing' | 'resolved';
  condition: Condition;
}

interface Track {
  streakOn: number;
  streakOff: number;
  firing: boolean;
  lastSentAt: number;
}

/** Turns per-check conditions into debounced fire/resolve transitions. */
export class Debouncer {
  private tracks = new Map<string, Track>();

  static key(c: Pick<Condition, 'id' | 'instance'>): string {
    return c.instance ? `${c.id}:${c.instance}` : c.id;
  }

  step(conditions: Condition[], now: number): Transition[] {
    const out: Transition[] = [];
    for (const c of conditions) {
      const key = Debouncer.key(c);
      const t = this.tracks.get(key) ?? {
        streakOn: 0,
        streakOff: 0,
        firing: false,
        lastSentAt: 0,
      };
      if (c.active) {
        t.streakOn += 1;
        t.streakOff = 0;
      } else {
        t.streakOff += 1;
        t.streakOn = 0;
      }
      if (!t.firing && t.streakOn >= c.forChecks) {
        t.firing = true;
        t.lastSentAt = now;
        out.push({
          state: 'firing',
          condition: c,
        });
      } else if (t.firing && t.streakOff >= c.clearChecks) {
        t.firing = false;
        t.lastSentAt = now;
        out.push({
          state: 'resolved',
          condition: c,
        });
      } else if (t.firing && now - t.lastSentAt >= REFRESH_MS) {
        t.lastSentAt = now;
        out.push({
          state: 'firing',
          condition: c,
        });
      }
      this.tracks.set(key, t);
    }
    return out;
  }

  /**
   * Adopt alarms the watchdog already shows as firing for this sender, after a
   * restart wiped this memory. Without it, an alarm that cleared while the
   * worker was down would never resolve (the debouncer would believe it was
   * never firing) and the watchdog would keep re-paging. lastSentAt = 0 makes a
   * still-active one refresh on the next check.
   */
  seedFiring(keys: string[]): void {
    for (const key of keys) {
      const t = this.tracks.get(key);
      if (t) {
        t.firing = true;
        t.lastSentAt = 0;
      } else {
        this.tracks.set(key, { streakOn: 0, streakOff: 0, firing: true, lastSentAt: 0 });
      }
    }
  }

  /** Mark a transition as not delivered so the next check retries it. */
  undo(tr: Transition): void {
    const t = this.tracks.get(Debouncer.key(tr.condition));
    if (!t) return;
    if (tr.state === 'firing') {
      t.firing = false;
    } else {
      t.firing = true;
    }
    t.lastSentAt = 0;
  }
}
