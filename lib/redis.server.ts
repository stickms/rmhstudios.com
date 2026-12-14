/**
 * Optional Redis backplane (server-only).
 *
 * Provides cross-instance pub/sub, a rate-limit primitive, and a tiny cache
 * helper. Entirely optional: when `REDIS_URL` is unset (or Redis is
 * unreachable) every helper degrades to a no-op/null so callers fall back to
 * their in-process behaviour. This is what makes SSE, rate limits, and the
 * ranking cache correct across multiple instances without becoming a hard
 * dependency for single-instance / local dev.
 *
 * Cache vs. state split (rewrite R0-T2). `REDIS_URL` is the CACHE plane — it is
 * evictable (`allkeys-lru`), so pub/sub transport and cache reads/writes
 * (redisGetJSON/SetJSON/Del) live here. `REDIS_STATE_URL`, when set, is a
 * separate durable plane (`noeviction` + AOF) for keys we cannot afford to lose
 * to eviction: rate-limit counters, the view/counter buffers, presence sets,
 * and dirty-set drains. When `REDIS_STATE_URL` is unset the state helpers reuse
 * the main connection, so behaviour is byte-identical to before this split —
 * the second plane is opt-in via config + the `redis-state` compose service.
 */

import Redis from 'ioredis';

const URL = process.env.REDIS_URL || process.env.REDIS_CONNECTION_STRING;
const STATE_URL = process.env.REDIS_STATE_URL;

let publisher: Redis | null = null;
let subscriber: Redis | null = null;
// Durable-state plane. Equals `publisher` unless REDIS_STATE_URL points
// elsewhere, in which case it's a dedicated connection to the noeviction Redis.
let statePublisher: Redis | null = null;
let initialized = false;

// channel -> local handlers fed by the shared subscriber connection.
const channelHandlers = new Map<string, Set<(data: unknown) => void>>();

/**
 * Lua scripts registered once per state-plane connection with `defineCommand`.
 * ioredis then sends EVALSHA (script body only on the first call / after a
 * SCRIPT FLUSH, via automatic NOSCRIPT fallback) instead of shipping the full
 * script text with EVAL on every call.
 */
type StateCommands = {
  rmhRateLimit(key: string, windowMs: string): Promise<[number, number]>;
  rmhIncrByTtl(key: string, by: string, ttlMs: string): Promise<number>;
  rmhIncrBySadd(
    counterKey: string,
    setKey: string,
    by: string,
    ttlMs: string,
    member: string,
  ): Promise<number>;
  rmhPaceSlot(key: string, gapMs: string, maxWaitMs: string): Promise<number>;
  rmhLeaseAcquire(key: string, token: string, limit: string, ttlMs: string): Promise<number>;
  rmhDelIfValue(key: string, value: string): Promise<number>;
  rmhMinTtl(key: string, value: string, ttlMs: string): Promise<number>;
  rmhReserve(
    spentKey: string,
    laneKey: string,
    hourKey: string,
    price: string,
    spentMax: string,
    laneMax: string,
    hourMax: string,
    keepMs: string,
    hourKeepMs: string,
  ): Promise<number>;
};

/**
 * A pacing slot shared by every process: the next moment a request to one upstream may leave. The stored value is
 * the earliest free slot (epoch ms, from the server's TIME, so process clocks never disagree). Returns the wait in ms,
 * or -1 when that wait would pass `maxWaitMs` (nothing is reserved then).
 */
const PACE_SLOT_LUA = `
local t = redis.call('TIME')
local now = tonumber(t[1]) * 1000 + math.floor(tonumber(t[2]) / 1000)
local stored = tonumber(redis.call('GET', KEYS[1]) or '0')
local slot = math.max(now, stored)
local wait = slot - now
if wait > tonumber(ARGV[2]) then return -1 end
local gap = tonumber(ARGV[1])
redis.call('SET', KEYS[1], tostring(slot + gap), 'PX', gap + wait + 1000)
return wait
`;

/**
 * A lease in a sorted set scored by expiry: drop expired members, then add the token when fewer than `limit` hold
 * one. Returns 1 when the token holds a lease, 0 when every lease is taken. Bounds concurrent requests to an upstream
 * across processes, and a process that dies frees its lease when the TTL passes.
 */
const LEASE_ACQUIRE_LUA = `
local t = redis.call('TIME')
local now = tonumber(t[1]) * 1000 + math.floor(tonumber(t[2]) / 1000)
redis.call('ZREMRANGEBYSCORE', KEYS[1], '-inf', now)
if redis.call('ZCARD', KEYS[1]) >= tonumber(ARGV[2]) then return 0 end
local ttl = tonumber(ARGV[3])
redis.call('ZADD', KEYS[1], now + ttl, ARGV[1])
redis.call('PEXPIRE', KEYS[1], ttl + 1000)
return 1
`;

/** Delete a key only while it still holds this value, so a fill clears only its own marker. */
const DEL_IF_VALUE_LUA = `
if redis.call('GET', KEYS[1]) == ARGV[1] then return redis.call('DEL', KEYS[1]) end
return 0
`;

/** Keep the lower of the stored number and the new one; the TTL is set on the first write only. */
const MIN_TTL_LUA = `
local v = tonumber(ARGV[1])
local cur = redis.call('GET', KEYS[1])
if not cur then
  redis.call('SET', KEYS[1], ARGV[1], 'PX', tonumber(ARGV[2]))
  return v
end
if v < tonumber(cur) then
  redis.call('SET', KEYS[1], ARGV[1], 'KEEPTTL')
  return v
end
return tonumber(cur)
`;

/**
 * Reserve a paid call's price against three counters (day total, lane, lane this hour) in one step: refuse when the
 * day total is already past `spentMax` (-1), or the lane or hour total plus the price would pass its bound (-2, -3),
 * else add the price to all three and return 1. A negative bound means none. TTLs are stamped on first touch.
 */
const RESERVE_LUA = `
local price = tonumber(ARGV[1])
local spent = tonumber(redis.call('GET', KEYS[1]) or '0')
local lane = tonumber(redis.call('GET', KEYS[2]) or '0')
local hour = tonumber(redis.call('GET', KEYS[3]) or '0')
local spentMax = tonumber(ARGV[2])
local laneMax = tonumber(ARGV[3])
local hourMax = tonumber(ARGV[4])
if spentMax >= 0 and spent > spentMax then return -1 end
if laneMax >= 0 and lane + price > laneMax then return -2 end
if hourMax >= 0 and hour + price > hourMax then return -3 end
for i, k in ipairs(KEYS) do
  local n = redis.call('INCRBY', k, price)
  if n == price then
    local ttl = ARGV[5]
    if i == 3 then ttl = ARGV[6] end
    redis.call('PEXPIRE', k, tonumber(ttl))
  end
end
return 1
`;

/** INCRBY, stamping the TTL only on first touch (result == by) — one round trip. */
const INCRBY_TTL_LUA = `
local n = redis.call('INCRBY', KEYS[1], ARGV[1])
if n == tonumber(ARGV[1]) and tonumber(ARGV[2]) > 0 then
  redis.call('PEXPIRE', KEYS[1], tonumber(ARGV[2]))
end
return n
`;

/**
 * INCRBY (+first-touch TTL) and SADD a member to a dirty set, atomically.
 * Two keys, so on Redis Cluster they would need a shared hash tag (CROSSSLOT
 * otherwise) — the call then fails and callers take their non-Redis fallback.
 */
const INCRBY_SADD_LUA = `
local n = redis.call('INCRBY', KEYS[1], ARGV[1])
if n == tonumber(ARGV[1]) and tonumber(ARGV[2]) > 0 then
  redis.call('PEXPIRE', KEYS[1], tonumber(ARGV[2]))
end
redis.call('SADD', KEYS[2], ARGV[3])
return n
`;

function defineStateCommands(client: Redis): void {
  client.defineCommand('rmhRateLimit', { numberOfKeys: 1, lua: RATE_LIMIT_LUA });
  client.defineCommand('rmhIncrByTtl', { numberOfKeys: 1, lua: INCRBY_TTL_LUA });
  client.defineCommand('rmhIncrBySadd', { numberOfKeys: 2, lua: INCRBY_SADD_LUA });
  client.defineCommand('rmhPaceSlot', { numberOfKeys: 1, lua: PACE_SLOT_LUA });
  client.defineCommand('rmhLeaseAcquire', { numberOfKeys: 1, lua: LEASE_ACQUIRE_LUA });
  client.defineCommand('rmhDelIfValue', { numberOfKeys: 1, lua: DEL_IF_VALUE_LUA });
  client.defineCommand('rmhMinTtl', { numberOfKeys: 1, lua: MIN_TTL_LUA });
  client.defineCommand('rmhReserve', { numberOfKeys: 3, lua: RESERVE_LUA });
}

function stateCommands(client: Redis): StateCommands {
  return client as unknown as StateCommands;
}

function init(): void {
  if (initialized) return;
  initialized = true;
  if (!URL) return;

  try {
    const opts = {
      // Pin RESP2. ioredis 6 made RESP3 the default, which changes the SHAPE of
      // some replies (map-typed responses arrive as objects rather than flat
      // field/value arrays). Every consumer in this file — the rate-limit
      // counters, the view/counter buffers, the presence sets and the dirty-set
      // drains — was written against RESP2, and a reshaped reply there is a
      // silent wrong answer rather than a crash. Staying on 2 makes the ioredis
      // 6 upgrade a no-op at the protocol level; moving to RESP3 is its own
      // change, with the reply parsing audited command by command.
      protocol: 2 as const,
      // Cap reconnect/backoff so a Redis outage never wedges a request path.
      maxRetriesPerRequest: 2,
      retryStrategy: (times: number) => Math.min(times * 200, 2000),
      lazyConnect: false,
      // Bound the TCP connect so an unroutable or misconfigured host fails fast
      // instead of sitting in ioredis's 10s default.
      connectTimeout: 2000,
      // REJECT commands while disconnected instead of buffering them. ioredis
      // defaults this to true, which queues commands until a connection is
      // (re)established — and because retryStrategy above ALWAYS returns a delay
      // (it never returns null to stop retrying), the client reconnects forever,
      // so a queued command never settles. The `try/catch -> return null` in
      // redisGetJSON/redisSetJSON then never runs and the caller's await hangs
      // instead of degrading, which defeats this module's "entirely optional"
      // contract (see the file docblock).
      //
      // Observed in production: with Redis unreachable, the anonymous homepage
      // fanned out ~40 L2 reads via getUserDisplayMap and blocked ~28s, while
      // Postgres sat idle and every route that skips Redis (/login, /api/health)
      // served in ~50ms. Failing the command fast makes those reads a cache miss
      // that falls through to Postgres, which is the intended degraded path.
      enableOfflineQueue: false,
    };
    publisher = new Redis(URL, opts);
    // The subscriber is NOT a request-path connection: it holds long-lived
    // channel subscriptions that ioredis re-issues automatically on reconnect.
    // Keep ITS offline queue enabled so a subscribe() issued while the link is
    // down is replayed rather than rejected — otherwise a transient blip would
    // silently drop this process's SSE fan-out. Only the command planes below
    // (publisher / statePublisher) need to fail fast.
    subscriber = publisher.duplicate({ enableOfflineQueue: true });

    // Durable-state plane: a dedicated connection only when REDIS_STATE_URL is
    // set AND differs from the cache URL; otherwise reuse `publisher` so nothing
    // changes for single-Redis deployments.
    if (STATE_URL && STATE_URL !== URL) {
      statePublisher = new Redis(STATE_URL, opts);
      statePublisher.on('error', (e) => console.error('[redis] state error:', e?.message));
    } else {
      statePublisher = publisher;
    }

    defineStateCommands(statePublisher);

    publisher.on('error', (e) => console.error('[redis] publisher error:', e?.message));
    subscriber.on('error', (e) => console.error('[redis] subscriber error:', e?.message));

    subscriber.on('message', (channel: string, message: string) => {
      const set = channelHandlers.get(channel);
      if (!set || set.size === 0) return;
      let data: unknown;
      try {
        data = JSON.parse(message);
      } catch {
        return;
      }
      for (const handler of set) {
        try {
          handler(data);
        } catch (err) {
          console.error('[redis] handler threw:', err);
        }
      }
    });
  } catch (err) {
    console.error('[redis] init failed; falling back to in-process:', err);
    publisher = null;
    subscriber = null;
    statePublisher = null;
  }
}

/** True when a Redis backplane is configured and clients were created. */
export function redisEnabled(): boolean {
  init();
  return !!publisher && !!subscriber;
}

/**
 * Publish a JSON message to a channel. Returns false (so callers can fall back
 * to local delivery) when Redis isn't available.
 */
export function redisPublish(channel: string, data: unknown): boolean {
  init();
  if (!publisher) return false;
  publisher
    .publish(channel, JSON.stringify(data))
    .catch((e) => console.error('[redis] publish failed:', e?.message));
  return true;
}

/**
 * Subscribe a handler to a channel. Multiple handlers share a single Redis
 * SUBSCRIBE (ref-counted); the returned function unsubscribes that handler.
 */
export function redisSubscribe(channel: string, handler: (data: unknown) => void): () => void {
  init();
  if (!subscriber) return () => {};

  let set = channelHandlers.get(channel);
  if (!set) {
    set = new Set();
    channelHandlers.set(channel, set);
    subscriber
      .subscribe(channel)
      .catch((e) => console.error('[redis] subscribe failed:', e?.message));
  }
  set.add(handler);

  return () => {
    const s = channelHandlers.get(channel);
    if (!s) return;
    s.delete(handler);
    if (s.size === 0) {
      channelHandlers.delete(channel);
      subscriber?.unsubscribe(channel).catch(() => {});
    }
  };
}

/**
 * Fixed-window limiter as one atomic script: INCR the counter, stamp the window
 * TTL only on the first hit (count == 1), and return the new count plus the
 * remaining TTL in a single round-trip. Replaces the old INCR → PEXPIRE → PTTL
 * sequence (3 sequential awaits, and a race window where the key could persist
 * with no expiry if a request died between INCR and PEXPIRE).
 */
const RATE_LIMIT_LUA = `
local count = redis.call('INCR', KEYS[1])
if count == 1 then
  redis.call('PEXPIRE', KEYS[1], tonumber(ARGV[1]))
end
return {count, redis.call('PTTL', KEYS[1])}
`;

/**
 * Atomic fixed-window rate limit backed by Redis (shared across instances).
 * Returns null when Redis is unavailable so the caller can fall back to the
 * in-process limiter.
 */
export async function redisRateLimit(
  key: string,
  limit: number,
  windowMs: number,
): Promise<{
  allowed: boolean;
  retryAfter: number;
  limit: number;
  remaining: number;
  reset: number;
} | null> {
  init();
  if (!statePublisher) return null;
  try {
    const k = `rl:${key}`;
    // Single round-trip: INCR, set the window TTL on the first hit only, and
    // read the remaining TTL back — atomically, so concurrent requests can't
    // race between the INCR and the PEXPIRE and leave a key with no expiry.
    // perf: registered via defineCommand, so this is EVALSHA, not EVAL.
    const res = await stateCommands(statePublisher).rmhRateLimit(k, String(windowMs));
    const count = Number(res[0]);
    const ttl = Number(res[1]);
    const reset = Date.now() + (ttl > 0 ? ttl : windowMs);
    if (count > limit) {
      return {
        allowed: false,
        retryAfter: Math.ceil((ttl > 0 ? ttl : windowMs) / 1000),
        limit,
        remaining: 0,
        reset,
      };
    }
    return { allowed: true, retryAfter: 0, limit, remaining: Math.max(0, limit - count), reset };
  } catch (e) {
    console.error('[redis] rate limit failed:', (e as Error)?.message);
    return null;
  }
}

/**
 * Wrap a key family in a Redis Cluster **hash tag**, e.g.
 * `hashTagged('user-display', id)` → `{user-display}:abc123`.
 *
 * Only the substring between the first `{` and the following `}` is hashed to a
 * slot, so every key in a family lands in the SAME slot. On a single instance
 * (what `docker-compose.yml` runs today) this is cosmetic; on a cluster it is
 * the difference between `MGET` working and `MGET` failing with CROSSSLOT for
 * any batch that spans more than one node. Tagging from the start is the cheap
 * half of that migration — see `redisCacheMGet` below.
 */
export function hashTagged(family: string, id: string): string {
  return `{${family}}:${id}`;
}

/** Parse one MGET/GET reply, treating anything unusable as "not cached". */
function parseCached<T>(raw: string | null): T | undefined {
  if (raw === null || raw === undefined) return undefined;
  try {
    return JSON.parse(raw) as T;
  } catch {
    // A poisoned entry (truncated write, a value written by an older schema) is
    // a MISS, never an exception: the caller's fallback is to consult the
    // origin, which is exactly the right answer for an entry we cannot read.
    return undefined;
  }
}

/**
 * Fetch many keys in ONE round trip (OPT-48).
 *
 * With a 1 ms RTT, 20 sequential `GET`s cost 20 ms of pure latency for work that
 * takes microseconds; one `MGET` costs ~1 ms. That latency, not Redis CPU, is
 * what makes a fanned-out cache read slower than the database it is meant to
 * spare — see the `getUserDisplayMap` note in this file's `enableOfflineQueue`
 * comment, where the anonymous homepage issued ~40 separate L2 reads.
 *
 * Returns a **same-length, positionally-aligned** array so callers can zip it
 * against their key list, with `undefined` for everything the cache cannot
 * supply: a miss, an unparseable entry, a failed command, or no Redis at all.
 * Collapsing those four is deliberate — for a read-through cache they all mean
 * "go to the origin". A caller that must tell "Redis is off" from "the key is
 * absent" wants `redisMGetJSON` instead, which signals the former with a null
 * array.
 *
 * **Cluster caveat:** `MGET` on a Redis Cluster requires every key in one hash
 * slot. Build keys with `hashTagged()` so a family co-locates; a batch mixing
 * families would fail with CROSSSLOT the day clustering appears.
 */
export async function redisCacheMGet<T>(keys: string[]): Promise<(T | undefined)[]> {
  init();
  if (!publisher || keys.length === 0) return keys.map(() => undefined);
  try {
    const raws = await publisher.mget(...keys);
    return raws.map((raw) => parseCached<T>(raw));
  } catch {
    return keys.map(() => undefined);
  }
}

/** Get a JSON value from the shared cache, or null. No-op when Redis is off. */
export async function redisGetJSON<T>(key: string): Promise<T | null> {
  init();
  if (!publisher) return null;
  try {
    const raw = await publisher.get(key);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

/**
 * Get many JSON values in one round trip. Returns null when Redis is off (so the
 * caller can tell "no Redis" from "all missing"); otherwise an array positionally
 * matching `keys`, with null for a miss or an unparseable value.
 *
 * Exists because the presence reader needs every listed friend's activity at
 * once: one MGET instead of one GET per friend.
 */
export async function redisMGetJSON<T>(keys: string[]): Promise<(T | null)[] | null> {
  init();
  if (!publisher) return null;
  if (keys.length === 0) return [];
  try {
    const raws = await publisher.mget(...keys);
    return raws.map((raw) => {
      if (!raw) return null;
      try {
        return JSON.parse(raw) as T;
      } catch {
        return null;
      }
    });
  } catch {
    return null;
  }
}

/**
 * Which of `members` are present in any of `bucketKeys`.
 *
 * Null when Redis is off, so a caller can fall back to its database path rather
 * than mistake an unavailable backplane for "nobody is online". One `SMISMEMBER`
 * per bucket regardless of how many members are being tested, which is what makes
 * "is each of these N users online" affordable.
 */
export async function redisPresenceFilter(
  bucketKeys: string[],
  members: string[],
): Promise<Set<string> | null> {
  init();
  if (!statePublisher) return null;
  const found = new Set<string>();
  if (members.length === 0 || bucketKeys.length === 0) return found;
  try {
    for (const bucket of bucketKeys) {
      const flags = await statePublisher.smismember(bucket, ...members);
      flags.forEach((flag, i) => {
        if (flag) found.add(members[i]!);
      });
    }
    return found;
  } catch {
    return null;
  }
}

/** Set a JSON value with a TTL (ms). No-op when Redis is off. */
export async function redisSetJSON(key: string, value: unknown, ttlMs: number): Promise<void> {
  init();
  if (!publisher) return;
  try {
    await publisher.set(key, JSON.stringify(value), 'PX', ttlMs);
  } catch {
    /* best-effort */
  }
}

/** Delete one or more keys. No-op when Redis is off. */
export async function redisDel(...keys: string[]): Promise<void> {
  init();
  if (!publisher || keys.length === 0) return;
  try {
    await publisher.del(...keys);
  } catch {
    /* best-effort */
  }
}

/**
 * Atomically add `by` to a counter and return the new value, setting a TTL on
 * first touch so orphaned counters self-expire. Returns null when Redis is off
 * so callers can fall back (e.g. write straight to Postgres).
 */
export async function redisIncrBy(key: string, by: number, ttlMs?: number): Promise<number | null> {
  init();
  if (!statePublisher) return null;
  try {
    // perf: INCRBY + first-touch PEXPIRE in one round trip (was up to two).
    return Number(
      await stateCommands(statePublisher).rmhIncrByTtl(key, String(by), String(ttlMs || 0)),
    );
  } catch {
    return null;
  }
}

/**
 * Presence: mark a member active in a time-bucketed set with a TTL, and count
 * distinct active members across the recent buckets. Used to compute an
 * "online now" count without hammering Postgres. No-op / null without Redis.
 */
export async function redisPresenceMark(
  member: string,
  bucketKey: string,
  ttlMs: number,
): Promise<boolean> {
  init();
  if (!statePublisher) return false;
  try {
    // perf: one pipelined round trip. A pipeline's per-command failures come back
    // in the results array rather than as a rejection, so check them.
    const results = await statePublisher
      .pipeline()
      .sadd(bucketKey, member)
      .pexpire(bucketKey, ttlMs)
      .exec();
    if (!results || results.some(([err]) => err)) return false;
    return true;
  } catch {
    return false;
  }
}

/**
 * INCRBY a counter (TTL on first touch) and SADD `member` to a dirty set in one
 * atomic round trip. Returns the new counter value, or null when Redis is off /
 * the call failed so the caller can fall back — the same contract as
 * `redisIncrBy`.
 */
export async function redisIncrByAndSadd(
  counterKey: string,
  by: number,
  ttlMs: number,
  setKey: string,
  member: string,
): Promise<number | null> {
  init();
  if (!statePublisher) return null;
  try {
    return Number(
      await stateCommands(statePublisher).rmhIncrBySadd(
        counterKey,
        setKey,
        String(by),
        String(ttlMs),
        member,
      ),
    );
  } catch {
    return null;
  }
}

/** Count distinct members across the given presence buckets. Null without Redis. */
export async function redisPresenceCount(bucketKeys: string[]): Promise<number | null> {
  init();
  if (!statePublisher || bucketKeys.length === 0) return null;
  try {
    if (bucketKeys.length === 1) return await statePublisher.scard(bucketKeys[0]!);
    // Only the cardinality is needed, so union in-memory (SUNION) rather than
    // materializing a temp key (SUNIONSTORE) that then needs a PEXPIRE and later
    // eviction — one command, no extra write, nothing to clean up.
    const members = await statePublisher.sunion(...bucketKeys);
    return members.length;
  } catch {
    return null;
  }
}

/**
 * Pop up to `max` members from a Redis set (used to drain buffered counter
 * keys for flushing). Returns [] without Redis. Uses SPOP which is atomic.
 */
export async function redisSpop(key: string, max: number): Promise<string[]> {
  init();
  if (!statePublisher) return [];
  try {
    const res = await statePublisher.spop(key, max);
    return Array.isArray(res) ? res : res ? [res] : [];
  } catch {
    return [];
  }
}

/** Add a member to a set (used to track which counters are dirty). No-op without Redis. */
export async function redisSadd(key: string, member: string): Promise<void> {
  init();
  if (!statePublisher) return;
  try {
    await statePublisher.sadd(key, member);
  } catch {
    /* best-effort */
  }
}

// ── state-plane helpers for paced, leased and accounted upstream calls (RMH Research's sources) ──────────────────

/**
 * Take the next pacing slot of `key`. Returns the ms to wait before sending, -1 when the wait would pass
 * `maxWaitMs`, or null when Redis is off or the call failed (the caller then paces in process).
 */
export async function redisPaceSlot(key: string, gapMs: number, maxWaitMs: number): Promise<number | null> {
  init();
  if (!statePublisher) return null;
  try {
    return Number(await stateCommands(statePublisher).rmhPaceSlot(key, String(gapMs), String(maxWaitMs)));
  } catch {
    return null;
  }
}

/** Try to hold one of `limit` leases on `key` for `ttlMs`. Null when Redis is off or the call failed. */
export async function redisLeaseAcquire(key: string, token: string, limit: number, ttlMs: number): Promise<boolean | null> {
  init();
  if (!statePublisher) return null;
  try {
    return Number(await stateCommands(statePublisher).rmhLeaseAcquire(key, token, String(limit), String(ttlMs))) === 1;
  } catch {
    return null;
  }
}

/** Give a lease back. Best effort: an unreleased lease expires with its TTL. */
export async function redisLeaseRelease(key: string, token: string): Promise<void> {
  init();
  if (!statePublisher) return;
  try {
    await statePublisher.zrem(key, token);
  } catch {
    /* best-effort */
  }
}

/** SET NX PX on the state plane: true when this call wrote the key, false when it was set, null without Redis. */
export async function redisStateSetNx(key: string, value: string, ttlMs: number): Promise<boolean | null> {
  init();
  if (!statePublisher) return null;
  try {
    return (await statePublisher.set(key, value, 'PX', ttlMs, 'NX')) === 'OK';
  } catch {
    return null;
  }
}

/** SET PX on the state plane. False when Redis is off or the write failed. */
export async function redisStateSet(key: string, value: string, ttlMs: number): Promise<boolean> {
  init();
  if (!statePublisher) return false;
  try {
    return (await statePublisher.set(key, value, 'PX', ttlMs)) === 'OK';
  } catch {
    return false;
  }
}

/** GET on the state plane. Null for a missing key, a failed read or no Redis. */
export async function redisStateGet(key: string): Promise<string | null> {
  init();
  if (!statePublisher) return null;
  try {
    return await statePublisher.get(key);
  } catch {
    return null;
  }
}

/** MGET on the state plane, positionally aligned with `keys`. Null when Redis is off or the read failed. */
export async function redisStateMGet(keys: string[]): Promise<(string | null)[] | null> {
  init();
  if (!statePublisher) return null;
  if (keys.length === 0) return [];
  try {
    return await statePublisher.mget(...keys);
  } catch {
    return null;
  }
}

/** Delete `key` only while it still holds `value`. Best effort. */
export async function redisStateDelIfValue(key: string, value: string): Promise<void> {
  init();
  if (!statePublisher) return;
  try {
    await stateCommands(statePublisher).rmhDelIfValue(key, value);
  } catch {
    /* best-effort */
  }
}

/** Keep the lower of the stored number and `value`, with `ttlMs` set on the first write. Best effort. */
export async function redisMinWithTtl(key: string, value: number, ttlMs: number): Promise<void> {
  init();
  if (!statePublisher) return;
  try {
    await stateCommands(statePublisher).rmhMinTtl(key, String(value), String(ttlMs));
  } catch {
    /* best-effort */
  }
}

/** The bounds and lifetimes of one `redisReserve` call; a null bound means none. */
export interface ReserveBounds {
  spentMax: number | null;
  laneMax: number | null;
  hourMax: number | null;
  keepMs: number;
  hourKeepMs: number;
}

/**
 * Atomically check a price against three counters' bounds and add it to all three (`RESERVE_LUA`). Returns 1 when
 * reserved, -1, -2 or -3 for the bound that refused it, or null when Redis is off or the call failed.
 */
export async function redisReserve(
  keys: { spent: string; lane: string; hour: string },
  price: number,
  bounds: ReserveBounds,
): Promise<number | null> {
  init();
  if (!statePublisher) return null;
  const bound = (n: number | null) => String(n == null ? -1 : Math.max(0, n));
  try {
    return Number(
      await stateCommands(statePublisher).rmhReserve(
        keys.spent,
        keys.lane,
        keys.hour,
        String(price),
        bound(bounds.spentMax),
        bound(bounds.laneMax),
        bound(bounds.hourMax),
        String(bounds.keepMs),
        String(bounds.hourKeepMs),
      ),
    );
  } catch {
    return null;
  }
}

/** GETDEL: atomically read and clear a key (drain a buffered counter). Null without Redis. */
export async function redisGetDel(key: string): Promise<string | null> {
  init();
  if (!statePublisher) return null;
  try {
    // GETDEL is available on Redis 6.2+ (prod runs 7.4).
    return await statePublisher.getdel(key);
  } catch {
    return null;
  }
}

/* ─── Admin-time diagnostics (the performance page) ──────────────────────────
 *
 * Nothing below is on a request path: the admin performance endpoint calls these
 * once per refresh. They share the existing connections and, like the helpers
 * above, answer null / [] rather than throw when Redis is off or unreachable.
 */

/** Which connection to ask: the evictable cache plane or the durable state plane. */
export type RedisPlane = 'cache' | 'state';

/**
 * True when a state-plane connection is configured, reachable or not. Tells "Redis is off" (pace in process) apart
 * from "Redis failed just now" (a helper answered null although a connection exists).
 */
export function redisStateConfigured(): boolean {
  init();
  return !!statePublisher;
}

/** True when `REDIS_STATE_URL` points at a different Redis than the cache plane. */
export function redisPlanesDistinct(): boolean {
  init();
  return !!statePublisher && !!publisher && statePublisher !== publisher;
}

function planeClient(plane: RedisPlane): Redis | null {
  init();
  return plane === 'state' ? statePublisher : publisher;
}

/** Round-trip latency of one PING in milliseconds, or null when unreachable. */
export async function redisPing(plane: RedisPlane = 'cache'): Promise<number | null> {
  const client = planeClient(plane);
  if (!client) return null;
  try {
    const started = performance.now();
    await client.ping();
    return Math.round((performance.now() - started) * 100) / 100;
  } catch {
    return null;
  }
}

/** The INFO fields worth showing; everything else in INFO is noise for this page. */
const INFO_FIELDS = [
  'redis_version',
  'uptime_in_seconds',
  'connected_clients',
  'blocked_clients',
  'used_memory',
  'used_memory_human',
  'used_memory_peak_human',
  'maxmemory',
  'maxmemory_human',
  'maxmemory_policy',
  'mem_fragmentation_ratio',
  'evicted_keys',
  'expired_keys',
  'keyspace_hits',
  'keyspace_misses',
  'instantaneous_ops_per_sec',
  'total_commands_processed',
  'rejected_connections',
] as const;

/**
 * Parsed subset of `INFO` for one plane, plus the total key count across
 * databases (summed from the `# Keyspace` section). Null when unreachable.
 */
export async function redisInfo(
  plane: RedisPlane = 'cache',
): Promise<Record<string, string | number> | null> {
  const client = planeClient(plane);
  if (!client) return null;
  try {
    const text = await client.info();
    const wanted = new Set<string>(INFO_FIELDS);
    const out: Record<string, string | number> = {};
    let keys = 0;
    for (const line of text.split('\r\n')) {
      const sep = line.indexOf(':');
      if (sep < 0) continue;
      const name = line.slice(0, sep);
      const value = line.slice(sep + 1);
      if (wanted.has(name)) {
        const n = Number(value);
        out[name] = value !== '' && Number.isFinite(n) ? n : value;
      } else if (/^db\d+$/.test(name)) {
        keys += Number(/keys=(\d+)/.exec(value)?.[1] ?? 0);
      }
    }
    out.keys = keys;
    return out;
  } catch {
    return null;
  }
}

/** Hard ceiling on keys one scan returns, whatever the caller asks for. */
const SCAN_MAX_KEYS = 200;

/**
 * `SCAN MATCH <prefix>*` then one `MGET`, returning the parsed JSON values with
 * their keys. Bounded to 200 keys (and a fixed number of SCAN round trips) so a
 * large keyspace cannot turn an admin refresh into a long Redis command. This is
 * how the performance endpoint collects the per-process snapshots every web
 * worker publishes (`perf:proc:*`).
 */
export async function redisScanJSON<T>(
  prefix: string,
  limit = SCAN_MAX_KEYS,
): Promise<Array<{ key: string; value: T }>> {
  init();
  if (!publisher) return [];
  const cap = Math.min(limit, SCAN_MAX_KEYS);
  try {
    // Escape glob metacharacters so the prefix is matched literally.
    const pattern = `${prefix.replace(/[\\*?[\]]/g, '\\$&')}*`;
    const keys = new Set<string>();
    let cursor = '0';
    for (let i = 0; i < 50 && keys.size < cap; i++) {
      const [next, batch] = await publisher.scan(cursor, 'MATCH', pattern, 'COUNT', 100);
      for (const k of batch) if (keys.size < cap) keys.add(k);
      cursor = next;
      if (cursor === '0') break;
    }
    if (keys.size === 0) return [];
    const list = [...keys];
    const raws = await publisher.mget(...list);
    const out: Array<{ key: string; value: T }> = [];
    raws.forEach((raw, i) => {
      if (!raw) return;
      try {
        out.push({ key: list[i]!, value: JSON.parse(raw) as T });
      } catch {
        /* a half-written or foreign value is skipped */
      }
    });
    return out;
  } catch {
    return [];
  }
}
