/*
 * RMH Studios service worker.
 *
 * /offline is one whole document with nothing else to load (web-rs/crates/server/src/standalone.rs), so what is
 * precached is all it needs.
 *
 * Deliberately conservative so it can never poison the app after a deploy:
 *  - Navigations are ALWAYS network-first; the cache is only a fallback for
 *    the /offline page when the network is unreachable.
 *  - Only content-addressed build assets (/assets/*, hashed filenames) are
 *    cached cache-first — they are immutable by construction.
 *  - Static images use stale-while-revalidate with a small LRU cap.
 *  - Everything else (API, auth, sockets, cross-origin) is untouched.
 *
 * Kill switch: deploy a new sw.js with KILL = true. The next activation
 * wipes every cache and unregisters this worker; pages fall back to the
 * network on their next load.
 */

// The POST/multipart share target (manifest `share_target`): stages shared files
// and redirects to /share?pending=<id>. See the header of that file.
importScripts('/sw-share-target.js');

const VERSION = 'v1';
const KILL = false;

const STATIC_CACHE = `rmh-static-${VERSION}`;
const IMAGE_CACHE = `rmh-images-${VERSION}`;
const OFFLINE_URL = '/offline';
const IMAGE_CACHE_LIMIT = 80;

/* ─── Build-asset pruning ─────────────────────────────────────────────────────
 *
 * Hashed build files are cached cache-first under one cache whose name never
 * changes (`rmh-static-v1`), and nothing ever removed one: every deploy's new
 * chunks were added beside the old ones, so a regular visitor's storage grew
 * with every release (low-bandwidth audit, 2026-11-18). `activate` cannot fix
 * that, because it runs only when this file changes, not per deploy. A deploy
 * shows up here as cache misses for new hashes, so the first miss in a worker's
 * lifetime prunes: build files cached more than ASSET_MAX_AGE_MS ago (by their
 * response's `Date`), then the oldest past ASSET_CACHE_LIMIT. A pruned file that
 * is still in use is simply fetched again on its next request.
 */
const ASSET_MAX_AGE_MS = 30 * 24 * 60 * 60 * 1000;
const ASSET_CACHE_LIMIT = 1500;
let assetsPrunedThisRun = false;

function isBuildAsset(pathname) {
  return pathname.startsWith('/assets/') || pathname.startsWith('/_build/');
}

/**
 * Which cached build files to delete. `entries` are `{ url, date }` in the cache's
 * insertion order (oldest first), `date` the response's `Date` in ms or NaN when
 * absent. Pure, so it is unit-tested (lib/__tests__/sw-outbox.test.ts).
 */
function assetsToPrune(entries, now) {
  const assets = entries.filter((e) => isBuildAsset(new URL(e.url).pathname));
  const expired = assets.filter((e) => Number.isFinite(e.date) && now - e.date > ASSET_MAX_AGE_MS);
  const gone = new Set(expired.map((e) => e.url));
  const left = assets.filter((e) => !gone.has(e.url));
  for (const e of left.slice(0, Math.max(0, left.length - ASSET_CACHE_LIMIT))) gone.add(e.url);
  return [...gone];
}

async function pruneBuildAssets() {
  if (assetsPrunedThisRun) return;
  assetsPrunedThisRun = true;
  try {
    const cache = await caches.open(STATIC_CACHE);
    const requests = await cache.keys();
    const entries = await Promise.all(
      requests.map(async (req) => {
        const res = await cache.match(req);
        return { url: req.url, date: Date.parse((res && res.headers.get('date')) || '') };
      })
    );
    await Promise.all(assetsToPrune(entries, Date.now()).map((url) => cache.delete(url)));
  } catch (_) {
    /* best effort: a failed prune leaves the cache as it was */
  }
}

/* ─── Offline write queue (B10) ────────────────────────────────────
 *
 * Writes made with no signal used to fail with a toast. They are now parked in
 * IndexedDB and replayed by Background Sync (or, where that does not exist, by
 * the page on its next load — see `lib/offline/outbox.ts`).
 *
 * Three rules keep this from being worse than the failure it replaces:
 *
 * 1. **Allowlist only.** Queueing is opt-in per endpoint and limited to
 *    CREATE-shaped writes. A toggle (like, bookmark, RSVP) must never be queued:
 *    replaying "flip it" an hour later is not the same request the user made.
 * 2. **No key, no queue.** A request without an `Idempotency-Key` header is
 *    passed straight through and allowed to fail. Replaying an unkeyed create
 *    after a partial success double-posts, and `defineHandler`'s `idempotent`
 *    replay is keyed on exactly that header.
 * 3. **Only network failure queues.** A 4xx/5xx is a real answer from the
 *    server and is handed back to the caller untouched.
 */
const OUTBOX_DB = 'rmh-outbox';
const OUTBOX_STORE = 'requests';
const OUTBOX_SYNC_TAG = 'rmh-outbox';
/** Entries older than this are dropped rather than posted into a stale context. */
const OUTBOX_MAX_AGE_MS = 24 * 60 * 60 * 1000;
/** Per-entry replay attempts before it is abandoned. */
const OUTBOX_MAX_ATTEMPTS = 8;

/** Paths whose POST bodies are safe to queue and replay. */
const QUEUEABLE = [/^\/api\/rmharks$/, /^\/api\/rmharks\/[^/]+\/comment$/];

/** Request headers worth carrying across a replay (auth rides the cookie). */
const REPLAYED_HEADERS = ['content-type', 'idempotency-key'];

/**
 * The id of the member who wrote a queued write, sent by the page
 * (`OUTBOX_AUTHOR_HEADER` in lib/offline/outbox.ts). Auth rides the cookie at
 * REPLAY time, so without it a post member A queued (or one kept after a 401)
 * would be published under member B's account once B signs in on the same
 * browser. Stored on the entry, never replayed to the server.
 */
const OUTBOX_AUTHOR_HEADER = 'x-rmh-outbox-author';
/** Better Auth's session read; the worker's own fetches never pass its fetch handler. */
const SESSION_URL = '/api/auth/get-session';

/* ─── App badge (OPT-65) ───────────────────────────────────────────────────
 *
 * The Badging API paints the unread count on the installed app's icon. The page
 * half is `hooks/useAppBadge.ts`; this half exists because a push can arrive with
 * the app closed, and a badge that only updates while the app is open is a
 * badge that is wrong exactly when someone looks at it.
 *
 * The worker keeps its own copy of the count in IndexedDB (separate DB from the
 * outbox, so the badge can never interfere with queued writes). It is a
 * baseline, not a source of truth: the page publishes the real count whenever
 * it is open (`RMH_BADGE_SET`), and a push either carries an authoritative
 * `badgeCount` or increments what we last knew.
 */
const BADGE_DB = 'rmh-badge';
const BADGE_STORE = 'state';
const BADGE_KEY = 'unread';
/** Past this the number is illegible on every platform; the OS caps it anyway. */
const BADGE_MAX = 999;

/**
 * The request the offline page is cached from: WITHOUT cookies.
 *
 * `/offline` is an ordinary SSR route under `__root`, whose loader serialises the
 * signed-in member (id, email, handle, admin flag) into the page. The Cache API
 * ignores the origin's `private, no-cache`, so a credentialed copy stayed on the
 * device after sign-out and was served to whoever next went offline in that
 * browser profile. Fetched without credentials, the stored page is always the
 * signed-out render (still in the browser's Accept-Language).
 */
function offlinePageRequest() {
  return new Request(OFFLINE_URL, { cache: 'reload', credentials: 'omit' });
}

/** Refresh the cached offline page from a credential-free fetch. Best effort. */
async function refreshOfflinePage() {
  try {
    const response = await fetch(offlinePageRequest());
    if (!response.ok) return;
    const cache = await caches.open(STATIC_CACHE);
    await cache.put(OFFLINE_URL, response);
  } catch (_) {
    /* keep whatever is cached */
  }
}

self.addEventListener('install', (event) => {
  event.waitUntil(
    (async () => {
      const cache = await caches.open(STATIC_CACHE);
      // Precache the offline fallback (best-effort — don't fail install).
      try {
        await cache.add(offlinePageRequest());
      } catch (_) {
        // An older worker cached a credentialed copy that may carry the previous
        // member's identity (see offlinePageRequest): never leave that one behind.
        await cache.delete(OFFLINE_URL).catch(() => {});
      }
      await self.skipWaiting();
    })()
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    (async () => {
      if (KILL) {
        const keys = await caches.keys();
        await Promise.all(keys.map((k) => caches.delete(k)));
        await self.registration.unregister();
        return;
      }
      // Drop caches from previous versions.
      const keep = new Set([STATIC_CACHE, IMAGE_CACHE]);
      const keys = await caches.keys();
      await Promise.all(keys.filter((k) => k.startsWith('rmh-') && !keep.has(k)).map((k) => caches.delete(k)));
      // Navigation preload: start the document request in parallel with the
      // worker's own boot, so a navigation that wakes a sleeping worker no longer
      // waits on that start-up (tens of ms on a phone) before the network fetch.
      // The fetch handler MUST then answer every GET navigation with
      // `preloadResponse` — a navigation the worker declines is requested a
      // second time, which would replay a one-time `/api/auth/*` link.
      try {
        await self.registration.navigationPreload?.enable();
      } catch (_) {
        /* unsupported (older Safari): navigations simply fetch after boot */
      }
      await self.clients.claim();
    })()
  );
});

/* ─── Outbox storage ───────────────────────────────────────────────────────── */

function openOutbox() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(OUTBOX_DB, 1);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(OUTBOX_STORE)) {
        db.createObjectStore(OUTBOX_STORE, { keyPath: 'id', autoIncrement: true });
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

function outboxTx(db, mode, run) {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(OUTBOX_STORE, mode);
    const store = tx.objectStore(OUTBOX_STORE);
    let result;
    try {
      result = run(store);
    } catch (err) {
      reject(err);
      return;
    }
    tx.oncomplete = () => resolve(result && result.__req ? result.__req.result : result);
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });
}

async function outboxAll() {
  const db = await openOutbox();
  try {
    const rows = await outboxTx(db, 'readonly', (store) => ({ __req: store.getAll() }));
    return Array.isArray(rows) ? rows : [];
  } finally {
    db.close();
  }
}

async function outboxPut(entry) {
  const db = await openOutbox();
  try {
    return await outboxTx(db, 'readwrite', (store) => ({ __req: store.put(entry) }));
  } finally {
    db.close();
  }
}

async function outboxDelete(id) {
  const db = await openOutbox();
  try {
    await outboxTx(db, 'readwrite', (store) => {
      store.delete(id);
    });
  } finally {
    db.close();
  }
}

async function outboxCount() {
  const db = await openOutbox();
  try {
    const n = await outboxTx(db, 'readonly', (store) => ({ __req: store.count() }));
    return typeof n === 'number' ? n : 0;
  } finally {
    db.close();
  }
}

/* ─── Badge storage ────────────────────────────────────────────────────────
 *
 * Its own database on purpose. Bumping the outbox DB's version to add a store
 * would run an upgrade on every installed client that has queued writes, and a
 * cosmetic counter is not worth putting a migration in front of a user's
 * unsent post.
 */

function openBadgeDb() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(BADGE_DB, 1);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(BADGE_STORE)) db.createObjectStore(BADGE_STORE);
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

function badgeTx(db, mode, run) {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(BADGE_STORE, mode);
    const store = tx.objectStore(BADGE_STORE);
    let result;
    try {
      result = run(store);
    } catch (err) {
      reject(err);
      return;
    }
    tx.oncomplete = () => resolve(result && result.__req ? result.__req.result : result);
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });
}

/** Last count we know about. 0 when unknown — never a guess. */
async function readBadgeCount() {
  const db = await openBadgeDb();
  try {
    const value = await badgeTx(db, 'readonly', (store) => ({ __req: store.get(BADGE_KEY) }));
    return typeof value === 'number' && value > 0 ? value : 0;
  } finally {
    db.close();
  }
}

async function writeBadgeCount(count) {
  const db = await openBadgeDb();
  try {
    await badgeTx(db, 'readwrite', (store) => {
      store.put(count, BADGE_KEY);
    });
  } finally {
    db.close();
  }
}

/**
 * Paint (or clear) the icon badge.
 *
 * Clearing at zero is the half that matters: a badge nobody can clear is worse
 * than no badge, because it stops meaning anything. Absent API (Firefox, Safari
 * on macOS, any non-installed context) is a silent no-op so callers never
 * branch on support.
 */
function applyBadge(count) {
  try {
    const result =
      count > 0
        ? navigator.setAppBadge && navigator.setAppBadge(count)
        : navigator.clearAppBadge && navigator.clearAppBadge();
    if (result && typeof result.catch === 'function') result.catch(() => {});
  } catch (_) {
    // Badging blocked by policy — cosmetic, never worth an exception.
  }
}

/** Store and paint a count. Never throws: the badge is never the point. */
async function setBadge(count) {
  const safe = Number.isFinite(count) && count > 0 ? Math.min(Math.floor(count), BADGE_MAX) : 0;
  await writeBadgeCount(safe).catch(() => {});
  applyBadge(safe);
}

/**
 * Move the badge for one incoming push.
 *
 * `badgeCount` in the payload wins when the server sends one — that is the only
 * number that is actually right. Until it does (see the follow-up on
 * `PushPayload`), a push with the app closed means one more thing to read, so
 * the stored baseline is incremented. The page overwrites both with the real
 * count the moment it opens.
 */
async function bumpBadge(payload) {
  try {
    const explicit = payload && payload.badgeCount;
    if (typeof explicit === 'number' && Number.isFinite(explicit) && explicit >= 0) {
      await setBadge(explicit);
      return;
    }
    await setBadge((await readBadgeCount()) + 1);
  } catch (_) {
    // IndexedDB unavailable (private mode) — the notification still shows.
  }
}

/** Tell every open tab what the queue is doing, so it can be shown, not guessed. */
async function notifyClients(message) {
  const pending = await outboxCount().catch(() => 0);
  const clientList = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
  for (const client of clientList) {
    client.postMessage({ ...message, pending });
  }
}

/** Snapshot a request (body included) into the queue. */
async function enqueue(request) {
  const headers = {};
  for (const name of REPLAYED_HEADERS) {
    const value = request.headers.get(name);
    if (value) headers[name] = value;
  }
  const entry = {
    url: request.url,
    method: request.method,
    headers,
    body: await request.clone().text(),
    idempotencyKey: headers['idempotency-key'] || null,
    author: request.headers.get(OUTBOX_AUTHOR_HEADER) || null,
    createdAt: Date.now(),
    attempts: 0,
  };
  await outboxPut(entry);
  return entry;
}

/**
 * Who is signed in right now: a user id, `null` for nobody, or `undefined` when
 * it cannot be told (offline, an error). Only an id is ever acted on.
 */
async function currentViewerId() {
  try {
    const response = await fetch(SESSION_URL, { credentials: 'include', cache: 'no-store' });
    if (!response.ok) return undefined;
    const data = await response.json().catch(() => undefined);
    if (data === undefined) return undefined;
    const id = data && data.user && data.user.id;
    return typeof id === 'string' && id ? id : null;
  } catch (_) {
    return undefined;
  }
}

/**
 * Replay the queue oldest-first.
 *
 * Stops at the first network failure (still offline — the remaining entries stay
 * queued and the sync is retried by the browser). A 4xx that is not 408/429 is
 * the server's final answer, so the entry is dropped and the tabs are told:
 * silently retrying a rejected post forever is the failure mode this feature is
 * supposed to remove, not introduce.
 *
 * The one 4xx that is not final is **401**: it says the session died, not that
 * the write was refused. Those entries are kept and surfaced (see below).
 */
async function replayOutbox() {
  const entries = (await outboxAll().catch(() => [])).sort((a, b) => a.createdAt - b.createdAt);
  let stalled = false;
  // Asked once per drain, and only when an entry names its author.
  const viewer = entries.some((e) => e.author) ? await currentViewerId() : undefined;

  for (const entry of entries) {
    if (Date.now() - entry.createdAt > OUTBOX_MAX_AGE_MS) {
      await outboxDelete(entry.id);
      await notifyClients({
        type: 'RMH_OUTBOX_FAILED',
        key: entry.idempotencyKey,
        reason: 'expired',
      });
      continue;
    }

    // Written by another member than the one signed in now: never send it, or it
    // would be published as them. Dropped, so the previous member's text does not
    // stay on a shared device either. Signed out (`null`) falls through to the
    // POST, whose 401 keeps the entry for its author's next sign-in.
    if (entry.author && typeof viewer === 'string' && viewer !== entry.author) {
      await outboxDelete(entry.id);
      await notifyClients({
        type: 'RMH_OUTBOX_FAILED',
        key: entry.idempotencyKey,
        reason: 'rejected',
        status: 409,
      });
      continue;
    }

    let response;
    try {
      response = await fetch(entry.url, {
        method: entry.method,
        headers: entry.headers,
        body: entry.body,
        credentials: 'include',
      });
    } catch (_) {
      // Still no network. Leave this and everything after it queued.
      entry.attempts = (entry.attempts || 0) + 1;
      if (entry.attempts >= OUTBOX_MAX_ATTEMPTS) {
        await outboxDelete(entry.id);
        await notifyClients({
          type: 'RMH_OUTBOX_FAILED',
          key: entry.idempotencyKey,
          reason: 'unreachable',
        });
        continue;
      }
      await outboxPut(entry);
      stalled = true;
      break;
    }

    if (response.ok) {
      const body = await response.text().catch(() => '');
      await outboxDelete(entry.id);
      await notifyClients({ type: 'RMH_OUTBOX_SENT', key: entry.idempotencyKey, body });
      continue;
    }

    // 401 is not a verdict on the write, it is a verdict on the session — which
    // expired while the entry sat in the queue. Dropping it here would delete a
    // post the user actually wrote, so the entry stays put, the drain stops
    // (every entry behind it would 401 for the same reason) and the tabs are
    // told a sign-in is what unblocks it. Background Sync is deliberately NOT
    // asked to retry: no amount of retrying changes the answer, only signing in
    // does, and the replay on the next launch/`online` will pick this back up.
    if (response.status === 401) {
      entry.needsAuth = true;
      entry.blockedAt = Date.now();
      await outboxPut(entry);
      await notifyClients({
        type: 'RMH_OUTBOX_BLOCKED',
        key: entry.idempotencyKey,
        reason: 'auth',
      });
      break;
    }

    // 408/429 and 5xx are transient — keep the entry and try again later.
    if (response.status === 408 || response.status === 429 || response.status >= 500) {
      entry.attempts = (entry.attempts || 0) + 1;
      if (entry.attempts < OUTBOX_MAX_ATTEMPTS) {
        await outboxPut(entry);
        stalled = true;
        break;
      }
    }

    await outboxDelete(entry.id);
    await notifyClients({
      type: 'RMH_OUTBOX_FAILED',
      key: entry.idempotencyKey,
      reason: 'rejected',
      status: response.status,
    });
  }

  await notifyClients({ type: 'RMH_OUTBOX_STATE' });
  // Rejecting tells Background Sync to schedule another attempt.
  if (stalled) throw new Error('outbox still has queued writes');
}

/** Trim a cache to at most `limit` entries (oldest first). */
async function trimCache(cacheName, limit) {
  const cache = await caches.open(cacheName);
  const keys = await cache.keys();
  if (keys.length <= limit) return;
  await Promise.all(keys.slice(0, keys.length - limit).map((k) => cache.delete(k)));
}

self.addEventListener('fetch', (event) => {
  const { request } = event;

  // A share from the OS share sheet is a multipart POST to /share. It must be
  // caught before the outbox branch, which would let it reach the network as an
  // unhandled POST and lose the shared files.
  if (self.RMHShareTarget && self.RMHShareTarget.isShareTargetPost(request)) {
    event.respondWith(self.RMHShareTarget.handle(request));
    return;
  }

  // Queueable writes are handled before the GET-only gate below; everything
  // else about the caching strategy is untouched.
  if (request.method === 'POST') {
    const postUrl = new URL(request.url);
    if (postUrl.origin !== self.location.origin) return;
    if (!QUEUEABLE.some((re) => re.test(postUrl.pathname))) return;
    // No idempotency key means a replay could double-post. Let it fail instead.
    if (!request.headers.get('idempotency-key')) return;

    event.respondWith(
      (async () => {
        try {
          return await fetch(request.clone());
        } catch (_) {
          // Network-level failure only — a 4xx/5xx is returned above untouched.
          try {
            const entry = await enqueue(request);
            if (self.registration.sync) {
              await self.registration.sync.register(OUTBOX_SYNC_TAG).catch(() => {});
            }
            await notifyClients({ type: 'RMH_OUTBOX_QUEUED', key: entry.idempotencyKey });
            return new Response(JSON.stringify({ queued: true, key: entry.idempotencyKey }), {
              status: 202,
              headers: { 'Content-Type': 'application/json' },
            });
          } catch (_err) {
            // Queueing itself failed (private mode, quota). Surface the failure
            // rather than pretending the write is safe.
            return new Response(JSON.stringify({ error: 'offline' }), {
              status: 503,
              headers: { 'Content-Type': 'application/json' },
            });
          }
        }
      })(),
    );
    return;
  }

  if (request.method !== 'GET') return;

  const url = new URL(request.url);
  if (url.origin !== self.location.origin) return;

  // A navigation to an API/auth URL (OAuth callback, magic link, a file
  // download) is passed straight through — but through `respondWith`, consuming
  // the preload, not by returning: declining a navigation with preload enabled
  // makes the browser request it again. No offline fallback: the offline page is
  // not a meaningful answer to an API URL.
  if (request.mode === 'navigate' && url.pathname.startsWith('/api/')) {
    event.respondWith((async () => (await event.preloadResponse) || fetch(request))());
    return;
  }

  // Never intercept API, auth, or streaming endpoints.
  if (url.pathname.startsWith('/api/') || url.pathname.startsWith('/socket.io')) return;

  // Navigations: network-first with offline fallback.
  if (request.mode === 'navigate') {
    event.respondWith(
      (async () => {
        try {
          const response = (await event.preloadResponse) || (await fetch(request));
          // Keep the offline page itself fresh whenever it loads normally — from a
          // second, credential-free fetch, never from this response, which was
          // rendered for whoever is signed in (see offlinePageRequest).
          if (url.pathname === OFFLINE_URL && response.ok) {
            event.waitUntil(refreshOfflinePage());
          }
          return response;
        } catch (_) {
          const cached = await caches.match(OFFLINE_URL);
          return (
            cached ||
            // Nothing was kept yet. An empty link is this address again.
            new Response(
              '<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">' +
                '<meta name="color-scheme" content="light dark"><title>Offline | RMH Studios</title><h1>You are offline.</h1>' +
                '<p><a href="" style="display:inline-block;padding:12px 0">Try again</a></p></html>',
              { status: 503, headers: { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' } },
            )
          );
        }
      })()
    );
    return;
  }

  // Hashed build assets are immutable: cache-first.
  if (isBuildAsset(url.pathname)) {
    event.respondWith(
      (async () => {
        const cached = await caches.match(request);
        if (cached) return cached;
        const response = await fetch(request);
        if (response.ok) {
          const cache = await caches.open(STATIC_CACHE);
          // A miss on a hashed file means a new build: prune once per worker run,
          // after this file is stored, so the pruning never removes it.
          event.waitUntil(cache.put(request, response.clone()).then(pruneBuildAssets));
        }
        return response;
      })()
    );
    return;
  }

  // Static images/fonts: stale-while-revalidate with an LRU cap. `avif` is the
  // format OptimizedImage's <picture> serves to every browser that has it, so
  // without it here the build-time variants were never kept for offline/repeat use.
  if (/\.(png|jpe?g|webp|avif|gif|svg|ico|woff2?)$/.test(url.pathname)) {
    event.respondWith(
      (async () => {
        const cached = await caches.match(request);
        const network = fetch(request)
          .then((response) => {
            if (response.ok) {
              caches.open(IMAGE_CACHE).then((cache) => {
                cache.put(request, response.clone());
                trimCache(IMAGE_CACHE, IMAGE_CACHE_LIMIT);
              });
            }
            return response.clone();
          })
          .catch(() => undefined);
        return cached || (await network) || Response.error();
      })()
    );
  }
});

/* ─── Web Push ─────────────────────────────────────────────────────────── */

self.addEventListener('push', (event) => {
  if (!event.data) return;
  let payload;
  try {
    payload = event.data.json();
  } catch (_) {
    payload = { title: 'RMH Studios', body: event.data.text() };
  }
  const title = payload.title || 'RMH Studios';
  const options = {
    body: payload.body || '',
    icon: payload.icon || '/images/icons/icon-192.png',
    badge: payload.badge || '/images/icons/icon-192.png',
    tag: payload.tag || undefined,
    data: { url: payload.url || '/notifications', nid: payload.nid || null },
    // Buttons (U6). Only sent when the push mirrors a real notification row,
    // and only verbs the server will accept for that row.
    actions: Array.isArray(payload.actions) && payload.nid ? payload.actions.slice(0, 2) : [],
  };
  // The badge moves with the notification, not with the next app launch: a push
  // that arrives with the app closed is precisely the case the icon count is for.
  event.waitUntil(
    Promise.all([self.registration.showNotification(title, options), bumpBadge(payload)])
  );
});

/**
 * A button on a notification (U6): do it in the background, with the session
 * cookie, and only open a window if it failed — so the user's intent is never
 * silently dropped (signed out, offline, row deleted).
 */
async function runNotificationAction(action, data) {
  try {
    const res = await fetch('/api/push/action', {
      method: 'POST',
      credentials: 'include',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ nid: data.nid, action }),
    });
    if (!res.ok) return false;
    // Acting on a notification reads it, so the icon badge comes down one.
    await setBadge(Math.max(0, (await readBadgeCount()) - 1)).catch(() => {});
    return true;
  } catch (_) {
    return false;
  }
}

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  const data = event.notification.data || {};
  const url = data.url || '/notifications';
  event.waitUntil(
    (async () => {
      if (event.action && data.nid) {
        if (await runNotificationAction(event.action, data)) return;
      }
      const clientList = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
      for (const client of clientList) {
        if ('focus' in client) {
          await client.focus();
          if ('navigate' in client) {
            try {
              await client.navigate(url);
            } catch (_) {
              /* cross-origin or detached — fall through to openWindow */
            }
          }
          return;
        }
      }
      await self.clients.openWindow(url);
    })()
  );
});

/* ─── Outbox replay triggers ───────────────────────────────────────────────── */

self.addEventListener('sync', (event) => {
  if (event.tag !== OUTBOX_SYNC_TAG) return;
  event.waitUntil(replayOutbox());
});

/**
 * The cross-browser floor.
 *
 * Background Sync is Chromium-only, so the page also asks for a replay on load
 * and on `online` (`lib/offline/outbox.ts`). This listener is the same nudge
 * from inside the worker for the case where it is already running when the
 * connection returns — the page's version is what covers a cold start.
 */
self.addEventListener('online', () => {
  replayOutbox().catch(() => {
    /* still stalled — the page-side nudge and Background Sync both retry */
  });
});

self.addEventListener('message', (event) => {
  if (event.data === 'SKIP_WAITING') {
    self.skipWaiting();
    return;
  }
  const type = event.data && event.data.type;
  // Safari has no Background Sync, so the page asks for a replay on load and
  // whenever it comes back online. Harmless where sync does exist.
  if (type === 'RMH_OUTBOX_REPLAY') {
    event.waitUntil(replayOutbox().catch(() => {}));
    return;
  }
  if (type === 'RMH_OUTBOX_STATUS') {
    event.waitUntil(notifyClients({ type: 'RMH_OUTBOX_STATE' }));
    return;
  }
  // The page knows the real unread count; the worker only ever had a baseline.
  // Whenever a tab publishes one, it wins — including the zero that clears.
  if (type === 'RMH_BADGE_SET') {
    event.waitUntil(setBadge(Number(event.data.count)));
  }
});
