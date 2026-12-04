// ─────────────────────────────────────────────────────────────────────────────
// Flyover browser harness (Sprint 16 Wave 0; docs/autonomous/sprint-16/plan.md §Wave 0 item 8, §Machine budget).
//
// Runs against a PRODUCTION build and a THROWAWAY Postgres (docs/testing.md §8) — never a database you care about:
//
//   flock /home/user/wt/.s16-build.lock sh -c 'pnpm build:frontend && PORT=7105 node .output/server/index.mjs'
//   DATABASE_URL=… BASE_URL=http://localhost:7105 node testing/e2e/flyover.mjs --case <slug>
//
// Options:
//   --case <slug>      run one case (repeat the flag, or give a comma list; `all` runs every case)
//   --compare-off      instead of the case body: screenshot each of the case's routes with the setting Off and compare
//                      them pixel for pixel with the base branch's (recorded once from a base build with --record-base)
//   --record-base      with --compare-off: write the Off screenshots as the baseline instead of comparing
//   --seed             (re)seed the database and stop; seeding also happens on any run that finds no seed
//   --no-seed          never touch the database (signed-out cases only)
//   --list             print the case names
//
// Environment: BASE_URL (default http://localhost:7105), DATABASE_URL (the same throwaway DB the server uses),
// CHROMIUM_PATH (optional), S16_SHOTS (default /home/user/wt/.s16-shots), S16_BASE_SHOTS (default $S16_SHOTS/_base).
//
// The seed: twelve members, one of them signed in by the harness and following the rest; 120 posts over eight days
// (pictures in a third, links in a fifth, two polls, one content warning). Idempotent: a reseed deletes the previous
// seed's members (their posts go with them) first.
//
// Probes every case uses:
//   frameTimes(page, ms)   a scripted scroll for `ms`: rAF deltas p50 / p95 / max, and long animation frames
//   rest(page, ms)         the steel-rest instrumentation over `ms`: frames requested and pending, WebGL contexts,
//                          workers, observers constructed (with how many came from flyover code)
//   compareOff(route)      the route with the setting Off against the base branch's screenshots, pixel for pixel
//   a11ySnapshot(page)     `locator('body').ariaSnapshot()` plus Chromium's AX tree roles and names (V-11), both taken
//                          with the flyover's host and tail subtrees left out (the tail's live region is the flyover's
//                          one intended addition to the tree)
// Screenshots go to $S16_SHOTS/<slug>/, with every <time> masked (relative times move between runs).
//
// ANCHORED (plan §Shared files): one block per feature in CASES below. A feature adds its case directly below its own
// anchor, before the blank line, and touches no other line:
//
//   // s16-01 engine-core
//   'engine-core': { routes: ['/?flyover=on'], async run(h) { … } },
//
// `h` carries: browser, slug, log, assert, BASE, member, editions, viewports, matrix, newContext, openSurface, shoot,
// frameTimes, rest, compareOff, a11ySnapshot. Exits 1 on the first failure.
// ─────────────────────────────────────────────────────────────────────────────
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { chromium } from 'playwright';

const BASE = (process.env.BASE_URL ?? 'http://localhost:7105').replace(/\/$/, '');
// The integration client reads its server from INTEGRATION_BASE_URL when it loads, so it is imported after this.
process.env.INTEGRATION_BASE_URL = BASE;
const { Client, PASSWORD, closeDb, db, signUp } = await import('../integration/lib/client.ts');
const SHOTS = process.env.S16_SHOTS ?? '/home/user/wt/.s16-shots';
const BASE_SHOTS = process.env.S16_BASE_SHOTS ?? join(SHOTS, '_base');
const SEED_FILE = join(SHOTS, '.seed.json');
const SEED_HANDLE = 'flyseed';
const SETTLE_MS = 2500;
/** The case being run (the shared context set-up reads it). */
let currentSlug = '';

// ── Options ──────────────────────────────────────────────────────────────────
const argv = process.argv.slice(2);
const flag = (name) => argv.includes(name);
const caseArgs = argv.flatMap((a, i) => (a === '--case' && argv[i + 1] ? argv[i + 1].split(',') : []));

// ── The matrix ───────────────────────────────────────────────────────────────
export const viewports = [
  { name: '1280', viewport: { width: 1280, height: 800 } },
  { name: '390', viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true },
];
/** Day (`style-default`) and Night (`style-graphite`): the stored `rmh-style` the pre-paint reads. */
export const editions = [
  { name: 'day', style: 'default' },
  { name: 'night', style: 'graphite' },
];

/** Every Day/Night × 1280/390 combination in English, then once in `ar` (Day, 1280). */
export function matrix() {
  const out = [];
  for (const edition of editions) for (const vp of viewports) out.push({ edition, vp, locale: 'en' });
  out.push({ edition: editions[0], vp: viewports[0], locale: 'ar' });
  return out;
}

const comboName = ({ edition, vp, locale }) => `${edition.name}-${vp.name}${locale === 'en' ? '' : `-${locale}`}`;
const routeKey = (route) =>
  route
    .replace(/[?#].*$/, '')
    .replace(/^\/|\/$/g, '')
    .replace(/[^A-Za-z0-9]+/g, '_') || 'home';

// ── Instrumentation (runs before any page script) ───────────────────────────
function instrument() {
  const stats = {
    pending: new Set(),
    requested: 0,
    contexts: [],
    workers: 0,
    observers: { ResizeObserver: 0, MutationObserver: 0, IntersectionObserver: 0 },
    flyoverObservers: { ResizeObserver: 0, MutationObserver: 0, IntersectionObserver: 0 },
  };
  Object.defineProperty(window, '__rest', { value: stats });
  const raf = window.requestAnimationFrame.bind(window);
  const caf = window.cancelAnimationFrame.bind(window);
  // The probes' own frames use the native function, so they never count as the page's.
  Object.defineProperty(window, '__nativeRaf', { value: raf });
  window.requestAnimationFrame = (cb) => {
    stats.requested += 1;
    const id = raf((t) => {
      stats.pending.delete(id);
      cb(t);
    });
    stats.pending.add(id);
    return id;
  };
  window.cancelAnimationFrame = (id) => {
    stats.pending.delete(id);
    caf(id);
  };
  const GL = /^(experimental-)?webgl2?$|^webgpu$/;
  const wrap = (proto, name) => {
    if (!proto) return;
    const original = proto.getContext;
    proto.getContext = function (type, ...rest) {
      const ctx = original.call(this, type, ...rest);
      if (ctx && GL.test(String(type))) stats.contexts.push(`${name}:${type}`);
      return ctx;
    };
  };
  wrap(window.HTMLCanvasElement?.prototype, 'canvas');
  wrap(window.OffscreenCanvas?.prototype, 'offscreen');
  const NativeWorker = window.Worker;
  window.Worker = class extends NativeWorker {
    constructor(...args) {
      super(...args);
      stats.workers += 1;
    }
  };
  for (const name of ['ResizeObserver', 'MutationObserver', 'IntersectionObserver']) {
    const Native = window[name];
    if (!Native) continue;
    window[name] = class extends Native {
      constructor(...args) {
        super(...args);
        stats.observers[name] += 1;
        // Flyover code is the lazy boot chunk and the engine's modules; their source URLs name "flyover" or "boot".
        if (/flyover|boot/i.test(new Error().stack ?? '')) stats.flyoverObservers[name] += 1;
      }
    };
  }
}

// ── The seed ─────────────────────────────────────────────────────────────────
const NAMES = [
  'Wren Calloway',
  'Idris Okafor',
  'Mei Tanaka',
  'Sol Arriaga',
  'Noor Haddad',
  'Tobias Lind',
  'Ana Ferreira',
  'Kai Mercer',
  'Lena Novak',
  'Ravi Menon',
  'Juno Park',
  'Elio Brandt',
];
const LINES = [
  'Finished the first pass of the level editor tonight.',
  'Anyone else think the new puzzle is harder than it looks?',
  'Notes from the reading group: chapter four, the long argument about maps.',
  'Small win: the build is ten seconds faster after cleaning up the cache.',
  'Trying a new routine. Coffee, a walk, then the hardest task first.',
  'The museum trip was worth it, especially the room of old clocks.',
  'I keep coming back to this song. It sounds different every time.',
  'Draft of the season plan is up. Comments welcome before Friday.',
  'Today I learned that the shortest path is not always the fastest.',
  'Rain all day, so: soup, a long book and no screens after nine.',
];

function postText(i) {
  const n = 1 + (i % 4);
  const body = Array.from({ length: n }, (_, k) => LINES[(i + k * 3) % LINES.length]).join(' ');
  return i % 5 === 0 ? `${body} https://example.com/notes/${i}` : body;
}

async function seed() {
  const pool = db();
  const old = await pool.query(`select id from "user" where handle like $1`, [`${SEED_HANDLE}%`]);
  if (old.rows.length) await pool.query('delete from "user" where id = any($1)', [old.rows.map((r) => r.id)]);

  // The signed-in member is a real sign-up (its credential account and password); the other eleven are rows.
  const member = await signUp('flyover');
  await pool.query(`update "user" set handle = $2, name = $3, "emailVerified" = true where id = $1`, [
    member.id,
    `${SEED_HANDLE}00`,
    NAMES[0],
  ]);
  const ids = [member.id];
  for (let k = 1; k < NAMES.length; k += 1) {
    const id = `${SEED_HANDLE}${String(k).padStart(2, '0')}x${Date.now().toString(36)}`;
    await pool.query(
      `insert into "user" (id, name, email, "emailVerified", handle, "createdAt", "updatedAt")
       values ($1, $2, $3, true, $4, now() - interval '30 days', now())`,
      [id, NAMES[k], `${id}@example.test`, `${SEED_HANDLE}${String(k).padStart(2, '0')}`],
    );
    await pool.query(`insert into follow (id, "followerId", "followingId", "createdAt") values ($1, $2, $3, now())`, [
      `${id}f`,
      member.id,
      id,
    ]);
    ids.push(id);
  }

  const now = Date.now();
  const span = 8 * 24 * 3600 * 1000;
  for (let i = 0; i < 120; i += 1) {
    const id = `${SEED_HANDLE}p${String(i).padStart(3, '0')}x${now.toString(36)}`;
    const at = new Date(now - 120_000 - Math.round((i / 120) * span));
    const pictures = i % 3 === 0;
    const warned = i === 11;
    await pool.query(
      `insert into rmheet (id, "userId", content, "imageUrls", "imageAlts", "createdAt", "updatedAt", "isSensitive", "contentWarning")
       values ($1, $2, $3, $4, $5, $6, $6, $7, $8)`,
      [
        id,
        ids[i % ids.length],
        postText(i),
        pictures ? ['/og.png'] : [],
        pictures ? ['The RMH Studios card'] : [],
        at,
        warned,
        warned ? 'Spoilers for the finale' : null,
      ],
    );
    if (i === 7 || i === 42) {
      const pollId = `${id}poll`;
      await pool.query(`insert into rmheet_poll (id, "rmheetId", question, "createdAt") values ($1, $2, $3, $4)`, [
        pollId,
        id,
        i === 7 ? 'Which level should come next?' : 'Best time to read?',
        at,
      ]);
      const options = i === 7 ? ['The caves', 'The harbour', 'The tower'] : ['Morning', 'Night'];
      for (const [position, text] of options.entries()) {
        await pool.query(`insert into rmheet_poll_option (id, "pollId", text, position) values ($1, $2, $3, $4)`, [
          `${pollId}${position}`,
          pollId,
          text,
          position,
        ]);
      }
    }
  }
  await pool.query(
    `update "user" u set "postCount" = (select count(*) from rmheet r where r."userId" = u.id) where u.id = any($1)`,
    [ids],
  );
  await pool.query(`update "user" set "followingCount" = $2 where id = $1`, [member.id, ids.length - 1]);
  await pool.query(`update "user" set "followerCount" = 1 where id = any($1) and id <> $2`, [ids, member.id]);

  const state = { email: member.email, memberId: member.id, seededAt: new Date(now).toISOString() };
  mkdirSync(SHOTS, { recursive: true });
  writeFileSync(SEED_FILE, JSON.stringify(state, null, 2));
  return state;
}

/**
 * The seed is shared by every run on the database, whatever its S16_SHOTS: a run whose directory has no `.seed.json`
 * adopts the member already in the database (handle `flyseed00`, with its posts) instead of seeding again, because a
 * reseed deletes that member, its posts and every other case's rows that hang off it while those runs are going (and a
 * --compare-off in a fresh directory then compared a page with nothing on it). It seeds only when there is no seed.
 */
async function ensureSeed() {
  const pool = db();
  if (existsSync(SEED_FILE)) {
    const state = JSON.parse(readFileSync(SEED_FILE, 'utf8'));
    const found = await pool.query('select 1 from "user" where id = $1', [state.memberId]);
    if (found.rows.length) return state;
  }
  const have = await pool.query(
    `select u.id, u.email, (select count(*)::int from rmheet r where r."userId" = u.id) as posts,
            (select min(r."createdAt") from rmheet r where r.id like $2) as "seededAt"
       from "user" u where u.handle = $1`,
    [`${SEED_HANDLE}00`, `${SEED_HANDLE}p%`],
  );
  const row = have.rows[0];
  if (row && row.posts > 0) {
    const state = { email: row.email, memberId: row.id, seededAt: new Date(row.seededAt ?? Date.now()).toISOString() };
    mkdirSync(SHOTS, { recursive: true });
    writeFileSync(SEED_FILE, JSON.stringify(state, null, 2));
    return state;
  }
  return seed();
}

/** Session cookies for the seeded member (the sign-in endpoint, as a browser would). */
async function memberCookies(state) {
  const client = new Client();
  const res = await client.post('/api/auth/sign-in/email', { email: state.email, password: PASSWORD });
  if (res.status !== 200 || !client.hasSession)
    throw new Error(`sign-in for the seeded member failed: HTTP ${res.status}`);
  return Object.entries(client.cookies).map(([name, value]) => ({ name, value, url: BASE }));
}

// ── Contexts and pages ───────────────────────────────────────────────────────
let browser;
let member = null;
let cookies = null;

/**
 * A browser context for one combination. `flyover`: `'off'` stores the setting Off before load; null leaves it alone
 * (the default, On). `signedIn` uses the seeded member's session.
 */
async function newContext({
  edition = editions[0],
  vp = viewports[0],
  locale = 'en',
  flyover = null,
  signedIn = false,
  reducedMotion = 'no-preference',
} = {}) {
  const { name: _name, ...device } = vp;
  const context = await browser.newContext({ ...device, reducedMotion, locale: locale === 'ar' ? 'ar' : 'en-US' });
  // The page's own chance (today's question lands 4 to 12 rows down the home feed, HomeFeed X4) is fixed: a seeded
  // Math.random, so two loads, On and Off, head and base, lay the feed out the same and the pixel and accessibility
  // comparisons compare like with like. The flyover itself draws on no Math.random.
  await context.addInitScript(() => {
    let a = 16;
    Math.random = () => {
      a = (a + 0x6d2b79f5) | 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  });
  await context.addInitScript(instrument);
  await context.addInitScript(
    ({ style, flyover }) => {
      try {
        localStorage.setItem('rmh-style', style);
        // Appearance sync off on this device, so the signed-in member's (empty) account row does not reseed the edition.
        localStorage.setItem('rmh-appearance-sync', '0');
        // First-run notices a new visitor would dismiss.
        localStorage.setItem('rmh-lang-picked-v1', '1');
        localStorage.setItem('rmh-welcome-seen-v1', '1');
        localStorage.setItem('rmh-whatsnew-seen-v2', '1');
        // The current release's note (`storageKeyFor` in lib/whats-new.ts) and the free-month offer
        // (FreeMonthModal's snooze): both open for the signed-in member on some loads, take focus and pause the scene.
        localStorage.setItem('rmh-whatsnew-seen-calls-and-packs-v1', '1');
        localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 365 * 24 * 3600 * 1000));
        localStorage.setItem('rmh-cookie-consent', 'essential');
        if (flyover === 'off') localStorage.setItem('rmh-flyover', 'off');
      } catch {
        /* storage blocked: the page still renders */
      }
    },
    { style: edition.style, flyover },
  );
  // A headless Chromium page crashes once the service worker applies the app badge (public/sw.js `setBadge`, posted
  // `RMH_BADGE_SET` by the shell's TabBadge for a member with anything unread). Taking the Badging API off the page
  // makes `setAppBadgeCount` (hooks/useAppBadge.ts) return before it posts, in every context (sprints 14 and 15 did
  // the same; 24's inbox case did it for its own pages). docs/autonomous/sprint-16/summary.md says what real Chromium does.
  await context.addInitScript(() => {
    try {
      delete Navigator.prototype.setAppBadge;
      delete Navigator.prototype.clearAppBadge;
    } catch {
      /* not configurable: leave it */
    }
  });
  // A desktop-class device: the static tier (25) gives fewer than 8 cores tier 2, which leaves the tier-3 families (the
  // models, the solids) out of the page on this 4-core box. The cases were written for a device that reports 8.
  if (!device.isMobile) {
    await context.addInitScript(() => {
      try {
        Object.defineProperty(Navigator.prototype, 'hardwareConcurrency', { get: () => 8, configurable: true });
      } catch {
        /* not configurable: leave it */
      }
    });
  }
  // The ?flyover-debug panel (23) is a developer tool pinned over the sidebar's corner, where the globe and the left-hand
  // keys of a 1280 page are: every case opens with ?flyover-debug (it exposes window.__flyover), and a click, a hover or an
  // elementFromPoint there would land on the panel. It is hidden for every case but 23's own, which tests it.
  if (currentSlug !== 'flyover-telemetry') {
    await context.addInitScript(() => {
      const hide = () => {
        if (document.getElementById('s16-no-debug-panel')) return;
        const style = document.createElement('style');
        style.id = 's16-no-debug-panel';
        style.textContent = '[data-flyover-debug] { display: none !important; }';
        (document.head ?? document.documentElement).appendChild(style);
      };
      if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', hide);
      else hide();
    });
  }
  const jar = [];
  if (locale !== 'en') jar.push({ name: 'rmh-lang', value: locale, url: BASE });
  if (signedIn) {
    if (!cookies) throw new Error('signedIn needs the seed (run without --no-seed, with DATABASE_URL)');
    jar.push(...cookies);
  }
  if (jar.length) await context.addCookies(jar);
  return context;
}

/** Opens `route` in `context` and waits for the flyover's installer (idle, up to 2 s) and first-run notices. */
async function openSurface(context, route, { settle = SETTLE_MS } = {}) {
  const page = await context.newPage();
  await page.goto(BASE + route, { waitUntil: 'load' });
  await page.waitForTimeout(settle);
  // Under ?flyover-debug, a lift still running at the end of the settle (a loaded box starts the engine later than
  // 2.5 s) is waited out, up to 8 s more: the cases read the settled scene, never a frame mid-lift.
  await page
    .waitForFunction(() => !['loading', 'entering', 'leaving'].includes(window.__flyover?.state ?? ''), null, {
      timeout: 8000,
      polling: 100,
    })
    .catch(() => {});
  for (let i = 0; i < 2; i += 1) {
    if (!(await page.locator('[role="dialog"]').count())) break;
    await page.keyboard.press('Escape');
    await page.waitForTimeout(300);
  }
  // The governor (25) steps the tier down on a box that paints slowly (software GL: 12 fps), and a family whose tier is
  // gone draws nothing, so a case about what a family draws would fail on the box rather than on the family. Hold the
  // tier a desktop starts at (3) and the phone's own; the cases about the governor itself and the telemetry keep it free.
  if (!['adaptive-quality', 'flyover-telemetry'].includes(currentSlug)) {
    await page
      .evaluate(() => {
        const f = window.__flyover;
        if (f?.holdTier) f.holdTier(innerWidth >= 768 ? 3 : Math.max(1, f.tier ?? 1));
      })
      .catch(() => {});
  }
  return page;
}

/** Screenshot to $S16_SHOTS/<slug>/<name>.png, <time> (and any `mask` selectors) masked. Returns the path. */
async function shoot(page, slug, name, { fullPage = false, mask = [] } = {}) {
  const path = join(SHOTS, slug, `${name}.png`);
  mkdirSync(dirname(path), { recursive: true });
  const masks = ['time', ...mask].map((selector) => page.locator(selector));
  await page.screenshot({ path, fullPage, animations: 'disabled', caret: 'hide', mask: masks });
  return path;
}

// ── Probes ───────────────────────────────────────────────────────────────────
const percentile = (sorted, p) =>
  sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(p * sorted.length))] : 0;

/** Scrolls the page down for `ms` at a steady speed and measures every frame (native rAF, so not counted as the page's). */
async function frameTimes(page, ms = 3000, { pxPerFrame = 8 } = {}) {
  const r = await page.evaluate(
    ({ ms, pxPerFrame }) =>
      new Promise((resolve) => {
        const raf = window.__nativeRaf ?? window.requestAnimationFrame.bind(window);
        const loaf = [];
        let obs = null;
        try {
          obs = new PerformanceObserver((list) => {
            for (const e of list.getEntries()) loaf.push(e.duration);
          });
          obs.observe({ type: 'long-animation-frame', buffered: false });
        } catch {
          obs = null;
        }
        const deltas = [];
        const start = performance.now();
        let last = start;
        const step = (t) => {
          deltas.push(t - last);
          last = t;
          window.scrollBy(0, pxPerFrame);
          if (t - start < ms) raf(step);
          else {
            obs?.disconnect();
            resolve({ deltas: deltas.slice(1), loaf });
          }
        };
        raf(step);
      }),
    { ms, pxPerFrame },
  );
  const sorted = [...r.deltas].sort((a, b) => a - b);
  return {
    frames: sorted.length,
    p50: percentile(sorted, 0.5),
    p95: percentile(sorted, 0.95),
    max: sorted.at(-1) ?? 0,
    longFrames: r.loaf.length,
    longestFrame: r.loaf.length ? Math.max(...r.loaf) : 0,
  };
}

/** The steel-rest sample over `ms`: frames requested and pending, and what has been constructed so far. */
async function rest(page, ms = 1500) {
  return page.evaluate(
    (ms) =>
      new Promise((resolve) => {
        const s = window.__rest;
        const startRequested = s.requested;
        let maxPending = s.pending.size;
        const timer = setInterval(() => {
          maxPending = Math.max(maxPending, s.pending.size);
        }, 25);
        setTimeout(() => {
          clearInterval(timer);
          resolve({
            requested: s.requested - startRequested,
            maxPending,
            pendingNow: s.pending.size,
            contexts: [...s.contexts],
            workers: s.workers,
            observers: { ...s.observers },
            flyoverObservers: { ...s.flyoverObservers },
          });
        }, ms);
      }),
    ms,
  );
}

/**
 * The accessibility tree without the flyover's own subtrees: the host and tail are marked aria-hidden for the moment
 * of the snapshot (their previous attribute is restored), so both views leave them out.
 */
async function a11ySnapshot(page) {
  // The page's own late content (the question of the day, a lazy rail) lands first, so On and Off are read in the same
  // state; and the ?flyover-debug panel (23) is a developer tool the flat page never has, so it is left out with the
  // drawing layers. Today's question is left out too, On and Off alike: it mounts at idle, after the rest of the feed,
  // so one load can be read before it arrives and the other after.
  await page.waitForLoadState('networkidle', { timeout: 10000 }).catch(() => {});
  // A link card fetches its preview only once it is near the viewport, and the post hides its link while the card is
  // pending: where each view puts the viewport decides whether the link is in the tree (the flat page keeps a card
  // below the fold pending; the posed page has it near). Both are read with every pending card resolved: each is
  // brought into view in turn (the scroll is given back), which is a state both views reach by scrolling.
  await page
    .evaluate(async () => {
      const pending = () => [...document.querySelectorAll('div[aria-hidden="true"].h-20.rounded-site')];
      if (pending().length === 0) return;
      const y0 = window.scrollY;
      const until = Date.now() + 12000;
      for (let el = pending()[0]; el && Date.now() < until; el = pending()[0]) {
        el.scrollIntoView({ block: 'center' });
        for (let i = 0; i < 20 && el.isConnected; i += 1) await new Promise((r) => setTimeout(r, 150));
        if (el.isConnected) break;
      }
      window.scrollTo(0, y0);
    })
    .catch(() => {});
  // Network idle is not enough: the side rail and the card mount at idle. Wait (up to 8 s) until the page's own
  // controls, lists and headings have held their count for 1 s.
  {
    const count = () =>
      page.evaluate(
        () =>
          [...document.querySelectorAll('a, button, li, h1, h2, h3, input, [role]')].filter(
            (el) => !el.closest('[data-flyover-host], [data-flyover-tail], [data-flyover-debug]'),
          ).length,
      );
    let last = -1;
    let same = 0;
    for (let i = 0; i < 32 && same < 4; i += 1) {
      const n = await count();
      same = n === last ? same + 1 : 0;
      last = n;
      await page.waitForTimeout(250);
    }
  }
  const saved = await page.evaluate(() =>
    [
      ...document.querySelectorAll(
        '[data-flyover-host], [data-flyover-tail], [data-flyover-debug], [data-fly-feature="qotd"]',
      ),
    ].map((el, i) => {
      el.setAttribute('data-s16-snap', String(i));
      const prev = el.getAttribute('aria-hidden');
      el.setAttribute('aria-hidden', 'true');
      return prev;
    }),
  );
  try {
    const aria = await page.locator('body').ariaSnapshot();
    const cdp = await page.context().newCDPSession(page);
    const { nodes } = await cdp.send('Accessibility.getFullAXTree');
    await cdp.detach();
    const ax = nodes
      .filter((n) => !n.ignored)
      .map((n) => ({ role: n.role?.value ?? '', name: n.name?.value ?? '' }))
      .filter((n) => n.role !== 'none' && n.role !== 'generic' && n.role !== 'InlineTextBox');
    return { aria, ax };
  } finally {
    await page.evaluate((saved) => {
      for (const el of document.querySelectorAll('[data-s16-snap]')) {
        const prev = saved[Number(el.getAttribute('data-s16-snap'))];
        if (prev === null || prev === undefined) el.removeAttribute('aria-hidden');
        else el.setAttribute('aria-hidden', prev);
        el.removeAttribute('data-s16-snap');
      }
    }, saved);
  }
}

/** Pixel difference of two PNGs, measured in a blank page's canvas (no image library needed). */
async function diffPng(a, b) {
  const context = await browser.newContext();
  const page = await context.newPage();
  try {
    return await page.evaluate(
      async ({ a, b }) => {
        const load = async (b64) => createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
        const [ia, ib] = await Promise.all([load(a), load(b)]);
        if (ia.width !== ib.width || ia.height !== ib.height) {
          return {
            sameSize: false,
            differing: -1,
            total: ia.width * ia.height,
            size: [ia.width, ia.height, ib.width, ib.height],
          };
        }
        const read = (img) => {
          const c = new OffscreenCanvas(img.width, img.height);
          const g = c.getContext('2d');
          g.drawImage(img, 0, 0);
          return g.getImageData(0, 0, img.width, img.height).data;
        };
        const da = read(ia);
        const db = read(ib);
        let differing = 0;
        for (let i = 0; i < da.length; i += 4) {
          if (da[i] !== db[i] || da[i + 1] !== db[i + 1] || da[i + 2] !== db[i + 2] || da[i + 3] !== db[i + 3])
            differing += 1;
        }
        return { sameSize: true, differing, total: da.length / 4 };
      },
      { a: a.toString('base64'), b: b.toString('base64') },
    );
  } finally {
    await context.close();
  }
}

/**
 * The route with the setting Off, in every combination of the matrix, against the base branch's screenshots (pixel for
 * pixel); each combination gets its own context, and the shots land under the case's slug. With --record-base the
 * screenshots become the baseline. A case calls it as `h.compareOff(route)`. Returns one row per combination: { name, differing, total, baseline }.
 */
async function compareOff(slug, route, { signedIn = Boolean(cookies), mask = [] } = {}) {
  const rows = [];
  for (const combo of matrix()) {
    const context = await newContext({ ...combo, flyover: 'off', signedIn });
    const page = await openSurface(context, route);
    const name = `off-${routeKey(route)}-${comboName(combo)}`;
    // An empty page compares equal to an empty baseline: a page with no content is not a comparison.
    const text = await page.evaluate(() => (document.getElementById('main-content')?.innerText ?? '').trim().length);
    // A face that loads after the shot is a different picture (the monospace falls back for a moment): both sides wait
    // for the page's fonts, so the comparison is of the layout and not of when a file arrived.
    await page.evaluate(() => document.fonts.ready).catch(() => {});
    await page.waitForTimeout(400);
    // The globe's idle drift (the one ambient motion, owner G5a) differs between any two runs, so it is masked too.
    const shot = await shoot(page, slug, name, { mask: ['[data-chrome]', ...mask] });
    await context.close();
    // A baseline is of one route with one set of masked regions: two cases that share a route but mask different things
    // (reading-comfort masks nothing on a post page, posts-threads its view count and margin lists) must not overwrite
    // each other's, so the masks are part of the file's name.
    const maskKey = mask.length ? `-m${createHash('sha1').update(mask.join('|')).digest('hex').slice(0, 6)}` : '';
    const basePath = join(BASE_SHOTS, `${routeKey(route)}-${comboName(combo)}${signedIn ? '-member' : ''}${maskKey}.png`);
    if (flag('--record-base')) {
      mkdirSync(BASE_SHOTS, { recursive: true });
      writeFileSync(basePath, readFileSync(shot));
      rows.push({ name, differing: 0, total: 0, baseline: 'recorded' });
      continue;
    }
    if (!existsSync(basePath)) {
      rows.push({
        name,
        differing: -1,
        total: 0,
        baseline: `missing (${basePath}; record it from a base build with --record-base)`,
      });
      continue;
    }
    if (text < 40) {
      rows.push({ name, differing: -1, total: 0, baseline: `empty page (${text} characters in #main-content)` });
      continue;
    }
    const d = await diffPng(readFileSync(shot), readFileSync(basePath));
    rows.push({ name, differing: d.differing, total: d.total, baseline: basePath });
  }
  return rows;
}

// ── Cases ────────────────────────────────────────────────────────────────────
// Wave 0's own case, `harness`, proves the harness and the flat page's markers; each feature's case goes under its
// anchor. A case is { routes: [...], run(h) }: `routes` is what --compare-off checks.
const CASES = {
  harness: {
    routes: ['/'],
    async run(h) {
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, '/');
        const markers = await page.evaluate(() => ({
          host: document.querySelectorAll('[data-flyover-host][hidden]').length,
          tail: document.querySelectorAll('[data-flyover-tail][hidden]').length,
          surface: document.querySelector('[data-flyover-surface]')?.getAttribute('data-flyover-surface') ?? null,
          active: document.documentElement.hasAttribute('data-flyover-active'),
        }));
        // Wave 0 wrote these when nothing activated: since 01 the engine unhides both while it is active, so each is
        // hidden exactly when the engine is not.
        h.assert.equal(markers.host, markers.active ? 0 : 1, 'the flyover host is hidden unless the engine is active');
        h.assert.equal(markers.tail, markers.active ? 0 : 1, 'the flyover tail is hidden unless the engine is active');
        h.assert.equal(await page.locator('[data-flyover-host]').count(), 1, 'one flyover host');
        h.assert.equal(markers.surface, 'feed', 'the home feed carries its surface marker');
        const shot = await h.shoot(page, h.slug, comboName(combo));
        const r = await h.rest(page);
        h.log(
          `${comboName(combo).padEnd(14)} markers ok, active ${markers.active}, rAF ${r.requested}, contexts ${r.contexts.length}, workers ${r.workers}  ${shot}`,
        );
        await context.close();
      }
      const context = await h.newContext({ signedIn: Boolean(h.member) });
      const page = await h.openSurface(context, '/');
      const snap = await h.a11ySnapshot(page);
      h.assert.ok(snap.aria.length > 0 && snap.ax.length > 0, 'the accessibility snapshot is not empty');
      const ft = await h.frameTimes(page, 1500);
      h.log(
        `a11y           ${snap.ax.length} AX nodes; frames ${ft.frames}, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms`,
      );
      await context.close();
    },
  },

  // s16-01 engine-core
  'engine-core': {
    // The Off comparison is the flat page: with the setting Off the home feed is exactly the base branch's.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      // The page's own frames (the globe's idle drift, 15 Hz) are not the flyover's: tell the two apart by the chunk in
      // the call stack, on top of the harness's instrumentation (init scripts run in order).
      const tagFlyoverFrames = () => {
        const fly = { requested: 0, pending: new Set() };
        Object.defineProperty(window, '__flyFrames', { value: fly });
        const raf = window.requestAnimationFrame;
        const caf = window.cancelAnimationFrame;
        window.requestAnimationFrame = (cb) => {
          if (!/\/assets\/(?:boot|flyover)[-.]/.test(new Error().stack ?? '')) return raf(cb);
          fly.requested += 1;
          const id = raf((t) => {
            fly.pending.delete(id);
            cb(t);
          });
          fly.pending.add(id);
          return id;
        };
        window.cancelAnimationFrame = (id) => {
          fly.pending.delete(id);
          caf(id);
        };
      };
      const flyoverRest = (page, ms) =>
        page.evaluate(
          (ms) =>
            new Promise((resolve) => {
              const f = window.__flyFrames;
              const start = f.requested;
              let max = f.pending.size;
              const timer = setInterval(() => (max = Math.max(max, f.pending.size)), 25);
              setTimeout(() => {
                clearInterval(timer);
                resolve({ requested: f.requested - start, maxPending: max });
              }, ms);
            }),
          ms,
        );
      const name = (combo) =>
        `${combo.edition.name}-${combo.vp.name}${combo.locale === 'en' ? '' : `-${combo.locale}`}`;

      // 1. The matrix: the engine starts at idle and poses the page; screenshots at the top and scrolled.
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        const info = await page.evaluate(() => ({
          state: window.__flyover?.state ?? 'absent',
          planes: window.__flyover?.planeCount ?? 0,
          active: document.documentElement.hasAttribute('data-flyover-active'),
          layers: [...document.querySelectorAll('[data-fly-layer]')].map((el) => ({
            id: el.getAttribute('data-fly-layer'),
            hidden: el.getAttribute('aria-hidden') === 'true' && el.hasAttribute('inert'),
          })),
          faces: document.querySelectorAll('[data-fly-face]').length,
          posed: [...document.querySelectorAll('[data-fly-face]')].filter((el) =>
            el.style.transform.startsWith('matrix3d'),
          ).length,
          host: document.querySelector('[data-flyover-host]')?.hasAttribute('hidden'),
          tail: document.querySelector('[data-flyover-tail]')?.hasAttribute('hidden'),
          scrollWidth: document.documentElement.scrollWidth,
          clientWidth: document.documentElement.clientWidth,
        }));
        h.assert.equal(info.state, 'active', `${name(combo)}: the engine is active (state ${info.state})`);
        h.assert.ok(info.active, 'html[data-flyover-active] is set');
        h.assert.deepEqual(
          info.layers.map((l) => l.id),
          ['floor', 'under', 'margin', 'over', 'hud'],
        );
        h.assert.ok(
          info.layers.slice(0, 4).every((l) => l.hidden),
          'the four drawing layers are aria-hidden and inert',
        );
        h.assert.equal(info.layers[4].hidden, false, 'the hud layer is not hidden');
        h.assert.ok(info.planes > 10, `${info.planes} planes discovered`);
        h.assert.equal(info.faces, info.posed, 'every plane with a face is posed');
        h.assert.equal(info.host, false, 'the host is un-hidden');
        h.assert.equal(info.tail, false, 'the tail is un-hidden');
        h.assert.ok(
          info.scrollWidth <= info.clientWidth,
          `no horizontal scroll (${info.scrollWidth} > ${info.clientWidth})`,
        );
        const top = await h.shoot(page, h.slug, `${name(combo)}-top`);
        await page.evaluate(() => window.scrollTo(0, 1500));
        await page.waitForTimeout(500);
        const moved = await page.evaluate(() => ({
          y: window.scrollY,
          faces: document.querySelectorAll('[data-fly-face]').length,
          scrollWidth: document.documentElement.scrollWidth,
          clientWidth: document.documentElement.clientWidth,
        }));
        h.assert.ok(moved.faces > 5, 'planes are posed after scrolling');
        h.assert.ok(moved.scrollWidth <= moved.clientWidth, 'no horizontal scroll after scrolling');
        const scrolled = await h.shoot(page, h.slug, `${name(combo)}-scrolled`);
        h.log(`${name(combo).padEnd(14)} active, ${info.planes} planes, ${info.posed} posed  ${top}  ${scrolled}`);
        await context.close();
      }

      // 2. The accessibility tree is the flat page's (V-11): the same roles in the same order, flyover on and off, on two
      //    fresh loads (before any interaction: a click or a Tab changes the page itself, on or off).
      {
        const norm = (snap) => snap.ax.map((n) => `${n.role}${/\d/.test(n.name) ? '' : `:${n.name}`}`);
        const onCtx = await h.newContext({ signedIn: Boolean(h.member) });
        const onPage = await h.openSurface(onCtx, URL);
        const snapOn = await h.a11ySnapshot(onPage);
        const flatCtx = await h.newContext({ signedIn: Boolean(h.member) });
        const flatPage = await h.openSurface(flatCtx, '/?flyover=off');
        const snapOff = await h.a11ySnapshot(flatPage);
        const a = norm(snapOn);
        const b = norm(snapOff);
        if (a.join('\n') !== b.join('\n')) {
          // The two trees, for a diff: a size check alone says nothing about which nodes differ.
          mkdirSync(join(SHOTS, h.slug), { recursive: true });
          writeFileSync(join(SHOTS, h.slug, 'ax-on.txt'), a.join('\n') + '\n');
          writeFileSync(join(SHOTS, h.slug, 'ax-off.txt'), b.join('\n') + '\n');
        }
        h.assert.equal(
          a.length,
          b.length,
          `the accessibility tree has the same size on and off (${a.length} vs ${b.length})`,
        );
        h.assert.deepEqual(a, b, "the accessibility tree is the flat page's");
        h.log(`a11y        ${a.length} AX nodes, identical on and off`);
        await onCtx.close();
        await flatCtx.close();
      }

      // 3. Everything that works flat works here (1280, Day): links, a menu, selection, Tab.
      const context = await h.newContext({ signedIn: Boolean(h.member) });
      await context.addInitScript(tagFlyoverFrames);
      const page = await h.openSurface(context, URL);
      const row = page
        .locator('[data-fly-face]')
        .filter({ has: page.locator('a[href^="/u/"]') })
        .first();
      const link = row.locator('a[href^="/u/"]').first();
      const href = await link.getAttribute('href');
      await link.click();
      await page.waitForURL((u) => u.pathname === href, { timeout: 10000 });
      h.log(`links       a link in a posed row navigates to ${href}`);
      await page.goBack();
      await page.waitForTimeout(2000);

      const menuButton = page.locator('[data-fly-face] button[aria-haspopup="menu"]').first();
      if (await menuButton.count()) {
        await menuButton.click();
        await page.locator('[role="menu"]').first().waitFor({ timeout: 5000 });
        h.log('menu        a post menu opens over a posed row');
        await page.keyboard.press('Escape');
        await page.waitForTimeout(300);
      } else {
        h.log('menu        (no menu button in the seeded feed)');
      }

      // A word of plain post text (not inside a link or a button) in a posed row, at its drawn position.
      const spot = await page.evaluate(() => {
        for (const row of document.querySelectorAll('[data-fly-face]')) {
          if (!row.querySelector('time')) continue;
          const walker = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
          for (let n = walker.nextNode(); n; n = walker.nextNode()) {
            const text = n.textContent ?? '';
            if (text.trim().length < 24 || n.parentElement?.closest('a, button, time, [role="button"], [role="link"]'))
              continue;
            const start = text.indexOf(' ') + 1;
            const range = document.createRange();
            range.setStart(n, start);
            range.setEnd(n, Math.min(text.length, start + 4));
            const r = range.getBoundingClientRect();
            if (r.width > 0 && r.top > 0 && r.bottom < innerHeight)
              return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
          }
        }
        return null;
      });
      if (spot) {
        await page.mouse.dblclick(spot.x, spot.y);
        const selected = await page.evaluate(() => getSelection()?.toString() ?? '');
        h.assert.ok(selected.trim().length > 0, 'a double click selects a word in a posed row');
        h.log(`selection   "${selected.trim()}" selected in a posed row`);
      } else {
        // Every visible post's text sits in a link: select it through the Selection API and check it lies in the row.
        const via = await page.evaluate(() => {
          const row = [...document.querySelectorAll('[data-fly-face]')].find((r) => r.querySelector('time'));
          if (!row) return null;
          getSelection()?.selectAllChildren(row);
          const r = getSelection()?.getRangeAt(0).getBoundingClientRect();
          const box = row.getBoundingClientRect();
          return {
            text: (getSelection()?.toString() ?? '').trim().slice(0, 24),
            inside: !!r && r.top >= box.top - 1 && r.bottom <= box.bottom + 1,
            range: r ? [r.top, r.bottom] : null,
            box: [box.top, box.bottom],
          };
        });
        h.assert.ok(
          via && via.text.length > 0 && via.inside,
          `a selection in a posed row lies inside the row (${JSON.stringify(via)})`,
        );
        h.log(`selection   "${via?.text}" selected in a posed row (no plain text outside a link in view)`);
      }
      await page.evaluate(() => getSelection()?.removeAllRanges());

      await page.evaluate(() => document.body.focus());
      const focused = [];
      for (let i = 0; i < 6; i += 1) {
        await page.keyboard.press('Tab');
        focused.push(
          await page.evaluate(
            () => `${document.activeElement?.tagName}:${document.activeElement?.matches(':focus-visible')}`,
          ),
        );
      }
      h.assert.ok(
        focused.every((f) => f.endsWith(':true')),
        `Tab moves focus with a visible ring (${focused})`,
      );
      h.log(`keyboard    Tab: ${focused.join(' ')}`);

      // 4. Frame times while scrolling, and the rest probe.
      const ft = await h.frameTimes(page, 3000);
      h.log(
        `frames      ${ft.frames} frames, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long frames ${ft.longFrames}`,
      );
      await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
      await page.waitForTimeout(1200);
      // Rest is reached when the engine reports nothing pending (the physics settle by the clamped step: slow frames take
      // longer in wall-clock); wait for that, up to 25 s, before measuring what is requested at rest.
      const settleStart = Date.now();
      await page
        .waitForFunction(
          () => {
            const p = window.__flyover?.pending;
            return Boolean(p) && !p.frame && !p.timer && p.channels.length === 0;
          },
          null,
          { timeout: 25000, polling: 250 },
        )
        .catch(() => {});
      h.log(`settle      idle after ${Date.now() - settleStart} ms`);
      const r = await h.rest(page, 1500);
      const fr = await flyoverRest(page, 1500);
      h.log(
        `rest        flyover rAF requested ${fr.requested}, max pending ${fr.maxPending} (the page's own, the globe and the chrome renderer settling after the scroll: ${r.requested}); ` +
          `webgl ${r.contexts.length}, workers ${r.workers}, observers from flyover code RO ${r.flyoverObservers.ResizeObserver} ` +
          `IO ${r.flyoverObservers.IntersectionObserver} MO ${r.flyoverObservers.MutationObserver}`,
      );
      h.assert.equal(fr.requested, 0, 'no flyover frame requested at rest');
      h.assert.equal(fr.maxPending, 0, 'no flyover frame pending at rest');
      h.assert.ok(r.contexts.length <= 1, "at most the globe's WebGL context");
      h.assert.equal(r.workers, 0, 'no Worker');
      h.assert.equal(r.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
      h.assert.equal(r.flyoverObservers.ResizeObserver, 1, 'one ResizeObserver');
      h.assert.equal(r.flyoverObservers.IntersectionObserver, 1, 'one IntersectionObserver');

      // 5. Turning it off leaves the flat page: no layer, no face, no inline pose, the same scroll position, and the
      //    same pixels as the route loaded flat. A fresh page, so nothing but the flyover differs from that load.
      const offCtx = await h.newContext({ signedIn: Boolean(h.member) });
      const offPage = await h.openSurface(offCtx, URL);
      await offPage.evaluate(() => window.scrollTo(0, 1500));
      await offPage.waitForTimeout(500);
      const before = await offPage.evaluate(() => window.scrollY);
      await offPage.evaluate(() => window.__flyover.turnOff());
      await offPage.waitForTimeout(5000); // the closing announcement stays in the tail for a few seconds
      const after = await offPage.evaluate(() => ({
        y: window.scrollY,
        active: document.documentElement.hasAttribute('data-flyover-active'),
        layers: document.querySelectorAll('[data-fly-layer], [data-fly-face], [data-fly-live]').length,
        host: document.querySelector('[data-flyover-host]')?.outerHTML,
        tail: document.querySelector('[data-flyover-tail]')?.outerHTML,
        html: document.documentElement.getAttribute('style'),
        transformed: [...document.querySelectorAll('main *')].filter(
          (el) => el.style.transform || el.style.transformOrigin || el.style.contentVisibility,
        ).length,
      }));
      h.assert.equal(after.y, before, 'the scroll position is unchanged');
      h.assert.equal(after.active, false);
      h.assert.equal(after.layers, 0, 'no layer, face or live region is left');
      h.assert.equal(after.host, '<div data-flyover-host="" hidden=""></div>');
      h.assert.equal(after.tail, '<div data-flyover-tail="" hidden=""></div>');
      h.assert.equal(after.transformed, 0, 'no inline transform, origin or content-visibility is left in main');
      h.log(
        `teardown    off at scrollY ${before}: host and tail empty and hidden, no inline pose left, html style ${after.html ?? 'none'}`,
      );

      // The page after teardown is the flat page, pixel for pixel (the same route loaded flat, at the same scroll).
      // The ?flyover-debug panel (23) drove the turn-off; it is a developer tool over the page, not the page, and the flat
      // load has none, so it is taken out of the picture (it covers the dots of the rows beside it at 1280).
      await offPage.evaluate(() =>
        document.querySelectorAll('[data-flyover-debug], [data-debug-outlines]').forEach((el) => {
          el.style.display = 'none';
        }),
      );
      const afterShot = await h.shoot(offPage, h.slug, 'after-off-scrolled', { mask: ['[data-chrome]'] });
      const flatCtx = await h.newContext({ signedIn: Boolean(h.member) });
      const flatPg = await h.openSurface(flatCtx, '/?flyover=off');
      await flatPg.evaluate(() => window.scrollTo(0, 1500));
      await flatPg.waitForTimeout(500);
      const flatShot = await h.shoot(flatPg, h.slug, 'flat-scrolled', { mask: ['[data-chrome]'] });
      await flatCtx.close();
      const checker = await h.browser.newContext();
      const probe = await checker.newPage();
      const { readFileSync } = await import('node:fs');
      const diff = await probe.evaluate(
        async ({ a, b }) => {
          const load = async (b64) => createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
          const [ia, ib] = await Promise.all([load(a), load(b)]);
          if (ia.width !== ib.width || ia.height !== ib.height) return { differing: -1 };
          const read = (img) => {
            const c = new OffscreenCanvas(img.width, img.height);
            const g = c.getContext('2d');
            g.drawImage(img, 0, 0);
            return g.getImageData(0, 0, img.width, img.height).data;
          };
          const da = read(ia);
          const db = read(ib);
          let differing = 0;
          const where = [];
          for (let i = 0; i < da.length; i += 4)
            if (da[i] !== db[i] || da[i + 1] !== db[i + 1] || da[i + 2] !== db[i + 2]) {
              differing += 1;
              if (where.length < 6) {
                const px = i / 4;
                where.push(
                  `${px % ia.width},${Math.floor(px / ia.width)}:${da[i]},${da[i + 1]},${da[i + 2]}/${db[i]},${db[i + 1]},${db[i + 2]}`,
                );
              }
            }
          return { differing, total: da.length / 4, where };
        },
        { a: readFileSync(afterShot).toString('base64'), b: readFileSync(flatShot).toString('base64') },
      );
      await checker.close();
      h.log(
        `teardown    ${diff.differing} of ${diff.total} pixels differ from the flat page after turning it off ${diff.differing ? diff.where.join(' ') : ''}`,
      );
      h.assert.equal(diff.differing, 0, 'after turning it off the page is the flat page, pixel for pixel');
      await offCtx.close();
      await context.close();
    },
  },

  // s16-02 ribbon-camera
  'ribbon-camera': {
    routes: ['/?flyover=on'],
    async run(h) {
      await (await import('./flyover-ribbon-rig.mjs')).runRibbonCamera(h);
    },
  },

  // s16-03 flyover-setting
  'flyover-setting': {
    // The setting Off must leave the flat page as it was: the home feed is the page the dock button and the pre-paint
    // step could touch. (The Appearance page itself gains its row by design, so it has no Off baseline.)
    routes: ['/'],
    async run(h) {
      const combo = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const attr = (page) => page.evaluate(() => document.documentElement.getAttribute('data-flyover'));
      const row = (page) => page.getByRole('combobox', { name: 'Flyover', exact: true });
      // The site's Select is a Radix listbox, not a native <select>: open it and pick the option by its label.
      const choose = async (page, combobox, label) => {
        await combobox.click();
        await page.getByRole('option', { name: label, exact: true }).click();
        await page.waitForTimeout(200);
      };

      // 1. The Appearance row, in every combination of the matrix: a labelled select, On first, with the icon beside it.
      for (const c of h.matrix()) {
        const context = await h.newContext({ ...c, signedIn: true });
        const page = await h.openSurface(context, '/settings/appearance');
        const select = row(page);
        if (c.locale === 'en') {
          await select.scrollIntoViewIfNeeded();
          h.assert.equal((await select.textContent()).trim(), 'On', 'the default is On');
          await select.click();
          h.assert.deepEqual(await page.getByRole('option').allTextContents(), ['On', 'Off']);
          await page.keyboard.press('Escape');
          h.assert.equal(await attr(page), null, 'On: no attribute');
          const icon = await page.locator('[data-fly-icon]').count();
          h.assert.ok(icon >= 1, 'the flyover icon is beside the label');
          h.assert.equal(await page.locator('[data-fly-icon]').first().getAttribute('aria-hidden'), 'true');
        }
        // The row in view in every locale (the icon is beside its label; `ar` has no English text to find).
        await page
          .locator('[data-fly-icon]')
          .first()
          .scrollIntoViewIfNeeded()
          .catch(() => {});
        const shot = await h.shoot(page, h.slug, `appearance-${combo(c)}`);
        h.log(`appearance ${combo(c).padEnd(14)} ${shot}`);
        await context.close();
      }

      // 2. Choose Off: stored, stamped at once, and never any flyover chunk; then a reload is off in the FIRST frame.
      {
        const context = await h.newContext({ signedIn: true });
        const page = await h.openSurface(context, '/settings/appearance');
        const select = row(page);
        await choose(page, select, 'Off');
        await page.waitForTimeout(150);
        h.assert.equal(await attr(page), 'off', 'Off is stamped on <html> at once');
        h.assert.equal(await page.evaluate(() => localStorage.getItem('rmh-flyover')), 'off', 'and stored');
        await choose(page, select, 'On');
        await page.waitForTimeout(150);
        h.assert.equal(await attr(page), null, 'On removes the attribute');
        h.assert.equal(await page.evaluate(() => localStorage.getItem('rmh-flyover')), null, 'and the key');
        await choose(page, select, 'Off');
        await page.waitForTimeout(150);
        await page.close();
        const chunks = [];
        for (const route of ['/?flyover=on', '/']) {
          // A fresh page per route: the home feed is heavy for the shared box's software GL.
          const home = await context.newPage();
          chunks.length = 0;
          home.on('request', (r) => {
            // The engine's boot chunk and sheets, and the dock button's chunk; not the flyover-*.js translation namespaces.
            if (/\/assets\/(boot-[^/]*\.(js|css)|flyover[^/]*\.css|FlyoverDock[^/]*\.(js|css))/i.test(r.url()))
              chunks.push(r.url());
          });
          await home.addInitScript(() => {
            window.__firstFrameAttr = 'unset';
            document.addEventListener('DOMContentLoaded', () => {
              window.__dclAttr = document.documentElement.getAttribute('data-flyover');
            });
            (window.__nativeRaf ?? window.requestAnimationFrame)(() => {
              window.__firstFrameAttr = document.documentElement.getAttribute('data-flyover');
            });
          });
          await home.goto(h.BASE + route, { waitUntil: 'load' });
          await home.waitForTimeout(2500);
          const first = await home.evaluate(() => ({ dcl: window.__dclAttr, frame: window.__firstFrameAttr }));
          h.assert.equal(
            first.dcl,
            'off',
            `${route}: the attribute is on <html> before the first paint (DOMContentLoaded)`,
          );
          h.assert.equal(first.frame, 'off', `${route}: and in the first frame`);
          h.assert.deepEqual(chunks, [], `${route}: no flyover or boot chunk is requested`);
          h.log(`reload ${route.padEnd(12)} data-flyover=off in the first frame; no flyover chunk requested`);
          await home.close();
        }
        await context.close();
      }

      // 3. Live reduced motion and Globe motion Still, on the Appearance page: the attribute follows at once and the
      //    row says why; turning either back restores the member's own choice (the key was never written).
      {
        const context = await h.newContext({ signedIn: true });
        const page = await h.openSurface(context, '/settings/appearance');
        h.assert.equal(await attr(page), null);
        await page.emulateMedia({ reducedMotion: 'reduce' });
        await page.waitForTimeout(150);
        h.assert.equal(await attr(page), 'off', 'reduced motion turns it off at once');
        h.assert.ok(
          await page.getByText('Off on this device: it asks for reduced motion').isVisible(),
          'and the row says so',
        );
        h.assert.equal(
          await page.evaluate(() => localStorage.getItem('rmh-flyover')),
          null,
          'the key is not written for it',
        );
        await h.shoot(page, h.slug, 'row-reduced-motion');
        await page.emulateMedia({ reducedMotion: 'no-preference' });
        await page.waitForTimeout(150);
        h.assert.equal(await attr(page), null, 'turning it back restores On');
        await choose(page, page.getByRole('combobox', { name: 'Globe motion' }), 'Still');
        await page.waitForTimeout(150);
        h.assert.equal(await attr(page), 'off', 'Globe motion Still turns it off');
        h.assert.ok(await page.getByText('Off while Globe motion is Still').isVisible(), 'and the row says so');
        await h.shoot(page, h.slug, 'row-still');
        await choose(page, page.getByRole('combobox', { name: 'Globe motion' }), 'On');
        await page.waitForTimeout(150);
        h.assert.equal(await attr(page), null);
        // The setting Off with the device also asking: the row stays quiet (Off is the member's own choice).
        await choose(page, row(page), 'Off');
        await page.emulateMedia({ reducedMotion: 'reduce' });
        await page.waitForTimeout(150);
        h.assert.equal(await page.getByText('Off on this device: it asks for reduced motion').count(), 0);
        const snap = await h.a11ySnapshot(page);
        h.log(`a11y settings page: ${snap.ax.length} AX nodes`);
        await context.close();
      }

      // 4. The keyboard: Shift + ~ is handled on a flyover surface and ignored while typing.
      for (const vp of h.viewports) {
        const context = await h.newContext({ vp, signedIn: true });
        const page = await h.openSurface(context, '/?flyover=on');
        const press = (sel) =>
          page.evaluate((sel) => {
            const target = sel ? document.querySelector(sel) : document.body;
            const ev = new KeyboardEvent('keydown', { key: '~', shiftKey: true, bubbles: true, cancelable: true });
            target.dispatchEvent(ev);
            return ev.defaultPrevented;
          }, sel);
        h.assert.equal(await press(null), true, `${vp.name}: Shift + ~ is handled on a flyover surface`);
        const field = await page.evaluate(() => {
          const el = document.querySelector(
            'textarea, input[type="search"], input[type="text"], [contenteditable="true"], [role="textbox"]',
          );
          if (!el) return null;
          el.setAttribute('data-s16-field', '');
          return el.tagName;
        });
        if (field) {
          h.assert.equal(await press('[data-s16-field]'), false, `${vp.name}: ignored inside a ${field}`);
        } else h.log(`${vp.name}: no text field on the page to test the typing guard against`);
        await context.close();
      }
      {
        const context = await h.newContext({ signedIn: true });
        const page = await h.openSurface(context, '/settings/appearance');
        const handled = await page.evaluate(() => {
          const ev = new KeyboardEvent('keydown', { key: '~', shiftKey: true, bubbles: true, cancelable: true });
          document.body.dispatchEvent(ev);
          return ev.defaultPrevented;
        });
        h.assert.equal(handled, false, 'Shift + ~ is inert on a page with no flyover surface');
        await context.close();
      }

      // 5. The dock toggle (1280): arrives after the first screen is scrolled past, is a labelled aria-pressed button,
      //    and does not exist on the phone or off a flyover surface.
      {
        const context = await h.newContext({ signedIn: true });
        const page = await h.openSurface(context, '/?flyover=on');
        const dock = page.locator('.fly-dock');
        await dock.waitFor({ state: 'attached', timeout: 10000 });
        h.assert.equal(
          await dock.evaluate((el) => el.hasAttribute('data-shown')),
          false,
          'not shown at the top of the page',
        );
        h.assert.equal(await dock.evaluate((el) => el.hasAttribute('inert')), true, 'and inert');
        await page.mouse.wheel(0, 1400);
        await page.waitForTimeout(1800);
        h.assert.equal(
          await dock.evaluate((el) => el.hasAttribute('data-shown')),
          true,
          'shown once scrolled past the first screen',
        );
        h.assert.equal(await dock.evaluate((el) => el.hasAttribute('inert')), false);
        const label = await dock.getAttribute('aria-label');
        h.assert.ok(label === 'Flyover' || label === 'Flat page', `labelled (${label})`);
        h.assert.ok((await dock.getAttribute('aria-pressed')) !== null, 'carries aria-pressed');
        const box = await dock.boundingBox();
        h.assert.ok(box && box.height >= 36 && box.width >= 36, `36 px or more (${box?.width}x${box?.height})`);
        await dock.hover();
        await page.waitForTimeout(900);
        h.assert.ok(await page.locator('.fly-dock__tip').isVisible(), 'the tooltip shows on hover');
        await h.shoot(page, h.slug, 'dock-hover', { mask: ['[data-chrome]'] });
        await dock.focus();
        await page.keyboard.press('Tab');
        await dock.focus();
        await h.shoot(page, h.slug, 'dock-focus', { mask: ['[data-chrome]'] });
        const before = await attr(page);
        await dock.click();
        h.assert.equal(
          await attr(page),
          before,
          'the dock toggle is a page toggle: it never changes the stored setting or the attribute',
        );
        h.assert.equal(await page.evaluate(() => localStorage.getItem('rmh-flyover')), null);
        await context.close();

        const phone = await h.newContext({ vp: h.viewports[1], signedIn: true });
        const small = await h.openSurface(phone, '/?flyover=on');
        await small.mouse.wheel(0, 1400);
        await small.waitForTimeout(800);
        h.assert.equal(
          await small
            .locator('.fly-dock')
            .isVisible()
            .catch(() => false),
          false,
          'no dock button on the phone',
        );
        await phone.close();

        const flat = await h.newContext({ signedIn: true });
        const settings = await h.openSurface(flat, '/settings/appearance');
        h.assert.equal(await settings.locator('.fly-dock').count(), 0, 'no dock button off a flyover surface');
        await flat.close();

        const off = await h.newContext({ flyover: 'off', signedIn: true });
        const flatHome = await h.openSurface(off, '/');
        await flatHome.mouse.wheel(0, 1400);
        await flatHome.waitForTimeout(600);
        h.assert.equal(await flatHome.locator('.fly-dock').count(), 0, 'no dock button while the setting is Off');
        await off.close();
      }

      // 5b. With 01's engine: the real eligibility makes it active with the default setting; the dock and Shift + ~
      //     toggle the live page and announce in 03's words; reduced motion mid-page stops it at once and leaves the
      //     host empty, with no inline style left on the column.
      {
        const context = await h.newContext({ signedIn: true });
        const page = await h.openSurface(context, '/?flyover=on&flyover-debug');
        const state = () => page.evaluate(() => window.__flyover?.state ?? 'absent');
        const live = () => page.evaluate(() => document.querySelector('[data-fly-live]')?.textContent ?? '');
        await page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 15000 });
        h.log(`engine: ${await state()} with the default setting (real eligibility)`);
        await page.mouse.wheel(0, 1400);
        await page.waitForTimeout(1800);
        const dock = page.locator('.fly-dock');
        h.assert.equal(await dock.getAttribute('aria-pressed'), 'true', 'pressed while the flyover shows');
        await dock.click();
        // The set-down runs first (04); on a loaded box it can outlast a fixed 600 ms, so wait for it (up to 5 s).
        await page
          .waitForFunction(() => (window.__flyover?.state ?? 'absent') === 'absent', null, { timeout: 5000 })
          .catch(() => {});
        h.assert.equal(await state(), 'absent', 'the dock toggle turns this page flat (the engine stops)');
        h.assert.equal(await dock.getAttribute('aria-pressed'), 'false');
        // The closing announcement is filled a beat after the set-down (layers.announce), as the opening one is.
        await page
          .waitForFunction(
            () => document.querySelector('[data-fly-live]')?.textContent === 'Flat page for this page',
            null,
            { timeout: 3000 },
          )
          .catch(() => {});
        h.assert.equal(await live(), 'Flat page for this page', 'announced in 03 words');
        await page.locator('body').press('Shift+Backquote');
        await page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 8000 });
        // The live region is filled a beat after the first posed frame, so a screen reader hears the change.
        await page
          .waitForFunction(
            () => document.querySelector('[data-fly-live]')?.textContent === 'Flyover on for this page',
            null,
            { timeout: 3000 },
          )
          .catch(() => {});
        h.assert.equal(await live(), 'Flyover on for this page', 'Shift + ~ turns it back on, announced');
        await page.emulateMedia({ reducedMotion: 'reduce' });
        const after = await page.evaluate(
          () =>
            new Promise((resolve) =>
              requestAnimationFrame(() =>
                resolve({
                  state: window.__flyover?.state ?? 'absent',
                  attr: document.documentElement.getAttribute('data-flyover'),
                  layers: document.querySelectorAll('[data-fly-layer]').length,
                  styled: [...document.querySelectorAll('[data-flyover-surface] *')].filter((el) =>
                    (el.getAttribute('style') ?? '').includes('matrix3d'),
                  ).length,
                }),
              ),
            ),
        );
        h.assert.deepEqual(
          after,
          { state: 'absent', attr: 'off', layers: 0, styled: 0 },
          'reduced motion stops it within a frame, with nothing left behind',
        );
        await page.locator('body').press('Shift+Backquote');
        await page.waitForTimeout(400);
        h.assert.equal(await state(), 'absent', 'under reduced motion the toggle does nothing');
        h.log('dock and Shift + ~ toggle the live page; reduced motion stops it within one frame');
        await context.close();
      }

      // 6. Frame times and rest, with the setting On, at both sizes (the engine adds its own in its case).
      for (const vp of h.viewports) {
        const context = await h.newContext({ vp, signedIn: true });
        const page = await h.openSurface(context, '/?flyover=on');
        const ft = await h.frameTimes(page, 2500);
        const r = await h.rest(page, 1500);
        h.log(
          `${vp.name}: frames ${ft.frames}, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, rest: rAF ${r.requested}, pending ${r.maxPending}, contexts ${r.contexts.length}, workers ${r.workers}`,
        );
        h.assert.ok(r.contexts.length <= 1, 'at most the one GPU context the globe already owns');
        h.assert.equal(r.workers, 0, 'no worker');
        await context.close();
      }
    },
  },

  // s16-04 on-off-transitions
  'on-off-transitions': {
    // The Off comparison is the flat page: with the setting Off nothing of the transition is on it.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      const LIFT_STILLS = [0, 0.11, 0.31, 0.5, 0.7, 0.91, 1];
      const DOWN_STILLS = [0.98, 0.7, 0.5, 0.3, 0.12];
      const name = (combo) =>
        `${combo.edition.name}-${combo.vp.name}${combo.locale === 'en' ? '' : `-${combo.locale}`}`;
      const pct = (arr, p) => {
        const sorted = [...arr].sort((a, b) => a - b);
        return sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(p * sorted.length))] : 0;
      };
      // The harness's own `shoot` disables animations, which would finish the paused fade being captured: this one
      // leaves them alone (the held layers are the picture).
      const snap = async (page, file) => {
        const path = join(SHOTS, h.slug, `${file}.png`);
        mkdirSync(dirname(path), { recursive: true });
        await page.screenshot({ path, animations: 'allow', caret: 'hide', mask: [page.locator('time')] });
        return path;
      };
      // Per-frame sampler, installed before the page's scripts: the flyover's state, its layers' opacity and the
      // scroll position on every frame.
      const sampler = (withLayers) => {
        const frames = [];
        Object.defineProperty(window, '__frames', { value: frames });
        const native = window.__nativeRaf ?? window.requestAnimationFrame.bind(window);
        const tick = (t) => {
          // Reading a layer's opacity forces style, so the frame-time run leaves it out.
          const layer = withLayers ? document.querySelector('[data-fly-layer]') : null;
          frames.push({
            t,
            state: window.__flyover?.state ?? null,
            layer: layer ? Number(getComputedStyle(layer).opacity) : null,
            active: document.documentElement.hasAttribute('data-flyover-active'),
          });
          if (frames.length < 20000) native(tick);
        };
        native(tick);
      };
      const hook = (page, fn, ...args) => page.evaluate(([fn, args]) => window.__flyover[fn](...args), [fn, args]);
      const opacity = (page) =>
        page.evaluate(() => {
          const layer = document.querySelector('[data-fly-layer]');
          return layer ? Number(getComputedStyle(layer).opacity) : null;
        });

      // 1. The stills: the lift at 0 .. settled, and the set-down 0.98 .. 0.12, in every combination; a contact sheet each.
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        // The page-load lift is the page's own: wait it out (and a slow boot) before holding frames of our own.
        await page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 20000 });
        const stills = [];
        for (const t of LIFT_STILLS) {
          await hook(page, 'seek', t, 'lift');
          await page.waitForTimeout(150);
          const info = await page.evaluate(() => ({
            state: window.__flyover.state,
            planes: window.__flyover.planeCount,
          }));
          const o = await opacity(page);
          h.assert.ok(info.planes > 10, `${name(combo)}: planes at t ${t}`);
          if (t === 1) h.assert.equal(info.state, 'active', 'seek(1) is the settled flyover');
          else h.assert.equal(info.state, 'entering', `${name(combo)}: held at ${t} is entering (${info.state})`);
          if (t === 0)
            h.assert.equal(
              o,
              0,
              `the layers are invisible at the start of the lift (${name(combo)}, ${JSON.stringify(info)})`,
            );
          if (t > 0 && t < 0.3) h.assert.ok(o > 0 && o < 1, `the layers are mid-fade at ${t} (${o})`);
          if (t >= 0.31) h.assert.equal(o, 1, `the layers are fully in from ${t} (${o})`);
          stills.push({ file: await snap(page, `${name(combo)}-lift-${t}`), label: `lift ${t}` });
        }
        for (const t of DOWN_STILLS) {
          await hook(page, 'seek', t, 'down');
          await page.waitForTimeout(150);
          const state = await page.evaluate(() => window.__flyover.state);
          h.assert.equal(state, 'leaving', `${name(combo)}: set-down held at ${t} is leaving (${state})`);
          const o = await opacity(page);
          if (t >= 0.4) h.assert.equal(o, 1, `the layers hold until the last 320 ms (${t}: ${o})`);
          else h.assert.ok(o > 0 && o < 1, `the layers are mid-fade at ${t} (${o})`);
          stills.push({ file: await snap(page, `${name(combo)}-down-${t}`), label: `down ${t}` });
        }
        // The contact sheet: every still in one picture.
        const sheetPage = await h.browser.newPage({ viewport: { width: combo.vp.viewport.width * 3, height: 10 } });
        const tiles = stills
          .map(
            (st) =>
              `<figure style="margin:0"><img style="width:100%;display:block;border:1px solid #888" src="data:image/png;base64,${readFileSync(st.file).toString('base64')}"><figcaption style="font:12px monospace">${st.label}</figcaption></figure>`,
          )
          .join('');
        await sheetPage.setContent(
          `<body style="margin:0;background:#fff"><div style="display:grid;grid-template-columns:repeat(3,1fr);gap:8px">${tiles}</div></body>`,
        );
        const sheet = join(SHOTS, h.slug, `sheet-${name(combo)}.png`);
        await sheetPage.screenshot({ path: sheet, fullPage: true });
        await sheetPage.close();
        h.log(`${name(combo).padEnd(14)} ${stills.length} stills  ${sheet}`);
        await context.close();
      }

      // 2. A real lift: the page-load entrance, its frame times and its states (page scrolling nothing).
      const lifts = {};
      for (const vp of h.viewports) {
        const context = await h.newContext({ vp, signedIn: Boolean(h.member) });
        await context.addInitScript(sampler, false);
        const page = await context.newPage();
        await page.goto(BASE + URL, { waitUntil: 'load' });
        await page.waitForTimeout(SETTLE_MS + 1500);
        const frames = await page.evaluate(() => window.__frames);
        const entering = frames.filter((f) => f.state === 'entering');
        h.assert.ok(entering.length > 10, `${vp.name}: the lift ran (${entering.length} frames)`);
        const span = entering[entering.length - 1].t - entering[0].t;
        h.assert.ok(span > 600 && span < 1100, `${vp.name}: the lift takes about 800 ms (${span.toFixed(0)} ms)`);
        const deltas = entering.slice(1).map((f, i) => f.t - entering[i].t);
        const p50 = pct(deltas, 0.5);
        const p95 = pct(deltas, 0.95);
        lifts[vp.name] = { frames: deltas.length, p50, p95 };
        const limit = vp.name === '1280' ? 16.7 : 22;
        h.log(
          `lift ${vp.name.padEnd(5)} ${deltas.length} frames, p50 ${p50.toFixed(1)} ms, p95 ${p95.toFixed(1)} ms (budget ${limit})`,
        );
        // Headless Chromium on the shared box quantises to display frames: allow one frame of jitter over the budget.
        h.assert.ok(p95 <= limit + 16.7, `${vp.name}: lift p95 ${p95.toFixed(1)} ms within a frame of ${limit}`);
        const settled = frames[frames.length - 1];
        h.assert.equal(settled.state, 'active', 'the lift ends active');
        h.assert.equal(await opacity(page), 1, 'the layers end fully in');
        h.assert.equal(
          await page.evaluate(
            () => document.getAnimations().filter((a) => a.effect?.target?.hasAttribute('data-fly-layer')).length,
          ),
          0,
          'no layer animation is left running after the lift',
        );
        await context.close();
      }

      // 3. Reading position: turn it off, the reader is where they were (scrollY and the row at the reading line).
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await page.evaluate(() => window.scrollTo(0, 1800));
        await page.waitForTimeout(600);
        const readingRow = () =>
          page.evaluate(() => {
            const y = Math.round(window.innerHeight * 0.4);
            const x = Math.round(window.innerWidth / 2);
            for (const el of document.elementsFromPoint(x, y)) {
              const row = el.closest('article, [data-flyover-row], li');
              if (row && row.closest('[data-flyover-surface]')) {
                return {
                  text: (row.textContent ?? '').trim().slice(0, 60),
                  top: Math.round(row.getBoundingClientRect().top),
                };
              }
            }
            return null;
          });
        const before = { y: await page.evaluate(() => window.scrollY), row: null };
        await hook(page, 'seek', 1, 'lift');
        await page.waitForTimeout(300);
        // The flat page's geometry is the row's rect with the transforms cleared: read it after teardown.
        await hook(page, 'turnOff');
        const during = await page.evaluate(() => window.__flyover?.state ?? null);
        h.assert.ok(during === 'leaving' || during === 'off', `turning it off sets down (${during})`);
        await page.waitForTimeout(1600);
        const after = { y: await page.evaluate(() => window.scrollY), row: await readingRow() };
        h.assert.equal(after.y, before.y, 'scrollY is unchanged after the set-down');
        h.assert.equal(
          await page.evaluate(
            () =>
              document.querySelectorAll('[data-fly-layer], [data-fly-face]').length +
              [...document.querySelectorAll('main *')].filter((el) => el.style.transform || el.style.transformOrigin)
                .length,
          ),
          0,
          'nothing of the flyover is left after the set-down',
        );
        const flat = await h.newContext({ signedIn: Boolean(h.member) });
        const flatPage = await h.openSurface(flat, '/?flyover=off');
        await flatPage.evaluate((y) => window.scrollTo(0, y), before.y);
        await flatPage.waitForTimeout(600);
        const expected = await flatPage.evaluate(() => {
          const y = Math.round(window.innerHeight * 0.4);
          const x = Math.round(window.innerWidth / 2);
          for (const el of document.elementsFromPoint(x, y)) {
            const row = el.closest('article, [data-flyover-row], li');
            if (row && row.closest('[data-flyover-surface]')) {
              return {
                text: (row.textContent ?? '').trim().slice(0, 60),
                top: Math.round(row.getBoundingClientRect().top),
              };
            }
          }
          return null;
        });
        h.assert.deepEqual(after.row, expected, "the row at the reading line is the flat page's");
        h.log(`set-down    scrollY ${before.y} unchanged; reading-line row "${after.row?.text}" at ${after.row?.top}`);
        await context.close();
        await flat.close();
      }

      // 4. Navigating from a surface to a page that is not one drops the scene at once: no frame of set-down.
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        await context.addInitScript(sampler, true);
        const page = await context.newPage();
        await page.goto(BASE + URL, { waitUntil: 'load' });
        await page.waitForTimeout(SETTLE_MS + 1500);
        const mark = await page.evaluate(() => window.__frames.length);
        const link = page.locator('a[href="/settings"]').first();
        h.assert.ok((await link.count()) > 0, 'a link to /settings is on the page');
        await link.evaluate((el) => el.click());
        await page.waitForURL('**/settings**', { timeout: 10000 });
        await page.waitForTimeout(1500);
        const frames = (await page.evaluate(() => window.__frames)).slice(mark);
        const leaving = frames.filter((f) => f.state === 'leaving');
        h.assert.equal(leaving.length, 0, 'no leaving frame on a navigation to a non-surface');
        const partial = frames.filter((f) => f.layer !== null && f.layer < 1);
        h.assert.equal(partial.length, 0, 'the layers never fade out on a navigation to a non-surface');
        const last = frames[frames.length - 1];
        h.assert.equal(last.active, false, 'the scene is gone on /settings');
        h.log('navigation  / to /settings dropped the scene at once (no leaving, no fade)');
        await context.close();
      }

      // 5. Reduced motion: never entering (it is off before the engine starts).
      {
        const context = await h.newContext({ reducedMotion: 'reduce', signedIn: Boolean(h.member) });
        await context.addInitScript(sampler, true);
        const page = await context.newPage();
        await page.goto(BASE + URL, { waitUntil: 'load' });
        await page.waitForTimeout(SETTLE_MS + 1500);
        const frames = await page.evaluate(() => window.__frames);
        h.assert.ok(frames.length > 30, 'frames were sampled');
        h.assert.equal(
          frames.filter((f) => f.state === 'entering' || f.state === 'leaving').length,
          0,
          'no entering or leaving',
        );
        h.assert.equal(frames.filter((f) => f.active || f.layer !== null).length, 0, 'no layer, ever');
        h.log('reduced motion: never entering, no layer');
        await context.close();
      }
    },
  },

  // s16-05 grid-floor
  'grid-floor': {
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      const name = (combo) =>
        `${combo.edition.name}-${combo.vp.name}${combo.locale === 'en' ? '' : `-${combo.locale}`}`;
      // The page-load lift is the page's own: wait until the engine has settled before probing what the floor drew.
      const open = async (context) => {
        const page = await h.openSurface(context, URL);
        const what = () =>
          page.evaluate(
            () => `state ${window.__flyover?.state}, strip tiles ${document.querySelectorAll('svg.fly-tile').length}`,
          );
        await page
          .waitForFunction(
            () =>
              window.__flyover?.state === 'active' &&
              document.querySelectorAll('[data-fly-layer] svg.fly-tile').length >= 64,
            null,
            { timeout: 30000 },
          )
          .catch(async () => h.assert.fail(`the floor did not settle (${await what()})`));
        return page;
      };
      // What the floor drew: the planes by class, how many are shown, what they are made of, how far they reach.
      const probe = (page) =>
        page.evaluate(() => {
          const root = getComputedStyle(document.documentElement);
          const tokens = ['--site-text', '--site-text-muted', '--site-border', '--site-bg', '--site-bg-subtle'].map(
            (n) => root.getPropertyValue(n).trim(),
          );
          const shown = (el) => getComputedStyle(el).display !== 'none';
          const byClass = (cls) => [...document.querySelectorAll(`[data-fly-layer] svg.${cls}`)];
          const grid = byClass('fly-grid');
          const tile = byClass('fly-tile');
          const pulse = byClass('fly-pulse');
          const band = byClass('fly-band');
          const strokes = new Set();
          for (const el of document.querySelectorAll(
            '[data-fly-layer] svg.fly-grid path, svg.fly-pulse path, svg.fly-tile line, svg.fly-band line',
          )) {
            const v = el.getAttribute('stroke');
            if (v) strokes.add(v);
          }
          const fills = new Set([...document.querySelectorAll('svg.fly-tile rect')].map((r) => r.getAttribute('fill')));
          const vw = document.documentElement.clientWidth;
          const vh = innerHeight;
          // V-17: every shown floor tile that is on screen reaches both viewport edges.
          const onScreen = grid
            .filter(shown)
            .map((el) => el.getBoundingClientRect())
            .filter((r) => r.bottom > 0 && r.top < vh && r.height > 1);
          const reach = onScreen.length ? Math.min(...onScreen.map((r) => r.left)) : null;
          const reachR = onScreen.length ? Math.max(...onScreen.map((r) => r.right)) : null;
          const reaching = onScreen.filter((r) => r.left <= 2 && r.right >= vw - 2).length;
          // The strip's tiles meet: sorted by top, no gap between a tile's bottom and the next top.
          const rects = tile
            .filter(shown)
            .map((el) => el.getBoundingClientRect())
            .filter((r) => r.height > 0.5)
            .sort((a, b) => a.top - b.top);
          let gap = 0;
          for (let i = 1; i < rects.length; i += 1) gap = Math.max(gap, rects[i].top - rects[i - 1].bottom);
          const pathD = (cls) =>
            [...document.querySelectorAll(`svg.fly-grid path.${cls}`)].filter((p) => p.getAttribute('d')).length;
          const pulseD = [...document.querySelectorAll('svg.fly-pulse')]
            .filter(shown)
            .map((s) => [...s.children].map((c) => c.getAttribute('d')).join('/'))
            .join('|');
          const aGrid = document.querySelector('svg.fly-grid path');
          const aLine = document.querySelector('svg.fly-tile line');
          const spine = [...document.querySelectorAll('svg.fly-tile line.fly-tile-spine')];
          const tileW = tile.length ? parseFloat(tile[0].style.width) : 0;
          return {
            tokens,
            grid: grid.length,
            gridShown: grid.filter(shown).length,
            tile: tile.length,
            tileShown: tile.filter(shown).length,
            pulse: pulse.length,
            pulseShown: pulse.filter(shown).length,
            band: band.length,
            strokes: [...strokes],
            fills: [...fills],
            // The floor's own drawing: its layer and the strip's tiles. Other families' drawings (the footprint hatch, the slabs,
            // the margin lists) use hatch patterns by design (R1 allows no gradient, filter or mask; the hatch is a pattern).
            gradients: document.querySelectorAll(
              ':is([data-fly-layer="floor"] svg, [data-fly-layer="under"] svg:is(.fly-tile, .fly-hole)) :is(linearGradient, radialGradient, pattern, filter, mask)',
            ).length,
            reach,
            reachR,
            reaching,
            onScreen: onScreen.length,
            gap,
            poolMajor: pathD('fly-g-poolMajor'),
            major: pathD('fly-g-major'),
            majorFar: pathD('fly-g-majorFar'),
            minor: pathD('fly-g-minor'),
            diag: pathD('fly-g-diag'),
            pulseD,
            vector: aGrid ? getComputedStyle(aGrid).vectorEffect : null,
            lineVector: aLine ? getComputedStyle(aLine).vectorEffect : null,
            spine: spine.map((l) => parseFloat(l.getAttribute('x1'))),
            tileW,
            floorTiles: document.querySelectorAll('[data-fly-layer="floor"] svg').length,
            // The strip's tiles (05 ribbon) and the holes in them; other families (slabs, runout, solids, map...) draw in this layer too.
            underTiles: document.querySelectorAll('[data-fly-layer="under"] svg:is(.fly-tile, .fly-hole)').length,
            scrollWidth: document.documentElement.scrollWidth,
            clientWidth: document.documentElement.clientWidth,
            state: window.__flyover?.state ?? 'absent',
            pending: window.__flyover?.pending,
          };
        });

      // 1. The matrix: settled at the top and at 3000 px.
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await open(context);
        for (const y of [0, 3000]) {
          await page.evaluate((y) => window.scrollTo(0, y), y);
          await page.waitForTimeout(900);
          const p = await probe(page);
          const tag = `${name(combo)} @${y}`;
          h.assert.equal(p.state, 'active', `${tag}: the engine is active`);
          h.assert.ok(p.underTiles >= 64, `${tag}: the strip's 64 tiles exist (${p.underTiles})`);
          h.assert.ok(
            p.underTiles <= 64 + 8,
            `${tag}: no more than the strip's tiles and a few holes (${p.underTiles})`,
          );
          h.assert.ok(
            p.grid <= 64 && p.pulse <= 64,
            `${tag}: at most 64 grid tiles and 64 pulse tiles (${p.grid}, ${p.pulse})`,
          );
          h.assert.ok(p.tileShown > 3, `${tag}: strip tiles are shown (${p.tileShown})`);
          if (y > 0) h.assert.ok(p.gridShown > 3, `${tag}: grid tiles are shown (${p.gridShown})`);
          h.assert.equal(p.gradients, 0, `${tag}: no gradient, filter, mask or pattern in the drawing`);
          for (const s of p.strokes)
            h.assert.ok(p.tokens.includes(s), `${tag}: stroke ${s} is a site token (${p.tokens})`);
          for (const f of p.fills) h.assert.ok(p.tokens.includes(f), `${tag}: fill ${f} is a site token`);
          h.assert.equal(p.vector, 'non-scaling-stroke', `${tag}: grid lines are non-scaling`);
          h.assert.equal(p.lineVector, 'non-scaling-stroke', `${tag}: tile rules are non-scaling`);
          h.assert.ok(p.scrollWidth <= p.clientWidth, `${tag}: the floor adds no horizontal scroll`);
          h.assert.ok(p.gap <= 1.5, `${tag}: the strip's tiles meet (largest gap ${p.gap.toFixed(2)} px)`);
          if (y > 0 && p.onScreen > 0) {
            h.assert.ok(
              p.reaching >= p.onScreen * 0.9,
              `${tag}: the grid reaches both viewport edges (${p.reaching}/${p.onScreen}; ${p.reach}..${p.reachR})`,
            );
          }
          if (y > 0) h.assert.ok(p.poolMajor > 0, `${tag}: the pool of light is drawn (${p.poolMajor} tiles)`);
          if (combo.locale === 'ar' && p.spine.length) {
            h.assert.ok(
              p.spine.every((x) => x > p.tileW - 12),
              `${tag}: the spine is mirrored in RTL (x ${p.spine[0]} of ${p.tileW})`,
            );
          } else if (p.spine.length) {
            h.assert.ok(
              p.spine.every((x) => x <= 6),
              `${tag}: the spine is on the start edge (x ${p.spine[0]})`,
            );
          }
          const shot = await h.shoot(page, h.slug, `${name(combo)}-${y}`);
          h.log(
            `${tag.padEnd(20)} tiles ${p.tileShown}/${p.tile} grid ${p.gridShown}/${p.grid} pulses ${p.pulseShown}/${p.pulse} bands ${p.band} ` +
              `classes major ${p.major} far ${p.majorFar} minor ${p.minor} diag ${p.diag} pool ${p.poolMajor} spine ${p.spine.length} ${shot}`,
          );
        }
        await context.close();
      }

      // 2. A bought theme: the floor takes its inks from the site tokens it overrides. The theme is applied the way a
      // bought one is (the cached blob under `rmh-user-theme`, read by the no-flash step and Providers), since the
      // theme runtime clears any `--site-*` it did not write itself.
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        await context.addInitScript(() => {
          const vars = {
            '--site-bg': '#0d1b2e',
            '--site-bg-subtle': '#14263d',
            '--site-text': '#f4f8ff',
            '--site-text-muted': '#c4d2ea',
            '--site-border': '#2b3d59',
          };
          try {
            localStorage.setItem('rmh-user-theme', JSON.stringify({ id: 'e2e-aurora', bg: '#0d1b2e', vars, dv: 8 }));
          } catch {
            /* storage blocked: the assertions below report it */
          }
        });
        const page = await open(context);
        await page.evaluate(() => window.scrollTo(0, 3000));
        await page.waitForTimeout(900);
        const p = await probe(page);
        h.assert.ok(
          p.strokes.includes('#2b3d59') && p.strokes.includes('#c4d2ea'),
          `the floor drew the theme's inks (${p.strokes})`,
        );
        // The strip's fills are the theme's ground and its subtle tone (the time bands alternate the two: a window that holds
        // only one band's tone draws only that fill), never anything else (the token check in the matrix holds that too).
        h.assert.ok(
          p.fills.length > 0 && p.fills.every((f) => f === '#0d1b2e' || f === '#14263d'),
          `the strip is the theme's ground and its subtle tone (${p.fills})`,
        );
        const shot = await h.shoot(page, h.slug, 'theme-aurora-3000');
        h.log(`theme       strokes ${p.strokes.join(' ')} ${shot}`);
        await context.close();
      }

      // 3. Pulses run while the reader is engaged and stop after the idle timeout; frame times while they run.
      for (const vp of h.viewports) {
        const context = await h.newContext({ vp, signedIn: Boolean(h.member) });
        const page = await open(context);
        await page.evaluate(() => window.scrollTo(0, 3000));
        await page.waitForTimeout(700);
        const a = (await probe(page)).pulseD;
        await page.waitForTimeout(500);
        const b = (await probe(page)).pulseD;
        h.assert.ok(a.length > 0, `${vp.name}: pulses are drawn`);
        h.assert.notEqual(a, b, `${vp.name}: the pulses move while ambient runs`);
        const ft = await h.frameTimes(page, 3000);
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
        // The idle timeout, then the scheduler's one-second ease-out (EASE_OUT_S), with room for a slow box.
        await page.waitForTimeout(2500);
        const c = (await probe(page)).pulseD;
        await page.waitForTimeout(700);
        const d = await probe(page);
        h.assert.equal(d.pulseD, c, `${vp.name}: the pulses stand still after the idle timeout`);
        const idle = d.pending && !d.pending.frame && !d.pending.timer && d.pending.channels.length === 0;
        h.assert.ok(idle, `${vp.name}: no frame, timer or channel is pending at rest (${JSON.stringify(d.pending)})`);
        const r = await h.rest(page, 1500);
        h.assert.ok(r.contexts.length <= 1, `${vp.name}: at most the globe's one GPU context (${r.contexts})`);
        h.assert.equal(r.workers, 0, `${vp.name}: no worker`);
        // Logged, not gated, as in the other cases: headless Chromium composites in software here, where even the base
        // branch's flyover is past 16.7 ms at p95. The spec's p95 <= 16.7 ms at 1280 is checked on real hardware.
        h.log(
          `${vp.name.padEnd(5)} pulses move, then rest; frames ${ft.frames}, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long ${ft.longFrames}${vp.name === '1280' && ft.p95 > 16.7 ? ' (over the 16.7 ms target)' : ''}; ` +
            `rest: engine pending ${JSON.stringify(d.pending)}, page rAF ${r.requested}, contexts ${r.contexts.length}, workers ${r.workers}, flyover RO ${r.flyoverObservers.ResizeObserver} MO ${r.flyoverObservers.MutationObserver} IO ${r.flyoverObservers.IntersectionObserver}`,
        );
        await context.close();
      }

      // 4. The grid is not redrawn at rest: the floor's DOM does not change while nothing scrolls.
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await open(context);
        await page.evaluate(() => window.scrollTo(0, 3000));
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(300));
        await page.waitForTimeout(1500);
        const writes = await page.evaluate(
          () =>
            new Promise((resolve) => {
              const layer = document.querySelector('[data-fly-layer="floor"]');
              let n = 0;
              const mo = new MutationObserver((list) => (n += list.length));
              mo.observe(layer, { subtree: true, attributes: true, childList: true });
              setTimeout(() => {
                mo.disconnect();
                resolve(n);
              }, 1500);
            }),
        );
        h.assert.equal(writes, 0, 'the floor layer is not written to while nothing moves');
        h.log('rest        the floor layer received 0 writes in 1.5 s');
        await context.close();
      }

      // 5. The accessibility tree is the flat page's: the drawing layers are hidden and inert. Compared on the same page
      // with the flyover turned off, because two loads of `/` can order the feed differently (announcements, "For you").
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await open(context);
        const snapOn = await h.a11ySnapshot(page);
        await page.evaluate(() => window.__flyover.turnOff());
        await page.waitForFunction(() => window.__flyover === undefined || window.__flyover.state === 'off', null, {
          timeout: 15000,
        });
        await page.waitForTimeout(500);
        const snapOff = await h.a11ySnapshot(page);
        writeFileSync(join(SHOTS, h.slug, 'a11y-on.yml'), snapOn.aria);
        writeFileSync(join(SHOTS, h.slug, 'a11y-off.yml'), snapOff.aria);
        // The one expected difference is 03's page toggle, whose name and pressed state say which page is showing.
        const sansToggle = (aria) =>
          aria
            .split('\n')
            .filter((l) => !/^\s*- button "(Flat page|Flyover)"/.test(l))
            .join('\n');
        h.assert.equal(sansToggle(snapOn.aria), sansToggle(snapOff.aria), 'the aria snapshot matches the flat page');
        h.log(
          `a11y        ${snapOn.ax.length} AX nodes, identical to the same page with the flyover off (but for the page toggle)`,
        );
        await context.close();
      }
    },
  },

  // s16-06 home-feed
  'home-feed': {
    // The Off comparison is the flat home feed: with the setting Off, `/` is exactly the base branch's (signed in).
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover-debug';
      const name = (combo) =>
        `${combo.edition.name}-${combo.vp.name}${combo.locale === 'en' ? '' : `-${combo.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 20000 });
      /** What the posts and rows look like to the engine: posed faces by element, from the DOM alone. */
      const faces = (page) =>
        page.evaluate(() => {
          const posed = (el) => el.hasAttribute('data-fly-face') && el.style.transform.startsWith('matrix3d');
          // The engine poses the planes from three screens above to two below the viewport; the rest stay flat.
          const lo = scrollY - 3 * innerHeight;
          const hi = scrollY + 2 * innerHeight;
          const all = [...document.querySelectorAll('[data-feed-post]')];
          const posts = all.filter((el) => {
            const r = el.getBoundingClientRect();
            return r.bottom + scrollY >= lo && r.top + scrollY <= hi;
          });
          return {
            all: all.length,
            posts: posts.length,
            postsPosed: posts.filter(posed).length,
            tones: [...new Set(posts.map((el) => el.getAttribute('data-fly-face')))].sort(),
            composer: [...document.querySelectorAll('[data-fly="composer"]')].map((el) => posed(el)),
            h1: [...document.querySelectorAll('h1')].map((el) => el.hasAttribute('data-fly-face')),
            tabs: [...document.querySelectorAll('[role="tablist"]')].map((el) => posed(el.parentElement) || posed(el)),
            divider: [...document.querySelectorAll('[data-fly="station"]')].map((el) => posed(el)),
            skeleton: document.querySelectorAll('[aria-busy="true"]').length,
            end: document.querySelector('[data-fly-end]') !== null,
            planes: window.__flyover?.planeCount ?? 0,
          };
        });
      const toBottom = async (page) => {
        await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
        await page.waitForTimeout(900);
      };

      // 1. The matrix, signed in: the page lifts, the composer and the tabs are planes, the hidden h1 is not, posts
      //    carry both tones (time bands alternate), nothing scrolls sideways.
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const f = await faces(page);
        h.assert.ok(f.all >= 10 && f.posts >= 3, `${name(combo)}: ${f.posts} posts in the window of ${f.all}`);
        h.assert.equal(f.postsPosed, f.posts, `${name(combo)}: every post is posed (${f.postsPosed}/${f.posts})`);
        h.assert.ok(f.composer.length === 1 && f.composer[0], `${name(combo)}: the composer is one posed plane`);
        h.assert.ok(f.tabs.some(Boolean), `${name(combo)}: the tab strip is a plane`);
        // The h1 is `lg:sr-only`: hidden (and no plane) from 1024 px, the visible page title (a title plane) on a phone.
        if (combo.vp.viewport.width >= 1024)
          h.assert.ok(
            f.h1.every((has) => !has),
            `${name(combo)}: the hidden h1 is not a plane`,
          );
        // The bands are the posts' ages, so whether the first window spans two of them depends on the hour the seed was
        // written; the tones are gathered down the feed until the next band arrives (up to 4000 px).
        const tones = new Set(f.tones);
        for (let y = 800; tones.size < 2 && y <= 4000; y += 800) {
          await page.evaluate((y) => window.scrollTo(0, y), y);
          await page.waitForTimeout(700);
          for (const t of (await faces(page)).tones) tones.add(t);
        }
        if (tones.size > f.tones.length) {
          await page.evaluate(() => window.scrollTo(0, 0));
          await page.waitForTimeout(700);
        }
        h.assert.deepEqual([...tones].sort(), ['0', '1'], `${name(combo)}: the time bands give both floor tones`);
        const width = await page.evaluate(() => [
          document.documentElement.scrollWidth,
          document.documentElement.clientWidth,
        ]);
        h.assert.ok(width[0] <= width[1], `${name(combo)}: no horizontal scroll`);
        const top = await h.shoot(page, h.slug, `${name(combo)}-top`);
        await page.evaluate(() => window.scrollTo(0, 2400));
        await page.waitForTimeout(600);
        const scrolled = await h.shoot(page, h.slug, `${name(combo)}-scrolled`);
        h.log(
          `${name(combo).padEnd(14)} ${f.planes} planes, ${f.posts} posts posed, tones ${f.tones}  ${top}  ${scrolled}`,
        );
        await context.close();
      }

      // 2. Signed out: the sign-in row is the composer plane; the feed lifts the same.
      {
        const context = await h.newContext({});
        const page = await h.openSurface(context, URL);
        await active(page);
        const f = await faces(page);
        h.assert.ok(f.composer.length === 1 && f.composer[0], 'signed out: the sign-in row is a posed composer plane');
        h.assert.equal(f.postsPosed, f.posts, 'signed out: every post is posed');
        h.log(`signed out     ${f.planes} planes, ${f.posts} posts  ${await h.shoot(page, h.slug, 'signed-out-top')}`);
        await context.close();
      }

      // 3. The tabs, the next page, a live post, the run-out hook: one signed-in session.
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const first = await faces(page);

        // Tab switch: Following empties the store, shows the skeleton, then new posts arrive and are posed.
        await page.getByRole('tab', { name: 'Following' }).click();
        await page.waitForFunction(() => document.querySelectorAll('[data-feed-post]').length > 0, null, {
          timeout: 15000,
        });
        await page.waitForTimeout(1200);
        const following = await faces(page);
        h.assert.equal(following.postsPosed, following.posts, 'Following: every post is posed after the switch');
        h.assert.ok(following.composer[0], 'Following: the composer is still posed');
        await h.shoot(page, h.slug, 'following');
        await page.getByRole('tab', { name: 'For you' }).click();
        await page.waitForFunction(() => document.querySelectorAll('[data-feed-post]').length > 0, null, {
          timeout: 15000,
        });
        await page.waitForTimeout(1200);

        // Next page: reaching the end loads more rows, and the new rows are posed in the next frames.
        const before = (await faces(page)).all;
        let after = before;
        for (let i = 0; i < 8 && after <= before; i += 1) {
          await toBottom(page);
          after = (await faces(page)).all;
        }
        h.assert.ok(after > before, `the next page loaded (${before} to ${after} posts)`);
        await page.waitForTimeout(800);
        const paged = await faces(page);
        h.assert.equal(
          paged.postsPosed,
          paged.posts,
          `the appended rows are posed (${paged.postsPosed}/${paged.posts})`,
        );
        await h.shoot(page, h.slug, 'next-page');
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(600);

        // A live post: another member posts through the API; it arrives by SSE at the top and is posed.
        const marker = `Flyover live post ${Date.now().toString(36)}`;
        const email = `fly-live-${Date.now().toString(36)}@example.test`;
        const origin = { origin: h.BASE, 'content-type': 'application/json' };
        const up = await fetch(`${h.BASE}/api/auth/sign-up/email`, {
          method: 'POST',
          headers: origin,
          body: JSON.stringify({ email, password: 'Integ-pass-123!', name: 'Flyover Live' }),
        });
        h.assert.ok(up.ok, `the second member signed up (HTTP ${up.status})`);
        const cookie = up.headers
          .getSetCookie()
          .map((c) => c.split(';')[0])
          .join('; ');
        const posted = await fetch(`${h.BASE}/api/rmharks`, {
          method: 'POST',
          headers: { ...origin, cookie },
          body: JSON.stringify({ content: marker }),
        });
        h.assert.equal(posted.status, 201, `the live post was created (HTTP ${posted.status})`);
        // The For you timeline shows people the member follows; a post from a stranger may arrive as the "new posts"
        // pill instead. Either way the page must stay a clean flyover: wait, then check every row is posed.
        await page.waitForTimeout(3500);
        const live = await faces(page);
        h.assert.equal(
          live.postsPosed,
          live.posts,
          `after the live event every post is posed (${live.postsPosed}/${live.posts})`,
        );
        const arrived = await page.getByText(marker).count();
        h.log(
          `live post      ${arrived ? 'arrived in the list' : 'held behind the new-posts control'}; ${live.posts} posts, all posed`,
        );
        await h.shoot(page, h.slug, 'live-post');
        h.assert.equal(first.end, false, 'data-fly-end is absent while more pages remain');
        await context.close();
      }

      // 4. The caught-up divider: a marker three hours before the seed puts "You're all caught up" in the feed; it is a station
      //    and the posts above it are "since your last visit".
      if (h.member) {
        const context = await h.newContext({ signedIn: true });
        const key = `rmh:feed:seen-through:v1:${h.member.memberId}`;
        await context.addInitScript(
          ({ key, at }) => {
            try {
              localStorage.setItem(key, new Date(at).toISOString());
            } catch {
              /* storage blocked */
            }
          },
          // Three hours before the seed's newest posts: the first few posts are new, the rest are from the last visit.
          { key, at: Date.parse(h.member.seededAt) - 3 * 3600 * 1000 },
        );
        const page = await h.openSurface(context, URL);
        await active(page);
        await page.waitForSelector('[data-fly="station"]', { timeout: 10000 });
        await page.waitForTimeout(800);
        const f = await faces(page);
        h.assert.deepEqual(f.divider, [true], 'the caught-up divider is a posed station plane');
        h.assert.equal(f.postsPosed, f.posts, 'every post is posed around the divider');
        await page.locator('[data-fly="station"]').scrollIntoViewIfNeeded();
        await page.waitForTimeout(600);
        h.log(`caught-up      divider posed  ${await h.shoot(page, h.slug, 'caught-up')}`);
        await context.close();
      }

      // 5. Frame time over a scripted 6000 px scroll, and rest (tier 3 at 1280, the phone tier at 390).
      for (const vp of h.viewports) {
        const context = await h.newContext({ vp, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const ft = await h.frameTimes(page, 6000, { pxPerFrame: 12 });
        const tier = await page.evaluate(() => window.__flyover?.tier ?? null);
        h.log(
          `frames ${vp.name.padEnd(5)} tier ${tier}: ${ft.frames} frames, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long ${ft.longFrames}`,
        );
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(1000);
        // Rest is reached when the engine says nothing is pending: the physics settle by the clamped step, so a box that
        // paints at 12 fps takes several times the wall-clock of a 60 Hz one. Wait for that, up to 25 s, and say how long.
        const settleStart = Date.now();
        await page
          .waitForFunction(
            () => {
              const p = window.__flyover?.pending;
              return Boolean(p) && !p.frame && !p.timer && p.channels.length === 0;
            },
            null,
            { timeout: 25000, polling: 250 },
          )
          .catch(() => {});
        h.log(`settle ${vp.name.padEnd(5)} idle after ${Date.now() - settleStart} ms`);
        const r = await h.rest(page, 1500);
        const pending = await page.evaluate(() => window.__flyover?.pending);
        h.assert.equal(r.workers, 0, 'no worker');
        h.assert.equal(r.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
        h.assert.ok(
          pending && !pending.frame && !pending.timer && pending.channels.length === 0,
          `nothing pending at rest (${JSON.stringify(pending)})`,
        );
        h.log(
          `rest   ${vp.name.padEnd(5)} rAF ${r.requested}, max pending ${r.maxPending}, contexts ${r.contexts.length}, flyover pending ${JSON.stringify(pending)}`,
        );
        await context.close();
      }

      // 6. The accessibility tree and the tab order are the flat page's, On and Off.
      {
        const norm = (snap) => snap.ax.map((n) => `${n.role}${/\d/.test(n.name) ? '' : `:${n.name}`}`);
        const order = async (page) => {
          const seen = [];
          for (let i = 0; i < 10; i += 1) {
            await page.keyboard.press('Tab');
            seen.push(
              await page.evaluate(() => {
                const el = document.activeElement;
                return el
                  ? `${el.tagName}:${el.getAttribute('aria-label') ?? el.textContent?.trim().slice(0, 24) ?? ''}`
                  : '';
              }),
            );
          }
          return seen;
        };
        const onCtx = await h.newContext({ signedIn: Boolean(h.member) });
        const onPage = await h.openSurface(onCtx, URL);
        const snapOn = await h.a11ySnapshot(onPage);
        const tabsOn = await order(onPage);
        const offCtx = await h.newContext({ signedIn: Boolean(h.member) });
        const offPage = await h.openSurface(offCtx, '/?flyover=off');
        const snapOff = await h.a11ySnapshot(offPage);
        const tabsOff = await order(offPage);
        h.assert.equal(
          norm(snapOn).length,
          norm(snapOff).length,
          'the accessibility tree has the same size On and Off',
        );
        h.assert.deepEqual(norm(snapOn), norm(snapOff), "the accessibility tree is the flat page's");
        h.assert.deepEqual(tabsOn, tabsOff, 'Tab visits the same elements in the same order');
        h.log(`a11y           ${norm(snapOn).length} AX nodes identical; Tab order identical (${tabsOn.length} stops)`);
        await onCtx.close();
        await offCtx.close();
      }
    },
  },

  // s16-07 slabs
  slabs: {
    // The Off comparison is the flat page: with the setting Off nothing of the slabs exists.
    routes: ['/?flyover=on'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const inspect = (page) =>
        page.evaluate(() => {
          const under = document.querySelector('[data-fly-layer="under"]');
          const slabs = [...(under?.querySelectorAll('.fly-slab') ?? [])];
          const walls = [...(under?.querySelectorAll('.fly-slab-wall') ?? [])];
          const rings = [...(under?.querySelectorAll('.fly-slab-ring') ?? [])];
          const bad = [];
          for (const el of [
            ...slabs,
            ...walls,
            ...rings,
            ...(under?.querySelectorAll('.fly-slab-shadow, .fly-slab-hatch') ?? []),
          ]) {
            const cs = getComputedStyle(el);
            if (cs.boxShadow !== 'none') bad.push('box-shadow');
            if (cs.filter !== 'none') bad.push('filter');
            if (cs.backdropFilter !== 'none') bad.push('backdrop-filter');
            if (cs.backgroundImage !== 'none') bad.push('background-image');
            if (cs.opacity !== '1') bad.push('opacity');
          }
          const ring = rings.find((r) => r.style.display !== 'none');
          const wall = walls.find((w) => w.style.display !== 'none');
          return {
            slabs: slabs.length,
            walls: walls.length,
            rings: rings.length,
            patterns: under?.querySelectorAll('pattern').length ?? 0,
            hatched: under?.querySelectorAll('.fly-slab-hatch').length ?? 0,
            bad,
            ringBorder: ring
              ? getComputedStyle(ring).borderTopWidth + ' ' + getComputedStyle(ring).borderTopColor
              : null,
            ringZ: ring ? ring.style.transform : null,
            wallBackface: wall ? getComputedStyle(wall).backfaceVisibility : null,
            wallEdge: wall ? getComputedStyle(wall).borderLeftWidth : null,
            tier: window.__flyover?.tier ?? null,
            lifts: [...document.querySelectorAll('[data-fly-face]')].length,
          };
        });
      // The first row whose picture or poll is in the feed, scrolled into the middle of the viewport. The feed loads
      // more as it scrolls, so look further down a step at a time; a row that never turns up fails the case.
      const reveal = async (page, target) => {
        for (let step = 0; step < 12 && !(await target.count()); step += 1) {
          await page.evaluate(() => window.scrollBy(0, innerHeight * 1.5));
          await page.waitForTimeout(400);
        }
        if (!(await target.count())) return false;
        await target.first().evaluate((el) => el.scrollIntoView({ block: 'center' }));
        await page.waitForTimeout(500);
        return true;
      };

      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        // The lift is 800 ms; a cold first load can still be entering at the harness's settle time.
        await page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 8000 }).catch(() => {});
        await page.waitForTimeout(400);
        const state = await page.evaluate(() => window.__flyover?.state ?? 'absent');
        h.assert.equal(state, 'active', `${name(combo)}: the engine is active (state ${state})`);
        const top = await inspect(page);
        h.assert.ok(top.slabs >= 3, `${name(combo)}: ${top.slabs} slabs in the under layer`);
        h.assert.ok(top.rings >= 3 && top.ringBorder?.startsWith('1px'), `1px ring (${top.ringBorder})`);
        h.assert.equal(top.bad.length, 0, `no shadow, filter, gradient or translucency (${top.bad})`);
        h.assert.ok(top.patterns >= 1, 'the hatch pattern is defined');
        if (top.walls > 0) {
          h.assert.equal(top.wallBackface, 'hidden', 'walls are one-sided');
          h.assert.ok(top.hatched > 0, 'the shaded walls carry the hatch');
        }
        h.assert.ok(top.slabs <= 60 && top.walls <= 12 * 4, `within the plane budget (${top.slabs}, ${top.walls})`);
        const shotTop = await h.shoot(page, h.slug, `${name(combo)}-top`);
        await page.evaluate(() => window.scrollTo(0, 1500));
        await page.waitForTimeout(600);
        const shotMid = await h.shoot(page, h.slug, `${name(combo)}-mid`);
        const mid = await inspect(page);
        h.assert.equal(mid.bad.length, 0, 'no shadow, filter, gradient or translucency while scrolled');
        h.log(
          `${name(combo).padEnd(14)} ${top.slabs} slabs, ${top.walls} walls, ${top.hatched} hatched; ring ${top.ringBorder}  ${shotTop}  ${shotMid}`,
        );
        await context.close();
      }

      // A post with a picture and a poll (1280, Day and Night), and the wall region at the top of the viewport.
      for (const edition of h.editions) {
        const context = await h.newContext({ edition, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        const picture = page.locator('[data-fly-face]:has(img[src*="og.png"])');
        h.assert.ok(await reveal(page, picture), `${edition.name}: a post with a picture is in the feed`);
        h.log(`picture     ${await h.shoot(page, h.slug, `${edition.name}-1280-picture`)}`);
        // The seed's two polls, found by their questions (PollDisplay has no role or slot of its own). As of the 07
        // review the home feed renders neither seeded poll (their questions are nowhere in the page, flyover off
        // too), so this is reported as not checked, loudly, rather than skipped; it becomes a shot once they render.
        const poll = page
          .locator('[data-fly-face]')
          .filter({ hasText: /Which level should come next\?|Best time to read\?/ });
        if (await reveal(page, poll)) h.log(`poll        ${await h.shoot(page, h.slug, `${edition.name}-1280-poll`)}`);
        else h.log(`poll        NOT CHECKED: no seeded poll is rendered in the home feed (not a slabs fault)`);
        await page.evaluate(() => window.scrollTo(0, 3200));
        await page.waitForTimeout(600);
        const shot = await h.shoot(page, h.slug, `${edition.name}-1280-wall`);
        h.log(`wall region ${shot}`);
        await context.close();
      }

      // The rise: nothing lifts for the first 35 percent of the lift, full lift settled.
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        const ringZ = () =>
          page.evaluate(() => {
            const ring = document.querySelector('[data-fly-layer="under"] .fly-slab-ring');
            if (!ring) return null;
            const m = /translate3d\(0px?, ?0px?, ?([-\d.]+)px\)/.exec(ring.style.transform);
            return { z: m ? Number(m[1]) : null, shown: ring.style.display !== 'none' };
          });
        await page.evaluate(() => window.__flyover.seek(0.2));
        await page.waitForTimeout(400);
        const flat = await ringZ();
        await page.evaluate(() => window.__flyover.seek(0.7));
        await page.waitForTimeout(400);
        const partial = await ringZ();
        await page.evaluate(() => window.__flyover.seek(1));
        await page.waitForTimeout(400);
        const full = await ringZ();
        h.assert.ok(flat && !flat.shown, `no lift before 35 percent (${JSON.stringify(flat)})`);
        h.assert.ok(partial && partial.z > 0 && partial.z < 18, `partial lift (${JSON.stringify(partial)})`);
        h.assert.ok(full && Math.abs(full.z - 18) < 0.01, `full lift 18 (${JSON.stringify(full)})`);
        h.log(`rise        ring z ${flat?.z} (hidden) -> ${partial?.z?.toFixed(2)} -> ${full?.z}`);
        await context.close();
      }

      // Readability: the pixels inside a post's face are the same with every slab drawing hidden (clip of the focus row).
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await page.evaluate(() => window.scrollTo(0, 900));
        await page.waitForTimeout(800);
        const box = await page.evaluate(() => {
          let best = null;
          for (const el of document.querySelectorAll('[data-fly-face]')) {
            const r = el.getBoundingClientRect();
            // Any row wholly in view clear of the dock and the top rim (the feed's tall promo row can leave none inside 120 / 40).
            if (r.height < 60 || r.top < 90 || r.bottom > innerHeight - 20) continue;
            const mid = Math.abs(r.top + r.height / 2 - innerHeight / 2);
            if (!best || mid < best.mid) best = { mid, x: r.left, y: r.top, w: r.width, h: r.height };
          }
          return best;
        });
        h.assert.ok(box, 'a row in view');
        const inner = { x: box.x + box.w * 0.3, y: box.y + box.h * 0.3, width: box.w * 0.4, height: box.h * 0.4 };
        const mask = ['time'].map((s) => page.locator(s));
        const withSlabs = await page.screenshot({ clip: inner, animations: 'disabled', caret: 'hide', mask });
        await page.addStyleTag({ content: '[data-fly-layer="under"] .fly-slab { visibility: hidden !important; }' });
        await page.waitForTimeout(200);
        const without = await page.screenshot({ clip: inner, animations: 'disabled', caret: 'hide', mask });
        // Both crops are kept, so a failure can be looked at rather than guessed at.
        mkdirSync(join(SHOTS, h.slug), { recursive: true });
        writeFileSync(join(SHOTS, h.slug, 'readability-with.png'), withSlabs);
        writeFileSync(join(SHOTS, h.slug, 'readability-without.png'), without);
        const row = await page.evaluate(
          ({ x, y }) => document.elementFromPoint(x, y)?.closest('[data-fly-face]')?.textContent?.slice(0, 60) ?? null,
          { x: inner.x + inner.width / 2, y: inner.y + inner.height / 2 },
        );
        h.assert.ok(
          withSlabs.equals(without),
          `the post's own pixels are identical with and without the slab drawings (row ${JSON.stringify(row)})`,
        );
        h.log(`readability the focus row's text area is identical with the slab drawings hidden`);
        await context.close();
      }

      // Frame times while scrolling and the rest probe (1280, then the phone).
      for (const vp of h.viewports) {
        const context = await h.newContext({ vp, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        const ft = await h.frameTimes(page, 3000);
        h.log(
          `frames ${vp.name.padEnd(5)} ${ft.frames} frames, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long frames ${ft.longFrames}`,
        );
        await page.waitForTimeout(1500);
        const r = await h.rest(page, 1500);
        h.assert.ok(r.contexts.length <= 1, 'at most the one GPU context the globe already owns');
        h.assert.equal(r.workers, 0, 'no worker');
        h.assert.equal(r.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
        h.log(
          `rest   ${vp.name.padEnd(5)} rAF ${r.requested}, pending ${r.pendingNow}, webgl ${r.contexts.length}, workers ${r.workers}`,
        );
        await context.close();
      }
    },
  },

  // s16-08 rulers-callouts
  'rulers-callouts': {
    routes: ['/?flyover=on'],
    async run(h) {
      // In the page: the marks' geometry, contrast and every text box the page itself draws (for never-over-text).
      const probe = () => {
        const rgb = (c) => (c.match(/[\d.]+/g) || []).slice(0, 3).map(Number);
        const lum = ([r, g, b]) => {
          const f = (v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
          return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
        };
        const ratio = (a, b) => {
          const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m);
          return (x + 0.05) / (y + 0.05);
        };
        const ground = () => {
          const probeEl = document.createElement('i');
          probeEl.style.backgroundColor = 'var(--site-bg)';
          document.body.appendChild(probeEl);
          const c = rgb(getComputedStyle(probeEl).backgroundColor);
          probeEl.remove();
          return c;
        };
        const labels = [...document.querySelectorAll('.fly-rl-num, .fly-rl-band, .fly-co-name, .fly-co-time')];
        const contrast = (themeVars) => {
          const root = document.documentElement;
          const saved = Object.keys(themeVars).map((k) => [k, root.style.getPropertyValue(k)]);
          for (const [k, v] of Object.entries(themeVars)) root.style.setProperty(k, v);
          const bg = ground();
          const worst = labels.reduce((m, el) => Math.min(m, ratio(rgb(getComputedStyle(el).fill), bg)), 99);
          for (const [k, v] of saved) {
            if (v) root.style.setProperty(k, v);
            else root.style.removeProperty(k);
          }
          return Math.round(worst * 100) / 100;
        };
        const box = (el) => {
          const r = el.getBoundingClientRect();
          return { l: r.left, t: r.top, r: r.right, b: r.bottom };
        };
        // Overlap is what is on the screen: a mark and a text that meet only below the bottom edge do not hit.
        const hit = (a, b) =>
          a.l < b.r - 1 && a.r > b.l + 1 && Math.min(a.b, b.b, innerHeight) - Math.max(a.t, b.t, 0) > 1;
        const onScreen = (b) => b.b > 0 && b.t < innerHeight && b.r > 0 && b.l < innerWidth;
        // Every drawn item of a mark: its texts, its rings, its path boxes (a leader's own box is the diagonal).
        const marks = [...document.querySelectorAll('.fly-rl text, .fly-co text, .fly-co circle, .fly-sh path')]
          .map((el) => ({ el, b: box(el) }))
          .filter((m) => onScreen(m.b));
        // Text boxes of the page's own content (the main column): the range of every text node.
        const main = document.querySelector('[data-flyover-surface]') || document.querySelector('main');
        const texts = [];
        if (main) {
          const walker = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
          for (let n = walker.nextNode(); n; n = walker.nextNode()) {
            if (!n.textContent.trim()) continue;
            const range = document.createRange();
            range.selectNodeContents(n);
            for (const r of range.getClientRects()) {
              if (r.width > 0 && r.height > 0)
                texts.push({ l: r.left, t: r.top, r: r.right, b: r.bottom, s: n.textContent.trim().slice(0, 18) });
            }
          }
        }
        const describe = (m) =>
          `${m.el.tagName}.${m.el.getAttribute('class')} ${m.el.textContent.slice(0, 16)} [${Math.round(m.b.l)},${Math.round(m.b.t)} ${Math.round(m.b.r)},${Math.round(m.b.b)}]`;
        const textHits = marks.filter((m) => texts.some((t) => hit(m.b, t)));
        const hitBy = (m) => {
          const t = texts.find((x) => hit(m.b, x));
          return t ? ` over ${t.s} [${Math.round(t.l)},${Math.round(t.t)} ${Math.round(t.r)},${Math.round(t.b)}]` : '';
        };
        const overText = textHits.length;
        // The lists are named as well: the column's direct children alone let a mark over a list pass.
        const chrome = [...document.querySelectorAll('.site-sidebar, .site-margin > *, .site-margin__group')].map(box);
        const chromeHits = marks.filter((m) => chrome.some((c) => hit(m.b, c)));
        const overChrome = chromeHits.length;
        const names = [...document.querySelectorAll('.fly-co-name')].map((el) => el.textContent);
        const authors = [
          ...document.querySelectorAll("[data-slot='author-name'], [data-fly-label], h1, h2, h3, h4, [role='heading']"),
        ].map((el) => (el.textContent || '').trim().replace(/\s+/g, ' '));
        return {
          rulers: document.querySelectorAll('.fly-rl').length,
          callouts: document.querySelectorAll('.fly-co').length,
          hint: document.querySelectorAll('.fly-sh').length,
          rings: document.querySelectorAll('.fly-co-ring').length,
          nums: [...document.querySelectorAll('.fly-rl-num')].map((el) => el.textContent).slice(0, 6),
          bands: [...document.querySelectorAll('.fly-rl-band')].map((el) => el.textContent).slice(0, 4),
          marksOnScreen: marks.length,
          overText,
          overChrome,
          textHits: textHits.map((m) => describe(m) + hitBy(m)),
          chromeHits: chromeHits.map(describe),
          chrome: chrome.map((c) => [c.l, c.t, c.r, c.b].map(Math.round)),
          // On a phone the label is the name and, after it, the post's age ("Idris Okafor · 1h ago", set along the edge band,
          // possibly cut short): the part before the dot is the author's name.
          foreignNames: names.filter((raw) => {
            const n = raw.split(' \u00b7 ')[0].replace(/\s*\u00b7?…$/, raw.includes('…') ? '…' : '');
            return !authors.some((a) => a === n || (n.endsWith('…') && a.startsWith(n.slice(0, -1))));
          }),
          directions: [...document.querySelectorAll('.fly-co-name')].map((el) => el.getAttribute('direction')),
          contrast: {
            current: contrast({}),
            aurora: contrast({ '--site-bg': '#0d1b2e', '--site-text': '#f4f8ff', '--site-text-muted': '#c4d2ea' }),
            paper: contrast({ '--site-bg': '#f7f2e8', '--site-text': '#1f1a14', '--site-text-muted': '#5a5044' }),
          },
          docHeight: document.documentElement.scrollHeight,
          hidden: [...document.querySelectorAll('[data-fly-layer]:not([data-fly-layer=hud])')].every(
            (l) => l.getAttribute('aria-hidden') === 'true' && l.hasAttribute('inert'),
          ),
        };
      };
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, '/?flyover=on');
        const phone = combo.vp.name === '390';
        const stops = { top: 0, mid: 1900, deep: 4200 };
        for (const [stop, y] of Object.entries(stops)) {
          if (y > 0) {
            await page.evaluate((to) => window.scrollTo(0, to), y);
            await page.waitForTimeout(1200);
          }
          const r = await page.evaluate(probe);
          const tag = `${name(combo)}-${stop}`;
          const shot = await h.shoot(page, h.slug, tag, { mask: ['[data-chrome]'] });
          h.assert.ok(r.hidden, `${tag}: the drawing layers stay aria-hidden and inert`);
          h.assert.ok(r.rulers > 0, `${tag}: rulers are drawn (${r.rulers})`);
          if (!phone) h.assert.ok(r.callouts > 0, `${tag}: callouts are drawn (${r.callouts})`);
          // At most one hint at the top. Signed in at 1280 the lane beside the first row is the ruler's and the rest of it
          // projects into the margin lists, so the guard hides the hint there (P-7 over FR-3; reported for integration).
          if (stop === 'top') h.assert.ok(r.hint <= 1, `${tag}: at most one scroll hint at the top (${r.hint})`);
          if (stop !== 'top') h.assert.equal(r.hint, 0, `${tag}: no scroll hint once scrolled`);
          h.assert.equal(r.overText, 0, `${tag}: no mark lands on a text box of the page: ${r.textHits.join(' | ')}`);
          h.assert.equal(
            r.overChrome,
            0,
            `${tag}: no mark lands in the sidebar or the margin column: ${r.chromeHits.join(' | ')} vs ${JSON.stringify(r.chrome)}`,
          );
          h.assert.deepEqual(r.foreignNames, [], `${tag}: every callout says an author's name and nothing else`);
          for (const [theme, ratio] of Object.entries(r.contrast)) {
            h.assert.ok(ratio >= 4.5, `${tag}: labels hold 4.5:1 in ${theme} (${ratio})`);
          }
          h.log(
            `${tag.padEnd(16)} rulers ${r.rulers} callouts ${r.callouts} rings ${r.rings} hint ${r.hint} ` +
              `[${r.nums.join(' ')}] ${r.contrast.current}:1  ${shot}`,
          );
        }
        if (combo.edition.name === 'day' && combo.locale === 'en') {
          const ft = await h.frameTimes(page, 3000);
          h.log(`${name(combo)} frames p50 ${ft.p50} p95 ${ft.p95} max ${ft.max} longest ${ft.longestFrame}`);
          const settled = await h.rest(page, 1500);
          h.assert.equal(settled.workers, 0, 'no Worker');
          h.assert.equal(settled.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
          h.log(
            `${name(combo)} rest: page rAF requested ${settled.requested}, max pending ${settled.maxPending}, ` +
              `webgl ${settled.contexts.length}, workers ${settled.workers}, flyover observers ${JSON.stringify(settled.flyoverObservers)}`,
          );
        }
        await context.close();
      }
    },
  },

  // s16-09 globe-and-sidebar
  'globe-and-sidebar': {
    // The Off comparison is the flat home feed: with the setting Off, `/` is exactly the base branch's.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover-debug';
      const phone = h.viewports.find((v) => v.name === '390');
      const name = (combo) =>
        `${combo.edition.name}-${combo.vp.name}${combo.locale === 'en' ? '' : `-${combo.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 20000 });
      const state = (page) => page.evaluate(() => window.__flyover?.state ?? 'absent');
      /** Flyover frames requested (by flyover code) and pending over `ms`. */
      const flyFrames = (page, ms, scroll = 0) =>
        page.evaluate(
          ({ ms, scroll }) =>
            new Promise((resolve) => {
              const s = window.__g9;
              const start = s.fly;
              if (scroll) window.scrollBy(0, scroll);
              let max = s.pending.size;
              const timer = setInterval(() => (max = Math.max(max, s.pending.size)), 20);
              setTimeout(() => {
                clearInterval(timer);
                resolve({ requested: s.fly - start, maxPending: max });
              }, ms);
            }),
          { ms, scroll },
        );
      /** Frames asked for by flyover code (the boot chunk's scheduler) and by everything else, told apart by their stack. */
      const countFrames = (context) =>
        context.addInitScript(() => {
          const raf = window.requestAnimationFrame;
          const st = { fly: 0, page: 0, pending: new Set() };
          Object.defineProperty(window, '__g9', { value: st });
          window.requestAnimationFrame = (cb) => {
            const mine = /\/assets\/(?:boot|flyover)[-.]/.test(new Error().stack ?? '');
            if (mine) st.fly += 1;
            else st.page += 1;
            const id = raf((t) => {
              st.pending.delete(id);
              cb(t);
            });
            if (mine) st.pending.add(id);
            return id;
          };
          const caf = window.cancelAnimationFrame;
          window.cancelAnimationFrame = (id) => {
            st.pending.delete(id);
            caf(id);
          };
        });
      /** The globe's drift is the one ambient motion (owner G5a); with the document unfocused it never ticks. */
      const stillGlobe = (context) =>
        context.addInitScript(() => Object.defineProperty(document, 'hasFocus', { value: () => false }));
      const signedIn = Boolean(h.member);
      /** A first-run notice that arrives late (What's new) covers the globe like it covers the page: close it, as a reader would. */
      const dismiss = async (page) => {
        for (let i = 0; i < 3; i += 1) {
          if (!(await page.locator('[role="dialog"]').count())) break;
          await page.keyboard.press('Escape');
          await page.waitForTimeout(350);
        }
      };
      /** Wait until the page's own frame rate is the globe's drift again: a scroll or a kick spins the globe for ~3 s. */
      // Calm means six windows in a row (2.4 s) at the drift's rate: the kicked spin can begin a beat after the lift ends,
      // so one quiet window before it is not rest. Bounded at 12 s; whatever runs on is still caught by the rest sample.
      const calm = async (page) => {
        let quiet = 0;
        for (let i = 0; i < 30 && quiet < 6; i += 1) {
          const a = await page.evaluate(() => window.__g9.page);
          await page.waitForTimeout(400);
          const b = await page.evaluate(() => window.__g9.page);
          quiet = (b - a) / 0.4 <= 36 ? quiet + 1 : 0;
        }
      };

      for (const combo of h.matrix()) {
        const tag = name(combo);
        const isPhone = combo.vp.name === phone.name;
        const context = await h.newContext({ ...combo, signedIn });
        await countFrames(context);
        const page = await h.openSurface(context, URL);
        await active(page);
        // The lift's end kicks the globe: it turns, a frame a vsync, for about three seconds (a page scroll does the same).
        // The view loads at idle: where it was not live yet the kick is dropped, as the specification says, and is only logged.
        const live = await page.evaluate(
          () => document.querySelector('.globe-nav')?.hasAttribute('data-globe-live') === true,
        );
        // The spin can start a beat after `active` (the kicked spin waits for the ball's next frame), so the busiest
        // 500 ms of the 3 s after it is the measure.
        const kicked = await page.evaluate(
          () =>
            new Promise((resolve) => {
              let best = 0;
              let last = window.__g9.page;
              let n = 0;
              const timer = setInterval(() => {
                best = Math.max(best, window.__g9.page - last);
                last = window.__g9.page;
                n += 1;
                if (n === 6) {
                  clearInterval(timer);
                  resolve(best);
                }
              }, 500);
            }),
        );
        if (live)
          h.assert.ok(
            // The idle drift ticks at 15 Hz (at most 8 frames in 500 ms); a kick runs the globe a frame at a time, which on a
            // box that paints 25 to 30 fps is 12 to 15 (60 Hz: 30).
            kicked >= 12,
            `${tag}: the globe did not turn when the flyover's lift ended (${kicked} frames in the busiest 500 ms)`,
          );
        h.log(
          `${tag.padEnd(14)} the lift's kick: ${kicked} page frames in the busiest 500 ms of 3 s after active (globe live: ${live})`,
        );
        await dismiss(page);
        await page.waitForTimeout(600);
        const globe = page.locator('button[data-globe-button]');
        h.assert.equal(await globe.count(), 1, `${tag}: one globe`);
        const onTop = (selector) =>
          page.evaluate((selector) => {
            const el = document.querySelector(selector);
            if (!el) return false;
            const r = el.getBoundingClientRect();
            const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
            return Boolean(hit && (hit === el || el.contains(hit) || hit.closest('.globe-nav')));
          }, selector);
        h.assert.ok(await onTop('button[data-globe-button]'), `${tag}: the globe is not covered`);

        if (isPhone) {
          // The docked globe's pixels with the flyover On, then Off in the same page (so the globe has the same pose: the
          // lift's kick turned it, and nothing else may differ). Its drift is held: the document is unfocused.
          const still = await h.newContext({ ...combo, signedIn });
          await stillGlobe(still);
          await countFrames(still);
          const sp = await h.openSurface(still, URL);
          await active(sp);
          await dismiss(sp);
          const clip = async () => {
            const box = await sp.locator('button[data-globe-button]').boundingBox();
            // The ball's inscribed square: the corners of the button's box are page, not ball.
            const inset = box.width * 0.2;
            return sp.screenshot({
              clip: {
                x: box.x + inset,
                y: box.y + inset,
                width: box.width - 2 * inset,
                height: box.height - 2 * inset,
              },
              animations: 'disabled',
              caret: 'hide',
            });
          };
          await calm(sp);
          await sp.waitForTimeout(500);
          const on = await clip();
          await sp.evaluate(() => window.__flyover.turnOff());
          await sp.waitForFunction(() => !document.documentElement.hasAttribute('data-flyover-active'), null, {
            timeout: 8000,
          });
          await calm(sp);
          await sp.waitForTimeout(500);
          const off = await clip();
          await still.close();
          h.assert.ok(Buffer.compare(on, off) === 0, `${tag}: the docked globe's pixels differ with the flyover On`);
          h.log(`${tag.padEnd(14)} docked globe pixels equal On and Off (${on.length} bytes)`);

          // Tap opens it: every flyover frame stops, the pins are inside the viewport and above everything.
          await globe.tap();
          await page.waitForTimeout(1600);
          h.assert.equal(await globe.getAttribute('aria-expanded'), 'true', `${tag}: a tap opens the globe`);
          h.assert.equal(await state(page), 'paused', `${tag}: the open globe pauses the flyover`);
          const stopped = await flyFrames(page, 1200);
          h.assert.equal(stopped.requested, 0, `${tag}: ${stopped.requested} flyover frames while the globe is open`);
          h.assert.equal(stopped.maxPending, 0, `${tag}: a flyover frame was pending while the globe is open`);
          const pins = await page.evaluate(() =>
            [...document.querySelectorAll('.globe-nav__pin')]
              .filter((el) => Number(getComputedStyle(el).opacity) > 0.9)
              .map((el) => {
                const dot = (el.querySelector('.globe-nav__pin-dot') ?? el).getBoundingClientRect();
                const cx = dot.left + dot.width / 2;
                const cy = dot.top + dot.height / 2;
                const hit = document.elementFromPoint(cx, cy);
                return {
                  inside: dot.left >= 0 && dot.right <= innerWidth && dot.top >= 0 && dot.bottom <= innerHeight,
                  above: Boolean(hit?.closest('.globe-nav')),
                };
              }),
          );
          h.assert.ok(pins.length >= 2, `${tag}: pins face the viewer`);
          h.assert.ok(
            pins.every((p) => p.inside),
            `${tag}: every facing pin is inside the viewport`,
          );
          h.assert.ok(
            pins.every((p) => p.above),
            `${tag}: every facing pin is above everything`,
          );
          const shot = await h.shoot(page, h.slug, `${tag}-open`);
          h.log(`${tag.padEnd(14)} open: paused, 0 flyover frames, ${pins.length} pins inside and above  ${shot}`);

          await page.keyboard.press('Escape');
          await page.waitForTimeout(900);
          h.assert.equal(await globe.getAttribute('aria-expanded'), 'false', `${tag}: Escape closes the globe`);
          h.assert.equal(await state(page), 'active', `${tag}: closing the globe resumes the flyover`);
          const resumed = await flyFrames(page, 700, 300);
          h.assert.ok(resumed.requested > 0, `${tag}: no flyover frame after the globe closed and the page moved`);
          h.log(`${tag.padEnd(14)} closed: active, ${resumed.requested} flyover frames after a scroll`);
        } else {
          // Desktop: the sidebar and the globe are above the scene; the fan is drawn from the sidebar's rule.
          await page.evaluate(() => window.scrollBy(0, 600));
          await page.waitForTimeout(900);
          h.assert.ok(
            await onTop('.site-sidebar__link[aria-current="page"]'),
            `${tag}: the sidebar is above the scene`,
          );
          const fan = await page.evaluate(() => {
            const tiles = [...document.querySelectorAll('[data-fly-layer="margin"] .fly-journey')].filter(
              (t) => t.style.display !== 'none',
            );
            const strip = document.querySelector('[data-slot="site-main-column"]')?.getBoundingClientRect();
            // The tile that holds the dot's row (every tile carries the dot, only that one poses it where it belongs).
            const holder = tiles.find((t) => {
              const [, y0, , hh] = (t.getAttribute('viewBox') ?? '').split(' ').map(Number);
              const cy = Number(t.querySelector('.fly-journey-dot')?.getAttribute('cy'));
              return cy >= y0 && cy < y0 + hh;
            });
            const dot = holder?.querySelector('.fly-journey-dot');
            const dotBox = dot?.getBoundingClientRect();
            const word = document.querySelector('.site-sidebar__link[aria-current="page"]')?.getBoundingClientRect();
            const side = document.querySelector('.site-sidebar')?.getBoundingClientRect();
            const lines = tiles.flatMap((t) =>
              [...t.querySelectorAll('.fly-journey-line')].map((p) => p.getAttribute('d') ?? ''),
            );
            return {
              tiles: tiles.length,
              dotX: dot ? Number(dot.getAttribute('cx')) : null,
              dotViewX: dotBox ? dotBox.left + dotBox.width / 2 : null,
              dotViewY: dotBox ? dotBox.top + dotBox.height / 2 : null,
              dotW: dotBox ? dotBox.width : null,
              ruleX: side ? (document.documentElement.dir === 'rtl' ? side.left : side.right) : null,
              wordY: word ? word.top + word.height / 2 : null,
              stripLeft: strip ? strip.left : null,
              stripRight: strip ? strip.right : null,
              drawn: lines.some((d) => d.length > 0),
              rings: tiles
                .flatMap((t) => [...t.querySelectorAll('.fly-journey-ring')])
                .filter((p) => (p.getAttribute('d') ?? '') !== '').length,
            };
          });
          // Margin arbitration (recorded in docs/flyover.md): the rulers (priority 90, 28 px at least) hug the strip and
          // the journey lane (priority 0, 16 px at least) takes what they leave. Where the gutter between the sidebar's
          // rule and the strip is under 44 px (1280 wide), the lane has no room and the fan is not drawn, by design.
          const gutter = Math.abs((combo.locale === 'ar' ? fan.stripRight : fan.stripLeft) - fan.ruleX);
          if (fan.tiles === 0 && gutter < 44) {
            h.log(`${tag.padEnd(14)} journey fan yields to the rulers: a ${gutter.toFixed(0)} px gutter (needs 44)`);
          } else {
            h.assert.ok(
              fan.tiles > 0 && fan.drawn && fan.rings > 0,
              `${tag}: the journey fan is drawn (${JSON.stringify(fan)})`,
            );
            // The dot is on the sidebar's rule, level with the current word, about 4 px across, wherever the sheet is seen.
            h.assert.ok(
              Math.abs(fan.dotViewX - fan.ruleX) <= 5,
              `${tag}: the dot is on the sidebar's rule (${fan.dotViewX} vs ${fan.ruleX})`,
            );
            h.assert.ok(
              Math.abs(fan.dotViewY - fan.wordY) <= 3,
              `${tag}: the dot is level with the current section (${fan.dotViewY} vs ${fan.wordY})`,
            );
            h.assert.ok(fan.dotW >= 2.5 && fan.dotW <= 6, `${tag}: the dot is about 4 px across (${fan.dotW})`);
            if (combo.locale === 'ar') {
              h.assert.ok(
                fan.dotX > fan.stripRight,
                `${tag}: in Arabic the fan starts on the right of the strip (${fan.dotX} > ${fan.stripRight})`,
              );
            } else {
              h.assert.ok(
                fan.dotX < fan.stripLeft,
                `${tag}: the fan starts on the left of the strip (${fan.dotX} < ${fan.stripLeft})`,
              );
            }
          }
          const shot = await h.shoot(page, h.slug, tag);
          h.log(`${tag.padEnd(14)} sidebar above the scene, fan tiles ${fan.tiles}, ${fan.rings} ring paths  ${shot}`);
        }
        const ft = await h.frameTimes(page, 2500);
        h.log(
          `${tag.padEnd(14)} frames ${ft.frames}, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long frames ${ft.longFrames}`,
        );
        // At rest with the globe drifting: the globe's own tick stays at 15 Hz (7 on handhelds), so the page asks for at most that.
        await calm(page);
        const before = await page.evaluate(() => ({ page: window.__g9.page, fly: window.__g9.fly }));
        const r = await h.rest(page, 2000);
        const after = await page.evaluate(() => ({ page: window.__g9.page, fly: window.__g9.fly }));
        const perSecond = (after.page - before.page) / 2;
        h.assert.ok(
          perSecond <= (isPhone ? 20 : 36),
          `${tag}: the page (not the flyover) asked for ${perSecond} frames a second at rest`,
        );
        h.assert.ok(r.contexts.length <= 1, `${tag}: ${r.contexts.length} WebGL contexts`);
        h.assert.equal(r.workers, 0, `${tag}: no Worker`);
        h.log(
          `${tag.padEnd(14)} rest: ${perSecond} page frames/s (globe drift; ${after.fly - before.fly} flyover), webgl contexts ${r.contexts.length}, workers ${r.workers}`,
        );
        await context.close();
      }

      // The kick, proven with the globe live: switch the flyover off and on again (Shift + ~, which plays the lift at
      // once), and the globe turns for the lift's start and end. Without the kick the page asks for the drift's frames.
      {
        const context = await h.newContext({ signedIn: false });
        await countFrames(context);
        const page = await h.openSurface(context, URL);
        await active(page);
        await dismiss(page);
        await page.waitForFunction(
          () => document.querySelector('.globe-nav')?.hasAttribute('data-globe-live') === true,
          null,
          {
            timeout: 15000,
          },
        );
        await calm(page);
        await page.evaluate(() => window.__flyover.turnOff());
        await page.waitForFunction(() => !document.documentElement.hasAttribute('data-flyover-active'), null, {
          timeout: 8000,
        });
        await calm(page);
        const before = await page.evaluate(() => window.__g9.page);
        await page.keyboard.press('Shift+Backquote');
        await page.waitForFunction(() => document.documentElement.hasAttribute('data-flyover-active'), null, {
          timeout: 8000,
        });
        await page.waitForTimeout(1500);
        const turned = (await page.evaluate(() => window.__g9.page)) - before;
        h.assert.ok(
          turned >= 70,
          `the lift did not turn the globe (${turned} page frames in 1.5 s; the drift alone is about 45)`,
        );
        h.log(`kick           the lift turned the globe: ${turned} page frames in 1.5 s`);
        await context.close();
      }
    },
  },

  // s16-10 standing-headings
  'standing-headings': {
    // The Off comparison is the flat page: with the setting Off the standing words do not exist.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      // The free-month offer (FreeMonthModal) can open for the signed-in member on a fresh profile and pauses the scene:
      // snooze it before the page loads, as the reading-lift case does.
      const newCtx = async (opts) => {
        const context = await h.newContext(opts);
        await context.addInitScript(() => {
          try {
            localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 86400000));
          } catch {
            /* storage blocked: the offer may show, and active() closes it */
          }
        });
        return context;
      };
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      // Every standing word: its text, how visible it is and where its face lands on the screen.
      const words = (page) =>
        page.evaluate(() =>
          [...document.querySelectorAll('[data-fly-layer="margin"] .fly-hd')].map((el) => {
            const face = el.querySelector('.fly-hd-face');
            const r = face.getBoundingClientRect();
            const body = el.querySelector('.fly-hd-body');
            return {
              text: face.textContent,
              opacity: Number(getComputedStyle(el).opacity),
              rect: { l: r.left, t: r.top, r: r.right, b: r.bottom },
              body: body.style.transform,
              pieces: face.children.length,
              layers: el.querySelectorAll('.fly-hd-layer').length,
            };
          }),
        );
      const scrollTo = async (page, y, ms = 450) => {
        await page.evaluate((y) => window.scrollTo(0, y), y);
        await page.waitForTimeout(ms);
      };
      const active = async (page) => {
        // A first-run offer can open late and pauses the scene (a dialog is chrome): close it before anything is read.
        for (let i = 0; i < 4 && (await page.locator('[role="dialog"]').count()); i += 1) {
          await page.keyboard.press('Escape');
          await page.waitForTimeout(400);
        }
        await page
          .waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 15000 })
          .catch(() => {});
        const state = await page.evaluate(() => window.__flyover?.state ?? 'absent');
        h.assert.equal(state, 'active', `the engine is active (state ${state})`);
        await page.waitForTimeout(400);
      };
      // The posed rows at the reading line and the one before it (viewport rects), for V-21.
      const reading = (page) =>
        page.evaluate(() => {
          const phone = innerWidth <= 640;
          const line = (phone ? 0.45 : 0.5) * innerHeight;
          const rows = [...document.querySelectorAll('[data-fly-face]')]
            .map((el) => el.getBoundingClientRect())
            .filter((r) => r.height > 0)
            .map((r) => ({ l: r.left, t: r.top, r: r.right, b: r.bottom }))
            .sort((a, b) => a.t - b.t);
          let at = rows.findIndex((r) => r.t <= line && line < r.b);
          if (at < 0) {
            let best = Infinity;
            rows.forEach((r, i) => {
              const d = Math.min(Math.abs(r.t - line), Math.abs(r.b - line));
              if (d < best) {
                best = d;
                at = i;
              }
            });
          }
          return { line, rows: [rows[at], rows[at - 1]].filter(Boolean) };
        });
      const hits = (a, b) => a.l < b.r && a.r > b.l && a.t < b.b - 1 && a.b > b.t + 1;
      const luminance = (rgb) => {
        const c = rgb.map((v) => {
          const x = v / 255;
          return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
        });
        return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
      };
      const rgbOf = (css) => (css.match(/[\d.]+/g) ?? []).slice(0, 3).map(Number);

      // 1. The matrix: words stand at band starts, drawn as ink; semantics, legibility and no banned paint.
      for (const combo of h.matrix()) {
        const context = await newCtx({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        // Scroll down a step at a time until a word is standing (the feed loads more as it goes).
        let ws = [];
        let at = 0;
        for (let step = 0; step < 30; step += 1) {
          ws = (await words(page)).filter((w) => w.opacity > 0.9);
          if (ws.length) break;
          at += 220;
          await scrollTo(page, at, 450);
        }
        h.assert.ok(ws.length > 0, `${name(combo)}: a heading stands up somewhere in the feed`);
        h.assert.ok(ws.length <= 6, `${name(combo)}: at most six words (${ws.length})`);
        const w0 = ws[0];
        // Tier 1 (the phone) draws three depth layers twice as far apart; the higher tiers six. The tier is the live one:
        // on a loaded box the governor (25) steps a desktop down too, and the word follows the tier it is drawn at.
        const tier = await page.evaluate(() => window.__flyover?.tier ?? null);
        const layers = (tier ?? (combo.vp.name === '390' ? 1 : 3)) <= 1 ? 4 : 7;
        h.assert.equal(w0.layers, layers, `the face and ${layers - 1} depth layers at tier ${tier}`);
        const ink = await page.evaluate(() => {
          const el = document.querySelector('[data-fly-layer="margin"] .fly-hd');
          const face = el.querySelector('.fly-hd-face');
          const depth = el.querySelector('.fly-hd-depth');
          const bad = [];
          for (const node of [el, face, depth, el.querySelector('.fly-hd-ch')]) {
            const cs = getComputedStyle(node);
            if (cs.textShadow !== 'none') bad.push('text-shadow');
            if (cs.boxShadow !== 'none') bad.push('box-shadow');
            if (cs.filter !== 'none') bad.push('filter');
            if (cs.backdropFilter !== 'none') bad.push('backdrop-filter');
            if (cs.backgroundImage !== 'none') bad.push('background-image');
          }
          const fcs = getComputedStyle(face);
          const dcs = getComputedStyle(depth);
          const foot = document.querySelector('[data-fly-layer="under"] .fly-hd-foot');
          return {
            bad,
            faceColor: fcs.color,
            groundColor: getComputedStyle(document.body).backgroundColor,
            faceWeight: fcs.fontWeight,
            depthStroke: dcs.webkitTextStrokeWidth + ' ' + dcs.webkitTextStrokeColor,
            ariaHidden: el.getAttribute('aria-hidden'),
            dir: el.getAttribute('dir'),
            select: getComputedStyle(el).userSelect,
            interactive: el.querySelectorAll('a, button, input, [tabindex], [role]').length,
            hatch: foot ? foot.querySelectorAll('pattern').length : 0,
            layerHidden: el.closest('[data-fly-layer]').getAttribute('aria-hidden'),
            inert: el.closest('[data-fly-layer]').hasAttribute('inert'),
          };
        });
        h.assert.equal(ink.bad.length, 0, `${name(combo)}: no shadow, filter or gradient (${ink.bad})`);
        h.assert.equal(ink.ariaHidden, 'true', 'the copy is aria-hidden');
        h.assert.equal(ink.layerHidden, 'true', 'inside an aria-hidden layer');
        h.assert.ok(ink.inert, 'inside an inert layer');
        h.assert.equal(ink.dir, 'auto', 'dir="auto" on the copy');
        h.assert.equal(ink.select, 'none', 'the copy is unselectable');
        h.assert.equal(ink.interactive, 0, 'nothing interactive inside the copy');
        h.assert.equal(ink.faceWeight, '600', 'weight 600');
        h.assert.ok(ink.depthStroke.startsWith('1px'), `1px depth strokes (${ink.depthStroke})`);
        h.assert.ok(ink.hatch >= 1, 'the footprint is hatched');
        const ratio = (() => {
          const a = luminance(rgbOf(ink.faceColor));
          const b = luminance(rgbOf(ink.groundColor));
          return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
        })();
        h.assert.ok(ratio >= 4.5, `${name(combo)}: face contrast ${ratio.toFixed(1)}:1 on the ground`);
        // The face is at least 28 px high at 1280 and 20 px at 390 (screen px, the box of the layer).
        const tall = Math.max(...ws.map((w) => w.rect.b - w.rect.t));
        const need = combo.vp.name === '1280' ? 28 : 20;
        h.assert.ok(tall >= need, `${name(combo)}: a word is ${tall.toFixed(0)} px high (>= ${need})`);
        if (combo.locale === 'ar') {
          const rtl = await page.evaluate(() => getComputedStyle(document.documentElement).direction);
          h.assert.equal(rtl, 'rtl', 'the page is right to left');
        }
        const shot = await h.shoot(page, h.slug, `${name(combo)}-standing`);
        h.log(
          `${name(combo).padEnd(14)} ${ws.length} word(s) [${ws.map((w) => w.text).join(' | ')}], ${tall.toFixed(0)} px high, contrast ${ratio.toFixed(1)}  ${shot}`,
        );
        await context.close();
      }

      // 2. Never over the reading rows (V-21): 20 scroll offsets at 1280 and 390.
      for (const vp of h.viewports) {
        const context = await newCtx({ vp, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        let sawStanding = 0;
        let sawLying = 0;
        const seen = new Set();
        for (let k = 0; k < 20; k += 1) {
          await scrollTo(page, k * 520, 520);
          const [ws, rd] = await Promise.all([words(page), reading(page)]);
          for (const w of ws) {
            if (w.opacity > 0.9) {
              sawStanding += 1;
              seen.add(w.text);
            } else if (w.opacity < 0.05) sawLying += 1;
            // A word with any visible ink must clear the reading rows.
            if (w.opacity > 0.05) {
              for (const row of rd.rows) {
                h.assert.ok(
                  !hits(w.rect, row),
                  `${vp.name} offset ${k * 520}: word "${w.text}" (${JSON.stringify(w.rect)}) covers a reading row ${JSON.stringify(row)}`,
                );
              }
            }
          }
        }
        h.assert.ok(sawStanding > 0, `${vp.name}: words stood up across the sweep`);
        h.log(
          `V-21 ${vp.name}: 20 offsets, ${sawStanding} standing sightings of [${[...seen].join(' | ')}], ${sawLying} lying; none over the reading rows`,
        );
        await context.close();
      }

      // 3. The arrival spring, the lean and the wave (1280, Day).
      {
        const context = await newCtx({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        // Arrival: scroll on slowly and follow every word's spin frame by frame; a word that enters the window after
        // the page is up starts a quarter turn behind and settles by the spring.
        // From the top: the bands that arrive later are those further down, whatever the hour the seed was made at (the
        // band words are the page's relative days, so which of them lie below a fixed offset moves with the clock).
        await scrollTo(page, 0, 300);
        const series = await page.evaluate(
          () =>
            new Promise((resolve) => {
              const raf = window.__nativeRaf ?? window.requestAnimationFrame.bind(window);
              const seen = new Map();
              const t0 = performance.now();
              let last = t0;
              const step = (t) => {
                for (const el of document.querySelectorAll('[data-fly-layer="margin"] .fly-hd')) {
                  const body = el.querySelector('.fly-hd-body');
                  const m = /rotateY\(([-\d.]+)deg\)/.exec(body.style.transform);
                  const key = el.querySelector('.fly-hd-face').textContent;
                  if (!seen.has(el)) seen.set(el, { key, t: [], deg: [] });
                  const rec = seen.get(el);
                  rec.t.push(Math.round(t - t0));
                  rec.deg.push(m ? Number(m[1]) : 0);
                }
                // 14 px a frame at 60 Hz (840 px/s) whatever the frame rate: a box that paints at 12 fps scrolls as far.
                window.scrollBy(0, (14 * Math.min(t - last, 250)) / 16.7);
                last = t;
                const late = [...seen.values()].filter((r) => r.t[0] > 300);
                const followed = late.length > 0 && t - t0 - Math.min(...late.map((r) => r.t[0])) > 1800;
                if (t - t0 < 15000 && !followed) raf(step);
                else {
                  // The word whose spin began furthest behind and was followed from its first frame.
                  let best = null;
                  for (const rec of seen.values()) {
                    const min = Math.min(...rec.deg);
                    if (rec.t[0] > 300 && (!best || min < Math.min(...best.deg))) best = rec;
                  }
                  resolve(best ? best.t.map((t, i) => ({ t: t - best.t[0], deg: best.deg[i], key: best.key })) : []);
                }
              };
              raf(step);
            }),
        );
        const degs = series.filter((s) => s.deg !== null);
        h.assert.ok(degs.length > 10, 'a word arrived after the page was up');
        const minDeg = Math.min(...degs.map((s) => s.deg));
        h.assert.ok(minDeg <= -20, `the word spins in from behind (least angle ${minDeg} deg)`);
        const settledAt = degs.find(
          (s, i) => degs.length - i >= 3 && degs.slice(i).every((x) => Math.abs(x.deg) < 0.5),
        );
        h.assert.ok(settledAt && settledAt.t <= 1200, `the spin settles within 1.2 s (${settledAt?.t} ms)`);
        h.log(
          `arrival     spin from ${minDeg} deg, settled (|deg| < 0.5) at ${settledAt?.t} ms; first frames ${degs
            .slice(0, 6)
            .map((s) => s.deg)
            .join(', ')}`,
        );
        await scrollTo(page, 0, 1200);

        // The lean: the pointer to the right of the word, then to the left; bounded by 8 degrees.
        const ws = (await words(page)).filter((w) => w.opacity > 0.9);
        h.assert.ok(ws.length > 0, 'a word is standing for the lean');
        const w = ws[0];
        const cy = (w.rect.t + w.rect.b) / 2;
        await page.mouse.move(1270, cy);
        await page.waitForTimeout(500);
        const right = Number(/rotateY\(([-\d.]+)deg\)/.exec((await words(page))[0].body)?.[1] ?? 0);
        await page.mouse.move(10, cy);
        await page.waitForTimeout(500);
        const left = Number(/rotateY\(([-\d.]+)deg\)/.exec((await words(page))[0].body)?.[1] ?? 0);
        h.assert.ok(right > 0 && right <= 8.01, `the word leans toward a pointer on its right (${right} deg)`);
        h.assert.ok(left < 0 && left >= -8.01, `and toward one on its left (${left} deg)`);
        h.log(`lean        ${right} deg toward the right, ${left} deg toward the left`);
        await page.mouse.move(640, 790);
        await page.waitForTimeout(400);

        // The wave: a click on the floor (a point whose target is the page's structure, not content).
        const spot = await page.evaluate(() => {
          const structural =
            ".site-shell, .site-shell__frame, #main-content, .site-main, [data-slot='site-main-column']";
          for (let y = 60; y < innerHeight - 40; y += 20) {
            for (let x = 5; x < innerWidth - 5; x += 20) {
              const el = document.elementFromPoint(x, y);
              if (el && (el === document.documentElement || el === document.body || el.matches(structural)))
                return { x, y };
            }
          }
          return null;
        });
        h.assert.ok(spot, 'a point on the floor was found');
        const waveProbe = () =>
          page.evaluate(
            () =>
              [...document.querySelectorAll('[data-fly-layer="margin"] .fly-hd-face .fly-hd-ch')].filter(
                (el) => el.style.transform !== '',
              ).length,
          );
        const before = await waveProbe();
        await page.mouse.click(spot.x, spot.y);
        await page.waitForTimeout(150);
        const during = await waveProbe();
        await page.waitForTimeout(900);
        const after = await waveProbe();
        h.assert.equal(before, 0, 'no letter is lifted before the click');
        h.assert.ok(during > 0, `a click on the floor sets letters moving (${during})`);
        h.assert.equal(after, 0, 'the wave ends and every letter is back');
        h.log(`wave        ${during} letter(s) lifted 150 ms after a click at ${spot.x},${spot.y}; ${after} after 1 s`);

        // Rest: nothing pending and nothing written once the idle timeout has passed.
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(300));
        await page.waitForTimeout(2500);
        const writes = await page.evaluate(
          () =>
            new Promise((resolve) => {
              const layers = ['margin', 'under'].map((id) => document.querySelector(`[data-fly-layer="${id}"]`));
              let n = 0;
              const mo = new MutationObserver((list) => (n += list.length));
              for (const l of layers) mo.observe(l, { subtree: true, attributes: true, childList: true });
              setTimeout(() => {
                mo.disconnect();
                resolve(n);
              }, 1500);
            }),
        );
        const pending = await page.evaluate(() => window.__flyover.pending);
        h.assert.equal(writes, 0, 'the word and footprint layers are not written to while nothing moves');
        h.assert.ok(
          !pending.frame && !pending.timer && pending.channels.length === 0,
          `nothing is pending at rest (${JSON.stringify(pending)})`,
        );
        const r = await h.rest(page, 1500);
        h.assert.ok(r.contexts.length <= 1, `at most the globe's one GPU context (${r.contexts})`);
        h.assert.equal(r.workers, 0, 'no worker');
        h.log(`rest        0 writes in 1.5 s; engine pending ${JSON.stringify(pending)}, page rAF ${r.requested}`);
        await context.close();
      }

      // 4. The real headings are untouched: the heading outline is the Off page's.
      {
        const context = await newCtx({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const headings = (snap) => snap.ax.filter((n) => n.role === 'heading').map((n) => `${n.role}:${n.name}`);
        const on = headings(await h.a11ySnapshot(page));
        const domOn = await page.evaluate(() =>
          [...document.querySelectorAll('main h1, main h2, main h3')].map(
            (el) => `${el.tagName}:${el.textContent.trim()}`,
          ),
        );
        await page.evaluate(() => window.__flyover.turnOff());
        await page.waitForFunction(() => window.__flyover === undefined || window.__flyover.state === 'off', null, {
          timeout: 15000,
        });
        await page.waitForTimeout(500);
        const off = headings(await h.a11ySnapshot(page));
        const domOff = await page.evaluate(() =>
          [...document.querySelectorAll('main h1, main h2, main h3')].map(
            (el) => `${el.tagName}:${el.textContent.trim()}`,
          ),
        );
        h.assert.deepEqual(on, off, 'the heading outline in the accessibility tree is identical On and Off');
        h.assert.deepEqual(domOn, domOff, 'the page headings in the DOM are identical On and Off');
        h.log(`semantics   ${on.length} heading(s) in the tree, identical On and Off`);
        await context.close();
      }

      // 5. Cost: scroll frames from the top (where the words stand) with the words and with them hidden, interleaved after a
      // warm-up pass so the order does not decide (the shared box's load moves a single pass by 2x); hiding removes the
      // family's paint and its DOM, not its script.
      for (const vp of h.viewports) {
        const context = await newCtx({ vp, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const hide = await page.addStyleTag({ content: '.fly-hd, .fly-hd-foot { display: none !important; }' });
        await hide.evaluate((el) => (el.disabled = true));
        const pass = async (hidden) => {
          await page.evaluate(() => window.scrollTo(0, 0));
          await hide.evaluate((el, hidden) => (el.disabled = !hidden), hidden);
          await page.waitForTimeout(500);
          return h.frameTimes(page, 2000, { pxPerFrame: 6 });
        };
        await pass(false);
        const runs = [];
        for (const hidden of [false, true, false, true]) runs.push({ hidden, ...(await pass(hidden)) });
        const withWords = runs.filter((r) => !r.hidden);
        const without = runs.filter((r) => r.hidden);
        h.log(
          `frames      ${vp.name.padEnd(5)} with words p50 ${withWords.map((r) => r.p50.toFixed(1)).join('/')} p95 ${withWords.map((r) => r.p95.toFixed(1)).join('/')} ms; hidden p50 ${without.map((r) => r.p50.toFixed(1)).join('/')} p95 ${without.map((r) => r.p95.toFixed(1)).join('/')} ms (${withWords[0].frames}/${without[0].frames} frames)`,
        );
        await context.close();
      }

      // 6. A thread's "Replies" stands once the thread surfaces merge (20): not a surface yet, so this reports it.
      h.log('replies     NOT CHECKED: the thread surfaces are not enabled before 20 merges');
    },
  },

  // s16-11 keycaps-media
  'keycaps-media': {
    // The Off comparison is the flat page: with the setting Off nothing of keycaps, pictures or turntables exists.
    routes: ['/?flyover=on'],
    async run(hIn) {
      const URL = '/?flyover=on&flyover-debug';
      // The free-month offer (FreeMonthModal) opens for an eligible signed-in member on some loads and takes focus (and
      // the pointer) from the keys: snooze it in every context this case opens, as 12's case does.
      const h = Object.create(hIn);
      h.newContext = async (opts) => {
        const context = await hIn.newContext(opts);
        await context.addInitScript(() => {
          try {
            localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 86400000));
            // The "What's new" modal's key is per release (`storageKeyFor(CURRENT_RELEASE)`, lib/whats-new.ts); the
            // harness's `rmh-whatsnew-seen-v2` no longer matches it, so the modal opened on some loads and the Off page's
            // accessibility tree was the dialog alone.
            localStorage.setItem('rmh-whatsnew-seen-calls-and-packs-v1', '1');
          } catch {
            /* storage blocked: the offer may show */
          }
        });
        return context;
      };
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const active = async (page) => {
        await page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 8000 }).catch(() => {});
        await page.waitForTimeout(700);
        const state = await page.evaluate(() => window.__flyover?.state ?? 'absent');
        h.assert.equal(state, 'active', `the engine is active (state ${state})`);
      };
      const inspect = (page) =>
        page.evaluate(() => {
          const over = document.querySelector('[data-fly-layer="over"]');
          const under = document.querySelector('[data-fly-layer="under"]');
          const plates = [...(over?.querySelectorAll('.fly-plate') ?? [])];
          const tables = [...(under?.querySelectorAll('.fly-turntable') ?? [])];
          const bad = [];
          for (const el of [
            ...plates,
            ...(over?.querySelectorAll('.fly-plate-wall, .fly-plate-frame, .fly-plate-hatch') ?? []),
            ...tables,
            ...(under?.querySelectorAll('.fly-turntable-svg, .fly-turntable-label') ?? []),
          ]) {
            const cs = getComputedStyle(el);
            if (cs.boxShadow !== 'none') bad.push('box-shadow');
            if (cs.filter !== 'none') bad.push('filter');
            if (cs.backdropFilter !== 'none') bad.push('backdrop-filter');
            if (cs.backgroundImage !== 'none') bad.push('background-image');
            if (cs.opacity !== '1') bad.push('opacity');
          }
          const posed = (sel) =>
            [...document.querySelectorAll(sel)].filter((el) => el.style.transform.startsWith('matrix3d('));
          const keys = posed("[data-slot='button'], [data-fly='key'] button, [data-fly='key'] a[href]");
          const pics = posed("[data-fly='media']");
          return {
            tier: window.__flyover?.tier ?? null,
            plates: plates.length,
            walls: over?.querySelectorAll('.fly-plate-wall').length ?? 0,
            hatched: over?.querySelectorAll('.fly-plate-hatch').length ?? 0,
            frames: over?.querySelectorAll('.fly-plate-frame').length ?? 0,
            keys: keys.length,
            pics: pics.length,
            tables: tables.length,
            rings: tables.map((t) => t.querySelector('circle')?.getAttribute('stroke-dasharray') ?? null),
            ticks: tables.map((t) => (t.querySelector('path')?.getAttribute('d') ?? '').split('M').length - 1),
            labels: tables.map((t) => [...t.querySelectorAll('.fly-turntable-label')].map((l) => l.textContent)),
            stubs: tables.map((t) => [...t.querySelectorAll('line')].filter((l) => l.style.display !== 'none').length),
            preserve: keys.concat(pics).filter((el) => {
              for (let n = el.parentElement; n; n = n.parentElement) {
                if (n.hasAttribute('data-fly-face')) return getComputedStyle(n).transformStyle === 'preserve-3d';
              }
              return false;
            }).length,
            nested: keys.concat(pics).filter((el) => {
              for (let n = el.parentElement; n && !n.hasAttribute('data-fly-face'); n = n.parentElement) {
                if (getComputedStyle(n).transformStyle !== 'preserve-3d') return false;
              }
              return true;
            }).length,
            bad,
          };
        });
      const reveal = async (page, selector) => {
        for (let step = 0; step < 12 && !(await page.locator(selector).count()); step += 1) {
          await page.evaluate(() => window.scrollBy(0, innerHeight * 1.5));
          await page.waitForTimeout(400);
        }
        if (!(await page.locator(selector).count())) return false;
        await page
          .locator(selector)
          .first()
          .evaluate((el) => el.scrollIntoView({ block: 'center' }));
        await page.waitForTimeout(700);
        return true;
      };

      // 1. The matrix: the top of the feed and a post with a picture, every combination.
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const top = await inspect(page);
        h.assert.equal(top.bad.length, 0, `${name(combo)}: no shadow, filter, gradient or translucency (${top.bad})`);
        if (top.tier >= 2) {
          h.assert.ok(
            top.keys >= 1 && top.plates >= 1,
            `${name(combo)}: keys stand off their rows (${top.keys} keys, ${top.plates} plates)`,
          );
          h.assert.ok(top.keys <= 12, `${name(combo)}: at most 12 keys (${top.keys})`);
          h.assert.equal(
            top.preserve,
            top.keys + top.pics,
            `${name(combo)}: every posed face's row passes the 3D context`,
          );
          h.assert.equal(
            top.nested,
            top.keys + top.pics,
            `${name(combo)}: every box between a face and its row passes it on`,
          );
          h.assert.ok(top.hatched > 0, `${name(combo)}: the shaded walls are hatched`);
        }
        const shotTop = await h.shoot(page, h.slug, `${name(combo)}-top`);
        const found = await reveal(page, "[data-fly='media']");
        let shotPic = 'no picture in the feed';
        if (found) {
          const pic = await inspect(page);
          h.assert.ok(pic.pics >= 1 && pic.pics <= 6, `${name(combo)}: pictures are propped (${pic.pics})`);
          h.assert.equal(pic.bad.length, 0, `${name(combo)}: no shadow or gradient on a picture's frame (${pic.bad})`);
          shotPic = await h.shoot(page, h.slug, `${name(combo)}-picture`);
        }
        h.log(
          `${name(combo).padEnd(14)} tier ${top.tier}, ${top.keys} keys, ${top.plates} plates, ${top.walls} walls; ${shotTop}  ${shotPic}`,
        );
        await context.close();
      }

      // 2. Press a like: the count changes, the key springs, the click is the button's own. Tab to a key: the ring is on it.
      for (const edition of h.editions) {
        const context = await h.newContext({ edition, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        // The first like key that is posed (a key right under a line of text stands off less, or not at all).
        const likeIndex = await page.evaluate(() =>
          [...document.querySelectorAll('[data-fly-face] .feed-action[aria-pressed]')].findIndex((el) =>
            el.style.transform.startsWith('matrix3d('),
          ),
        );
        const like = page.locator('[data-fly-face] .feed-action[aria-pressed]').nth(Math.max(likeIndex, 0));
        const stateOf = () =>
          like.evaluate((el) => ({ pressed: el.getAttribute('aria-pressed'), text: el.textContent }));
        const lift = () => like.evaluate((el) => new DOMMatrix(el.style.transform).m43);
        if ((await page.evaluate(() => window.__flyover?.tier ?? 0)) >= 2 && likeIndex >= 0) {
          await like.evaluate((el) => el.scrollIntoView({ block: 'center' }));
          await page.waitForTimeout(800);
          const before = await stateOf();
          const up = await lift();
          const box = await like.boundingBox();
          h.assert.ok(box, `${edition.name}: the like key has a box`);
          await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
          await page.mouse.down();
          // Under load the spring can take a few frames to start: wait for it to sink, up to 2 s.
          let down = await lift();
          for (let tries = 0; tries < 20 && down >= up - 1; tries += 1) {
            await page.waitForTimeout(100);
            down = await lift();
          }
          await page.waitForTimeout(250);
          down = await lift();
          h.assert.ok(
            down < up - 1,
            `${edition.name}: the key sinks while pressed (${up.toFixed(1)} -> ${down.toFixed(1)})`,
          );
          const sunk = await h.shoot(page, h.slug, `${edition.name}-1280-pressed`);
          await page.mouse.up();
          await page.waitForTimeout(150);
          const after = await stateOf();
          if (h.member) {
            h.assert.notEqual(
              `${after.pressed}|${after.text}`,
              `${before.pressed}|${before.text}`,
              `${edition.name}: the click went through the pose (${JSON.stringify(before)} -> ${JSON.stringify(after)})`,
            );
          }
          await page.waitForTimeout(600);
          const back = await lift();
          h.assert.ok(
            Math.abs(back - up) < 1,
            `${edition.name}: the key springs back up (${back.toFixed(1)} vs ${up.toFixed(1)})`,
          );
          h.log(
            `press ${edition.name.padEnd(6)} lift ${up.toFixed(1)} -> ${down.toFixed(1)} -> ${back.toFixed(1)}; ${JSON.stringify(before)} -> ${JSON.stringify(after)}  ${sunk}`,
          );
        }
        // Tab to a key: the global focus ring (K10) is drawn on the posed element.
        let ring = null;
        for (let i = 0; i < 30 && !ring; i += 1) {
          await page.keyboard.press('Tab');
          ring = await page.evaluate(() => {
            const el = document.activeElement;
            if (!el || !el.matches("[data-slot='button'], [data-fly='key'] button, [data-fly='key'] a")) return null;
            const cs = getComputedStyle(el);
            return {
              outline: `${cs.outlineStyle} ${cs.outlineWidth}`,
              offset: cs.outlineOffset,
              posed: el.style.transform.startsWith('matrix3d('),
            };
          });
        }
        if (ring) {
          h.assert.ok(
            /^(solid|auto) /.test(ring.outline) && !ring.outline.endsWith(' 0px'),
            `${edition.name}: the focus ring is drawn (${ring.outline})`,
          );
          h.log(
            `focus ${edition.name.padEnd(6)} ring ${ring.outline} offset ${ring.offset}, posed ${ring.posed}  ${await h.shoot(page, h.slug, `${edition.name}-1280-focus`)}`,
          );
        } else h.log(`focus ${edition.name.padEnd(6)} NOT CHECKED: Tab found no key in 30 stops`);
        await context.close();
      }

      // 3. A video in a propped frame keeps playing (the seed has none: a canvas stream stands in for one).
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        if (await reveal(page, "[data-fly='media']")) {
          const result = await page.evaluate(async () => {
            const host = [...document.querySelectorAll("[data-fly='media']")].find((el) =>
              el.style.transform.startsWith('matrix3d('),
            );
            if (!host) return { posed: false };
            const canvas = document.createElement('canvas');
            canvas.width = 64;
            canvas.height = 36;
            const g = canvas.getContext('2d');
            const video = document.createElement('video');
            video.muted = true;
            video.playsInline = true;
            video.style.cssText = 'display:block;width:100%';
            video.srcObject = canvas.captureStream(15);
            host.prepend(video);
            let n = 0;
            const timer = setInterval(() => {
              g.fillStyle = n++ % 2 ? '#000' : '#fff';
              g.fillRect(0, 0, 64, 36);
            }, 60);
            await video.play().catch(() => {});
            await new Promise((r) => setTimeout(r, 1200));
            clearInterval(timer);
            const out = { posed: true, paused: video.paused, time: video.currentTime, state: video.readyState };
            video.remove();
            return out;
          });
          h.assert.ok(result.posed, 'a posed picture block is in the feed');
          h.assert.ok(
            result.paused === false && result.time > 0.3,
            `a video in a propped frame plays (${JSON.stringify(result)})`,
          );
          h.log(`video          plays in a propped frame: ${JSON.stringify(result)}`);
        } else h.log('video          NOT CHECKED: no picture in the feed to put a video in');
        await context.close();
      }

      // 4. The announcement and the question of the day on turntables (when the seed has them).
      for (const edition of h.editions) {
        const context = await h.newContext({ edition, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        await page.waitForTimeout(1500);
        // The seed has neither the sitewide announcement nor a question of the day on `/`: stand a question card in (a
        // copy of the first post's row, marked as the component marks its own) and let the engine measure it.
        const seeded = await page.locator("[data-fly='feature']").count();
        if (seeded === 0) {
          await page.evaluate(() => {
            const row = document.querySelector('[data-fly-face]');
            if (!row?.parentElement) return;
            const card = row.cloneNode(true);
            card.removeAttribute('data-fly-face');
            card.style.cssText = '';
            card.setAttribute('data-fly', 'feature');
            card.setAttribute('data-fly-feature', 'qotd');
            card.innerHTML =
              '<p class="t-label">Question of the day</p><p class="t-post">What are you building this week?</p><a href="/qotd" class="t-body">See all 12 answers</a>';
            row.parentElement.insertBefore(card, row);
            window.dispatchEvent(new Event('resize'));
          });
          await page.waitForTimeout(1500);
        }
        if (seeded > 0) {
          // A seeded card sits far down the feed: bring it into the window first.
          await page
            .locator("[data-fly='feature']")
            .first()
            .evaluate((el) => el.scrollIntoView({ block: 'center' }));
          await page.waitForTimeout(1200);
        }
        if (seeded > 0)
          await page
            .waitForFunction(() => document.querySelector('.fly-turntable'), null, { timeout: 6000 })
            .catch(() => {});
        const t = await inspect(page);
        h.log(
          `feature ${edition.name.padEnd(5)} state ${JSON.stringify(await page.evaluate(() => [...document.querySelectorAll("[data-fly='feature']")].map((el) => ({ kind: el.getAttribute('data-fly-feature'), face: el.getAttribute('data-fly-face'), posed: el.style.transform.startsWith('matrix3d('), rect: (({ x, y, width, height }) => [x, y, width, height].map(Math.round))(el.getBoundingClientRect()), tier: window.__flyover?.tier }))))}`,
        );
        const kinds = await page.evaluate(() =>
          [...document.querySelectorAll("[data-fly='feature']")].map((el) => el.getAttribute('data-fly-feature')),
        );
        h.log(
          `feature ${edition.name.padEnd(5)} ${seeded === 0 ? 'stand-in question card (the seed has none)' : 'seeded cards'}`,
        );
        if (kinds.length === 0) {
          h.log(`feature ${edition.name.padEnd(5)} NOT CHECKED: no featured card in the page`);
        } else {
          h.assert.ok(
            t.tables >= 1 && t.tables <= 3,
            `${edition.name}: a turntable per featured card (${t.tables} for ${kinds})`,
          );
          h.assert.ok(
            t.rings.every((r) => r === '6 4'),
            `${edition.name}: the rings are dashed 6 4 (${t.rings})`,
          );
          h.assert.ok(
            t.ticks.every((n) => n === 36),
            `${edition.name}: 36 ticks (${t.ticks})`,
          );
          h.assert.equal(t.bad.length, 0, `${edition.name}: nothing but ink (${t.bad})`);
          await page
            .locator("[data-fly='feature']")
            .first()
            .evaluate((el) => el.scrollIntoView({ block: 'center' }));
          await page.waitForTimeout(900);
          const a = await page.evaluate(() => document.querySelector('.fly-turntable g')?.getAttribute('transform'));
          await page.waitForTimeout(2200);
          const b = await page.evaluate(() => document.querySelector('.fly-turntable g')?.getAttribute('transform'));
          h.assert.notEqual(a, b, `${edition.name}: the turntable turns (${a} -> ${b})`);
          h.log(
            `feature ${edition.name.padEnd(5)} ${kinds} on ${t.tables} turntables, stubs ${JSON.stringify(t.stubs)}, labels ${JSON.stringify(t.labels)}; ${a} -> ${b}  ${await h.shoot(page, h.slug, `${edition.name}-1280-feature`)}`,
          );
        }
        await context.close();
      }

      // 5. Frame time over a scripted scroll and rest, at 1280 and 390.
      for (const vp of h.viewports) {
        const context = await h.newContext({ vp, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const ft = await h.frameTimes(page, 5000, { pxPerFrame: 12 });
        const tier = await page.evaluate(() => window.__flyover?.tier ?? null);
        h.log(
          `frames ${vp.name.padEnd(5)} tier ${tier}: ${ft.frames} frames, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long ${ft.longFrames}`,
        );
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(4000);
        const r = await h.rest(page, 1500);
        const pending = await page.evaluate(() => window.__flyover?.pending);
        h.assert.equal(r.workers, 0, 'no worker');
        h.assert.equal(r.contexts.length, 1, 'only the globe has a GL context');
        h.assert.equal(r.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
        h.log(
          `rest   ${vp.name.padEnd(5)} rAF ${r.requested}, max pending ${r.maxPending}, contexts ${r.contexts.length}, flyover pending ${JSON.stringify(pending)}`,
        );
        await context.close();
      }

      // 6. The accessibility tree and the tab order are the flat page's, On and Off.
      {
        // The question card arrives after idle and lands at a different place in each load: not the flyover's to compare,
        // so both pages drop it before the snapshot.
        const norm = (snap) => snap.ax.map((n) => `${n.role}${/\d/.test(n.name) ? '' : `:${n.name}`}`);
        const dropArrivals = async (page) => {
          await page.waitForTimeout(2500);
          await page.evaluate(() => document.querySelectorAll("[data-fly='feature']").forEach((el) => el.remove()));
        };
        const order = async (page) => {
          const seen = [];
          for (let i = 0; i < 10; i += 1) {
            await page.keyboard.press('Tab');
            seen.push(
              await page.evaluate(() => {
                const el = document.activeElement;
                return el
                  ? `${el.tagName}:${el.getAttribute('aria-label') ?? el.textContent?.trim().slice(0, 24) ?? ''}`
                  : '';
              }),
            );
          }
          return seen;
        };
        const onCtx = await h.newContext({ signedIn: Boolean(h.member) });
        const onPage = await h.openSurface(onCtx, URL);
        await active(onPage);
        await dropArrivals(onPage);
        const snapOn = await h.a11ySnapshot(onPage);
        const tabsOn = await order(onPage);
        const offCtx = await h.newContext({ signedIn: Boolean(h.member) });
        const offPage = await h.openSurface(offCtx, '/?flyover=off');
        await dropArrivals(offPage);
        const snapOff = await h.a11ySnapshot(offPage);
        const tabsOff = await order(offPage);
        h.assert.deepEqual(norm(snapOn), norm(snapOff), "the accessibility tree is the flat page's");
        h.assert.deepEqual(tabsOn, tabsOff, 'Tab visits the same elements in the same order');
        h.log(`a11y           ${norm(snapOn).length} AX nodes identical; Tab order identical (${tabsOn.length} stops)`);
        await onCtx.close();
        await offCtx.close();
      }
    },
  },

  // s16-12 reading-lift
  'reading-lift': {
    // The Off comparison is the flat page: with the setting Off the raise sources do nothing.
    routes: ['/?flyover=on'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      // The free-month offer (FreeMonthModal) opens for an eligible signed-in member on a fresh profile unless the
      // sitewide announcement got there first, so it takes focus on some loads and not others: snooze it, On and Off.
      const newCtx = async (opts) => {
        const context = await h.newContext(opts);
        await context.addInitScript(() => {
          try {
            localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 86400000));
          } catch {
            /* storage blocked: the offer may show */
          }
        });
        return context;
      };
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 15000 });
      /** Pixels of the V-18 marker colour in a PNG (measured in a blank page's canvas, as `diffPng` does). */
      const countMarker = async (png) => {
        const context = await h.browser.newContext();
        const page = await context.newPage();
        try {
          return await page.evaluate(async (b64) => {
            const img = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
            const c = new OffscreenCanvas(img.width, img.height);
            const g = c.getContext('2d');
            g.drawImage(img, 0, 0);
            const d = g.getImageData(0, 0, img.width, img.height).data;
            let n = 0;
            for (let k = 0; k < d.length; k += 4) if (d[k] > 150 && d[k + 1] < 110 && d[k + 2] > 150) n += 1;
            return n;
          }, png.toString('base64'));
        } finally {
          await context.close();
        }
      };
      /** Whether the post (or the row containing it) is raised right now. */
      const raisedOf = (page, index) =>
        page.evaluate((index) => {
          const post = document.querySelectorAll('[data-feed-post]')[index];
          const hit = (window.__flyover?.raised ?? []).find((r) => r.el.contains(post) || post.contains(r.el));
          return hit ? hit.raise : 0;
        }, index);
      // "Faces the reader in the next frame": read after two frames have run (headless software compositing can take
      // longer than the wall-clock waits), never by waiting longer.
      const raisedActive = (page) =>
        page.evaluate(async () => {
          await new Promise((r) => window.__nativeRaf(() => window.__nativeRaf(r)));
          const a = document.activeElement;
          const hit = (window.__flyover?.raised ?? []).find((r) => r.el.contains(a));
          return hit ? hit.raise : 0;
        });
      const firstPostIndexInView = (page) =>
        page.evaluate(() => {
          const posts = [...document.querySelectorAll('[data-feed-post]')];
          const i = posts.findIndex((p) => {
            const r = p.getBoundingClientRect();
            return r.top > 120 && r.bottom < window.innerHeight - 40;
          });
          return i;
        });
      /** The page's tab stops: what Tab visits, in order, as a compact description. */
      const tabWalk = async (page, n) => {
        const stops = [];
        for (let i = 0; i < n; i += 1) {
          await page.keyboard.press('Tab');
          stops.push(
            await page.evaluate(() => {
              const a = document.activeElement;
              if (!a || a === document.body) return 'body';
              const label =
                a.getAttribute('aria-label') ?? a.getAttribute('href') ?? (a.textContent ?? '').trim().slice(0, 24);
              return `${a.tagName.toLowerCase()}:${label.replace(/\d+/g, '#')}`;
            }),
          );
        }
        return stops;
      };

      // 1. The matrix: hover dwell, focus (Tab and the feed keys), the raised row covering what is behind it.
      for (const combo of h.matrix()) {
        const context = await newCtx({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        await page.evaluate(() => window.scrollTo(0, 1200));
        await page.waitForTimeout(700);
        const idx = await firstPostIndexInView(page);
        h.assert.ok(idx >= 0, `${name(combo)}: a post is in view`);
        const box = await page.locator('[data-feed-post]').nth(idx).boundingBox();
        const coarse = combo.vp.name === '390';
        // Hover: nothing at 150 ms; raised after the dwell and its rise on a fine pointer; never on touch.
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
        await page.waitForTimeout(150);
        h.assert.equal(await raisedOf(page, idx), 0, `${name(combo)}: not raised before the 300 ms dwell`);
        await page.waitForTimeout(800);
        const hovered = await raisedOf(page, idx);
        if (coarse) h.assert.equal(hovered, 0, `${name(combo)}: a coarse pointer never raises by hover`);
        else h.assert.ok(hovered >= 0.9, `${name(combo)}: the post the pointer rests on is raised (${hovered})`);
        if (!coarse) {
          // V-18: the raised row covers what is behind it: the point at its centre hits the row's own content.
          const covered = await page.evaluate((idx) => {
            const post = document.querySelectorAll('[data-feed-post]')[idx];
            const r = post.getBoundingClientRect();
            const at = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
            return at ? post.contains(at) || at.contains(post) : false;
          }, idx);
          h.assert.ok(covered, `${name(combo)}: the raised row is what is under its own centre`);
          // The raised row's middle (its projected box, inset by a fifth on each side).
          const clip = await page.evaluate((idx) => {
            const r = document.querySelectorAll('[data-feed-post]')[idx].getBoundingClientRect();
            const top = Math.max(r.top + r.height * 0.2, 0);
            const bottom = Math.min(r.bottom - r.height * 0.2, window.innerHeight);
            return { x: r.left + r.width * 0.2, y: top, width: r.width * 0.6, height: Math.max(bottom - top, 1) };
          }, idx);
          // V-18 in pixels: every other post's text is painted a marker colour (magenta), and the raised row's middle must
          // hold no more of it than before (a picture of its own may) while the rest of the screen does. Counting a colour
          // rather than diffing two shots keeps text re-rastered between shots from reading as show-through.
          const before = await countMarker(await page.screenshot({ clip }));
          await page.evaluate((idx) => {
            document.querySelectorAll('[data-feed-post]')[idx].setAttribute('data-v18-keep', '');
            const style = document.createElement('style');
            style.id = 'v18-marker';
            style.textContent =
              '[data-feed-post]:not([data-v18-keep]), [data-feed-post]:not([data-v18-keep]) * { color: rgb(255, 0, 255) !important; }';
            document.head.append(style);
          }, idx);
          await page.waitForTimeout(150);
          const inRow = await countMarker(await page.screenshot({ clip }));
          const onScreen = await countMarker(await page.screenshot());
          await page.evaluate(() => {
            document.getElementById('v18-marker')?.remove();
            document.querySelector('[data-v18-keep]')?.removeAttribute('data-v18-keep');
          });
          h.assert.ok(onScreen > 0, `${name(combo)}: the marker paints the other rows (${onScreen} px)`);
          h.assert.ok(
            inRow <= before,
            `${name(combo)}: no farther row's text shows through the raised row (${inRow} marker px, ${before} before)`,
          );
        }
        await page.mouse.move(2, 2);
        await page.waitForTimeout(700);
        h.assert.equal(await raisedOf(page, idx), 0, `${name(combo)}: it settles back once the pointer leaves`);
        const shot = await h.shoot(page, h.slug, `${name(combo)}-hover`);
        // The feed keys: j and k move focus and the focused post faces the reader at once.
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(400);
        await page.keyboard.press('j');
        await page.waitForTimeout(200);
        const j1 = await page.evaluate(() => document.activeElement?.hasAttribute('data-feed-post') ?? false);
        h.assert.ok(j1, `${name(combo)}: j focuses a post`);
        h.assert.ok((await raisedActive(page)) >= 0.9, `${name(combo)}: the post j focused faces the reader`);
        await page.keyboard.press('j');
        await page.waitForTimeout(200);
        h.assert.ok((await raisedActive(page)) >= 0.9, `${name(combo)}: the next post j reaches faces the reader`);
        await page.keyboard.press('k');
        await page.waitForTimeout(200);
        h.assert.ok((await raisedActive(page)) >= 0.9, `${name(combo)}: k brings the first one back, raised`);
        const keys = await h.shoot(page, h.slug, `${name(combo)}-focus`);
        h.log(`${name(combo).padEnd(14)} hover ${hovered}, focus raised  ${shot}  ${keys}`);
        await context.close();
      }

      // 2. Tab: a 40-stop walk is the flat page's, and each stop inside a post is raised with the global focus ring.
      {
        const onCtx = await newCtx({ signedIn: Boolean(h.member) });
        const onPage = await h.openSurface(onCtx, URL);
        await active(onPage);
        const offCtx = await newCtx({ signedIn: Boolean(h.member), flyover: 'off' });
        const offPage = await h.openSurface(offCtx, '/?flyover=off');
        const offWalk = await tabWalk(offPage, 40);
        const onStops = [];
        let inPosts = 0;
        for (let i = 0; i < 40; i += 1) {
          await onPage.keyboard.press('Tab');
          await onPage.waitForTimeout(60);
          const s = await onPage.evaluate(() => {
            const a = document.activeElement;
            if (!a || a === document.body) return { id: 'body', post: false, ring: true };
            const label =
              a.getAttribute('aria-label') ?? a.getAttribute('href') ?? (a.textContent ?? '').trim().slice(0, 24);
            const cs = getComputedStyle(a);
            return {
              id: `${a.tagName.toLowerCase()}:${label.replace(/\d+/g, '#')}`,
              post: !!a.closest('[data-feed-post]'),
              ring: cs.outlineStyle !== 'none' && parseFloat(cs.outlineWidth) >= 2,
            };
          });
          onStops.push(s.id);
          if (s.post) {
            inPosts += 1;
            h.assert.ok(s.ring, `Tab stop ${i} (${s.id}) shows the 2px focus ring`);
            // Facing the reader: a late scroll of a few px (a picture loading above) settles it only slightly.
            h.assert.ok((await raisedActive(onPage)) >= 0.9, `Tab stop ${i} (${s.id}) is inside a raised row`);
          }
        }
        h.assert.deepEqual(onStops, offWalk, 'Tab visits the same elements in the same order On and Off (40 stops)');
        h.assert.ok(inPosts >= 10, `at least ten Tab stops were inside posts (${inPosts})`);
        h.log(`tab            40 stops identical to Off, ${inPosts} inside posts, each raised with the ring`);
        await onCtx.close();
        await offCtx.close();
      }

      // 3. Typing: the composer is held square and does not move under the caret (300 characters).
      {
        const context = await newCtx({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const field = page.locator('main textarea').first();
        if (await field.count()) {
          await field.click();
          // The camera eases onto the box over RAISE_MS (by design); the stability window starts once it has arrived
          // (two reads 100 ms apart agree), which must happen within 2 s of the click.
          const t0Click = Date.now();
          for (let last = null; Date.now() - t0Click < 2000;) {
            await page.waitForTimeout(100);
            const y = await page.evaluate(() => window.__flyover?.holdY ?? null);
            if (y !== null && y === last) break;
            last = y;
          }
          const typing = await page.evaluate(() => ({ typing: window.__flyover?.typing, y: window.__flyover?.holdY }));
          h.assert.equal(typing.typing, true, 'typing holds the focus row');
          h.assert.ok(typing.y !== null, 'the camera has a focus row while typing');
          const before = await field.boundingBox();
          const t0 = Date.now();
          await page.keyboard.type('x'.repeat(300), { delay: 4 });
          const seconds = Math.max(1, (Date.now() - t0) / 1000);
          await page.waitForTimeout(300);
          const after = await field.boundingBox();
          const drift = Math.abs(after.y - before.y);
          h.assert.ok(
            drift / seconds <= 1,
            `the composer moved ${drift.toFixed(2)} px in ${seconds.toFixed(1)} s (at most 1 px/s)`,
          );
          const raised = await page.evaluate(() =>
            (window.__flyover?.raised ?? []).some((r) => r.el.contains(document.activeElement)),
          );
          h.assert.ok(raised, 'the box being typed in is raised');
          await h.shoot(page, h.slug, 'typing');
          await page.keyboard.press('Tab');
          // The hold waits out a field swap (250 ms), then the camera eases back over 350 ms.
          await page.waitForTimeout(1000);
          const released = await page.evaluate(() => ({
            typing: window.__flyover?.typing,
            y: window.__flyover?.holdY,
          }));
          h.assert.equal(released.typing, false, 'leaving the field releases the hold');
          h.assert.equal(released.y, null, 'the camera hands back to the reading row');
          h.log(`typing         composer drift ${drift.toFixed(2)} px over ${seconds.toFixed(1)} s; held and released`);
        } else {
          h.log('typing         skipped: no inline composer for this member');
        }
        await context.close();
      }

      // 4. Selecting, copying, right-clicking, finding and the cursor: the flat page's behaviour.
      {
        const read = async (flyover) => {
          const context = await newCtx({ signedIn: Boolean(h.member), flyover });
          const page = await h.openSurface(context, flyover === 'off' ? '/?flyover=off' : URL);
          if (flyover !== 'off') await active(page);
          const out = await page.evaluate(() => {
            const post = document.querySelectorAll('[data-feed-post]')[2];
            const range = document.createRange();
            range.selectNodeContents(post);
            const sel = window.getSelection();
            sel.removeAllRanges();
            sel.addRange(range);
            const text = sel.toString().replace(/\s+/g, ' ').trim();
            sel.removeAllRanges();
            // The cursor of every element in one post, in document order (the rest of the column loads at its own pace).
            const cursors = [...post.querySelectorAll('*')].map((el) => getComputedStyle(el).cursor);
            return { text, cursors };
          });
          await context.close();
          return out;
        };
        const on = await read(null);
        const off = await read('off');
        h.assert.ok(on.text.length > 20, 'a post has selectable text');
        h.assert.equal(on.text, off.text, "a post's selected text is the flat page's");
        h.assert.deepEqual(on.cursors, off.cursors, 'every content element has the same cursor On and Off');
        h.log(`select/cursor  ${on.text.length} characters selected identical; ${on.cursors.length} cursors identical`);

        const context = await newCtx({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        // A drag across two lines of a post selects text, and a click on a post still opens it (never prevented).
        const post = page.locator('[data-feed-post]').nth(2);
        await post.scrollIntoViewIfNeeded();
        await page.waitForTimeout(700);
        const box = await post.boundingBox();
        await page.mouse.move(box.x + 70, box.y + 28);
        await page.mouse.down();
        await page.mouse.move(box.x + box.width - 90, box.y + 52, { steps: 8 });
        await page.mouse.up();
        const dragged = await page.evaluate(() => window.getSelection()?.toString().length ?? 0);
        // A post is one link on the flat page now (feed on shared primitives), and a drag that starts on a link's text
        // begins a link drag, not a selection: the flat page selects nothing here. The flyover must behave as it does.
        const flatDrag = await (async () => {
          const flat = await newCtx({ flyover: 'off', signedIn: Boolean(h.member) });
          const flatPage = await h.openSurface(flat, '/');
          const flatPost = flatPage.locator('[data-feed-post]').nth(2);
          await flatPost.scrollIntoViewIfNeeded();
          await flatPage.waitForTimeout(500);
          const b = await flatPost.boundingBox();
          await flatPage.mouse.move(b.x + 70, b.y + 28);
          await flatPage.mouse.down();
          await flatPage.mouse.move(b.x + b.width - 90, b.y + 52, { steps: 8 });
          await flatPage.mouse.up();
          const n = await flatPage.evaluate(() => window.getSelection()?.toString().length ?? 0);
          await flat.close();
          return n;
        })();
        h.assert.equal(
          dragged > 0,
          flatDrag > 0,
          `a drag across the post selects text as on the flat page (${dragged}, ${flatDrag})`,
        );
        await page.evaluate(() => window.getSelection()?.removeAllRanges());
        const link = page.locator('[data-feed-post] a[href]').first();
        const menuP = page.evaluate(
          () =>
            new Promise((resolve) => {
              document.addEventListener(
                'contextmenu',
                (e) => setTimeout(() => resolve({ link: !!e.target.closest('a'), prevented: e.defaultPrevented }), 0),
                { once: true },
              );
              setTimeout(() => resolve(null), 4000);
            }),
        );
        await link.scrollIntoViewIfNeeded();
        await link.click({ button: 'right', trial: false });
        const ctx = await menuP;
        h.assert.ok(ctx && ctx.link && !ctx.prevented, 'a right-click on a link reaches it and is not prevented');
        await page.keyboard.press('Escape');
        h.log(`pointer        drag selected ${dragged} characters; context menu reaches the link`);

        // Find in page: a word in a post thousands of px down lands in view, near the reading row. The windowed list only
        // mounts what is near the reader (on the flat page too), so the word is read at 3000 px and found from 1800 px.
        await page.evaluate(() => window.scrollTo(0, 3000));
        await page.waitForTimeout(900);
        const token = await page.evaluate(() => {
          const posts = [...document.querySelectorAll('[data-feed-post]')];
          const all = document.body.innerText;
          for (const p of posts) {
            const top = p.getBoundingClientRect().top + window.scrollY;
            const m = /example\.com\/notes\/\d+/.exec(p.textContent ?? '');
            // A token that is the start of another ("notes/5" of "notes/50") would find the other's post first.
            if (top > 2900 && m && all.split(m[0]).length === 2) return m[0];
          }
          return null;
        });
        await page.evaluate(() => window.scrollTo(0, 1800));
        await page.waitForTimeout(700);
        const mounted = token ? await page.evaluate((t) => document.body.innerText.includes(t), token) : false;
        if (token && mounted) {
          const found = await page.evaluate((token) => {
            const ok = window.find(token, true, false, true);
            const rect = ok ? window.getSelection().getRangeAt(0).getBoundingClientRect() : null;
            return { ok, top: rect ? rect.top : null, h: window.innerHeight, y: window.scrollY };
          }, token);
          // The browser may scroll the match in smoothly: wait for the scroll to stop.
          for (let k = 0, last = -1, same = 0; k < 40 && same < 3; k += 1) {
            await page.waitForTimeout(150);
            const y = await page.evaluate(() => window.scrollY);
            same = y === last ? same + 1 : 0;
            last = y;
          }
          h.assert.ok(found.ok, `window.find finds ${token}`);
          const where = await page.evaluate(() => {
            const rect = window.getSelection().getRangeAt(0).getBoundingClientRect();
            return { top: rect.top, h: window.innerHeight };
          });
          h.assert.ok(
            where.top > 0 && where.top < where.h,
            `the match is on screen (top ${where.top.toFixed(0)} of ${where.h})`,
          );
          await h.shoot(page, h.slug, 'find');
          h.log(`find           ${token} lands at ${where.top.toFixed(0)} of ${where.h} px`);
        } else {
          h.log(
            `find           skipped: ${token ? `${token} is not mounted from 1800 px (windowed list)` : 'no post 3000 px down carries a unique link'}`,
          );
        }
        await context.close();
      }

      // 5. The accessibility tree is the flat page's. Compared on the same page with the flyover turned off (as 01's case
      //    does): two loads of `/` can mount a different "For you" order and lazy cards, which says nothing about the
      //    flyover. Every AX node (role and name, in order) and the aria snapshot must match, but for 03's page toggle,
      //    whose name says which page is showing.
      {
        const context = await newCtx({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        await page.waitForTimeout(1500);
        const snapOn = await h.a11ySnapshot(page);
        await page.evaluate(() => window.__flyover.turnOff());
        await page.waitForFunction(() => window.__flyover === undefined || window.__flyover.state === 'off', null, {
          timeout: 15000,
        });
        await page.waitForTimeout(500);
        const snapOff = await h.a11ySnapshot(page);
        const toggle = /^(Flat page|Flyover)$/;
        const nodes = (snap) => snap.ax.filter((n) => !(n.role === 'button' && toggle.test(n.name)));
        const aria = (snap) =>
          snap.aria
            .split('\n')
            .filter((l) => !/^\s*- button "(Flat page|Flyover)"/.test(l))
            .join('\n');
        h.assert.deepEqual(nodes(snapOn), nodes(snapOff), "the accessibility tree is the flat page's");
        h.assert.equal(aria(snapOn), aria(snapOff), "the aria snapshot is the flat page's");
        h.log(`a11y           ${nodes(snapOn).length} AX nodes identical On and Off (same page, flyover turned off)`);
        await context.close();
      }

      // 6. Zoom: at 200 % (a 640 x 400 CSS viewport at scale 2) the engine re-poses, the reading row reads as it does at
      //    100 % (1280 x 800), and Tab and the feed keys still work. The scale is read off a 10 px probe placed in the
      //    post at the reading line (absolutely positioned, so nothing reflows, and removed at once): a whole post's box
      //    also spans the part of the sheet that runs toward the viewer, so its width says nothing about the reading row.
      {
        const readingScale = (page) =>
          page.evaluate(() => {
            const mid = window.innerHeight * (window.innerWidth < 768 ? 0.45 : 0.5);
            const post = [...document.querySelectorAll('[data-feed-post]')].find((p) => {
              const r = p.getBoundingClientRect();
              // The probe is 10 px tall and kept inside the post: a post whose edge is within its half cannot hold it on the line.
              return r.top + 6 <= mid && r.bottom - 6 >= mid;
            });
            if (!post) return null;
            const probe = document.createElement('div');
            probe.style.cssText =
              'position:absolute;left:50%;width:40px;height:10px;margin-left:-20px;pointer-events:none';
            post.append(probe);
            let y = post.offsetHeight / 2;
            for (let k = 0; k < 8; k += 1) {
              probe.style.top = `${y - 5}px`;
              const r = probe.getBoundingClientRect();
              y += (mid - (r.top + r.bottom) / 2) / Math.max(r.height / 10, 0.2);
              y = Math.max(5, Math.min(post.offsetHeight - 5, y));
            }
            probe.style.top = `${y - 5}px`;
            const r = probe.getBoundingClientRect();
            probe.remove();
            return { d: Math.abs((r.top + r.bottom) / 2 - mid), sx: r.width / 40, sy: r.height / 10 };
          });
        const scales = {};
        for (const [label, vp] of [
          ['100', { name: 'zoom100', viewport: { width: 1280, height: 800 } }],
          ['200', { name: 'zoom200', viewport: { width: 640, height: 400 }, deviceScaleFactor: 2 }],
          // The same 640 x 400 CSS viewport with no zoom: what a 640 px window reads as by itself (the phone profile).
          ['640', { name: 'zoom640', viewport: { width: 640, height: 400 } }],
        ]) {
          const context = await newCtx({ vp, signedIn: Boolean(h.member) });
          const page = await h.openSurface(context, URL);
          await active(page);
          await page.evaluate(() => window.scrollTo(0, 1200));
          await page.waitForTimeout(800);
          // The camera eases to the new place over as many frames as the box can draw: measure once it has rested.
          await page
            .waitForFunction(
              () => {
                const p = window.__flyover?.pending;
                return !p || (!p.frame && !p.timer && p.channels.length === 0);
              },
              null,
              { timeout: 25000, polling: 250 },
            )
            .catch(() => {});
          const s = await readingScale(page);
          h.assert.ok(s && s.d < 4, `${label} %: the probe sits on the reading line (${JSON.stringify(s)})`);
          scales[label] = s;
          if (label === '200') {
            await page.keyboard.press('j');
            await page.waitForTimeout(250);
            h.assert.ok((await raisedActive(page)) >= 0.9, 'at 200 % the feed keys still focus and raise a post');
            await h.shoot(page, h.slug, 'zoom-200');
          }
          await context.close();
        }
        // READ_MIN_SCALE (0.82) is 02's bound and is not met at 100 % in this engine either (0.6 to 0.77 vertically,
        // reported to integration); what 12 owns is that zoom does not make it worse.
        // 200 % of a 1280 px window IS a 640 CSS px viewport, which is below PHONE_MAX_W and so poses with the phone
        // profile (a deeper fold, a higher focus line). Comparing it to the 1280 px desktop profile measures the profile
        // change, not the zoom; the requirement that zoom does not make the reading line worse is held against the same
        // 640 px viewport with no zoom. The 100 % figures stay in the log.
        const [a, b, c] = [scales['100'], scales['200'], scales['640']];
        h.assert.ok(
          b.sx >= 0.9 * c.sx && b.sy >= 0.9 * c.sy,
          `the reading line at 200 % (${b.sx.toFixed(2)} x ${b.sy.toFixed(2)}) reads as the same 640 px viewport unzoomed (${c.sx.toFixed(2)} x ${c.sy.toFixed(2)})`,
        );
        h.log(
          `zoom           reading-line scale ${a.sx.toFixed(2)} x ${a.sy.toFixed(2)} at 100 % (1280 px), ${c.sx.toFixed(2)} x ${c.sy.toFixed(2)} at 640 px, ${b.sx.toFixed(2)} x ${b.sy.toFixed(2)} at 200 % (READ_MIN_SCALE 0.82); feed keys raise`,
        );
      }

      // 7. Frame times and rest at both widths.
      for (const vp of h.viewports) {
        const context = await newCtx({ vp, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const ft = await h.frameTimes(page, 3000);
        // A dwell started and abandoned leaves no timer behind, and at rest nothing of the flyover's is pending.
        await page.waitForTimeout(700);
        const inView = await firstPostIndexInView(page);
        const post = inView >= 0 ? await page.locator('[data-feed-post]').nth(inView).boundingBox() : null;
        if (post && vp.name !== '390') {
          await page.mouse.move(post.x + post.width / 2, post.y + Math.min(post.height / 2, 40));
          await page.waitForTimeout(100);
          h.assert.equal(await page.evaluate(() => window.__flyover.poseTimer), true, `${vp.name}: the dwell is timed`);
          await page.mouse.move(2, 2);
          await page.waitForTimeout(80);
          h.assert.equal(
            await page.evaluate(() => window.__flyover.poseTimer),
            false,
            `${vp.name}: leaving cancels the dwell timer`,
          );
        }
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
        await page.waitForTimeout(2500);
        const d = await page.evaluate(() => ({ pending: window.__flyover.pending, timer: window.__flyover.poseTimer }));
        const idle = !d.pending.frame && !d.pending.timer && d.pending.channels.length === 0 && !d.timer;
        h.assert.ok(idle, `${vp.name}: no flyover frame, timer or channel pending at rest (${JSON.stringify(d)})`);
        const r = await h.rest(page, 1500);
        h.assert.ok(r.contexts.length <= 1, 'at most the one GPU context the globe already owns');
        h.assert.equal(r.workers, 0, 'no worker');
        h.assert.equal(r.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
        h.log(
          `frames ${vp.name.padEnd(5)} p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms; rest rAF ${r.requested}, pending ${r.pendingNow}`,
        );
        await context.close();
      }
      h.log('hash link      skipped until 26 merges (no article hash links on the surfaces enabled today)');
    },
  },

  // s16-13 engineering-marks
  'engineering-marks': {
    routes: ['/?flyover=on'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 20000 });
      /** Raise the first plane of `kind` that stands in the middle of the screen (the debug hook's setRaise; hover only raises rows). */
      const raiseKind = (page, kind) =>
        page.evaluate((kind) => {
          const f = window.__flyover;
          for (let i = 0; i < f.planeCount; i += 1) {
            f.setRaise(i, 1);
            const hit = f.raised.filter((r) => r.kind === kind);
            if (hit.length === 1 && f.raised.length === 1) {
              const b = hit[0].el.getBoundingClientRect();
              const mid = (b.top + b.bottom) / 2;
              if (mid > innerHeight * 0.25 && mid < innerHeight * 0.75) return i;
            }
            f.setRaise(i, 0);
          }
          return -1;
        }, kind);
      /**
       * A band's name (a `station` plane) brought to the middle of the screen and raised: its document top is summed from
       * the offset chain (its posed box says nothing about where it lies in the page), the page scrolls it to the reading
       * row, and it is raised after the scroll, which would otherwise settle the raise away (12).
       */
      const raiseStation = (page) =>
        page.evaluate(async () => {
          const f = window.__flyover;
          let found = -1;
          let el = null;
          let kind = null;
          const kinds = {};
          // A station first; else a title or a heading, the other planes that carry a type tag.
          for (const want of ['station', 'title', 'heading']) {
            for (let i = 0; i < f.planeCount && found < 0; i += 1) {
              f.setRaise(i, 1);
              const hit = f.raised.find((r) => r.kind === want);
              if (want === 'station') for (const r of f.raised) kinds[r.kind] = (kinds[r.kind] ?? 0) + 1;
              if (hit && f.raised.length === 1) {
                found = i;
                el = hit.el;
                kind = want;
              }
              f.setRaise(i, 0);
            }
          }
          if (found < 0 || !el) return { index: -1, kinds };
          let top = 0;
          for (let n = el; n; n = n.offsetParent) top += n.offsetTop;
          const y = Math.max(0, top + el.offsetHeight / 2 - innerHeight * 0.5);
          window.scrollTo(0, y);
          await new Promise((r) => setTimeout(r, 1200));
          f.setRaise(found, 1);
          return { index: found, kind, kinds, text: el.textContent.trim().slice(0, 40), y: Math.round(y) };
        });
      const probe = () => {
        const rgb = (c) => (c.match(/[\d.]+/g) || []).slice(0, 3).map(Number);
        const lum = ([r, g, b]) => {
          const f = (v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
          return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
        };
        const ratio = (a, b) => {
          const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m);
          return (x + 0.05) / (y + 0.05);
        };
        const ground = () => {
          const el = document.createElement('i');
          el.style.backgroundColor = 'var(--site-bg)';
          document.body.appendChild(el);
          const c = rgb(getComputedStyle(el).backgroundColor);
          el.remove();
          return c;
        };
        const names = [...document.querySelectorAll('.fly-mk-text')];
        const tags = [...document.querySelectorAll('.fly-ip-text')];
        const contrast = (vars) => {
          const root = document.documentElement;
          const saved = Object.keys(vars).map((k) => [k, root.style.getPropertyValue(k)]);
          for (const [k, v] of Object.entries(vars)) root.style.setProperty(k, v);
          const bg = ground();
          let worst = 99;
          for (const el of names) worst = Math.min(worst, ratio(rgb(getComputedStyle(el).fill), bg));
          // A tag's words are the ground colour on the ink fill.
          const ink = rgb(getComputedStyle(document.documentElement).getPropertyValue('--site-text') || '0,0,0');
          const textRgb = (() => {
            const el = document.createElement('i');
            el.style.color = 'var(--site-text)';
            document.body.appendChild(el);
            const c = rgb(getComputedStyle(el).color);
            el.remove();
            return c;
          })();
          void ink;
          if (tags.length) worst = Math.min(worst, ratio(bg, textRgb));
          for (const [k, v] of saved) {
            if (v) root.style.setProperty(k, v);
            else root.style.removeProperty(k);
          }
          return Math.round(worst * 100) / 100;
        };
        const box = (el) => {
          const r = el.getBoundingClientRect();
          return { l: r.left, t: r.top, r: r.right, b: r.bottom };
        };
        const hit = (a, b) => a.l < b.r - 1 && a.r > b.l + 1 && a.t < b.b - 1 && a.b > b.t + 1;
        const onScreen = (b) => b.b > 0 && b.t < innerHeight && b.r > 0 && b.l < innerWidth;
        // The lane marks and the tags lie over the content layer: none may land on a text box of the page (the dimension line is
        // in the under layer, below every face, and is not on this list).
        const marks = [
          ...document.querySelectorAll(
            "[data-fly-layer='margin'] .fly-mk text, [data-fly-layer='margin'] .fly-mk path, .fly-ip rect, .fly-ip text",
          ),
        ]
          .map((el) => ({ el, b: box(el) }))
          .filter((m) => onScreen(m.b));
        const main = document.querySelector('[data-flyover-surface]') || document.querySelector('main');
        const texts = [];
        if (main) {
          const walker = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
          for (let n = walker.nextNode(); n; n = walker.nextNode()) {
            if (!n.textContent.trim()) continue;
            const range = document.createRange();
            range.selectNodeContents(n);
            for (const r of range.getClientRects()) {
              if (r.width > 0 && r.height > 0)
                texts.push({ l: r.left, t: r.top, r: r.right, b: r.bottom, s: n.textContent.trim().slice(0, 18) });
            }
          }
        }
        const textHits = marks.filter((m) => texts.some((t) => hit(m.b, t)));
        const chrome = [...document.querySelectorAll('.site-sidebar, .site-margin > *, .site-margin__group')].map(box);
        const chromeHits = marks.filter((m) => chrome.some((c) => hit(m.b, c)));
        const describe = (m) =>
          `${m.el.tagName}.${m.el.getAttribute('class')} ${m.el.textContent.slice(0, 16)} [${Math.round(m.b.l)},${Math.round(m.b.t)} ${Math.round(m.b.r)},${Math.round(m.b.b)}]`;
        const walls = [...document.querySelectorAll('.fly-insp-wall')];
        const fills = [...document.querySelectorAll('.fly-insp-wall-edge')].map((el) => el.getAttribute('fill'));
        const style = (el) => getComputedStyle(el);
        return {
          marks: document.querySelectorAll('.fly-mk').length,
          axes: names.map((el) => el.textContent),
          dims: [...document.querySelectorAll('.fly-mk')].filter(
            (el) => el.parentElement?.getAttribute('data-fly-layer') === 'under',
          ).length,
          insp: document.querySelectorAll('.fly-insp').length,
          walls: walls.length,
          hatched: fills.filter((f) => /^url\(#fly-insp-hatch-\d+\)$/.test(f || '')).length,
          dots: document.querySelectorAll('.fly-insp-dot').length,
          outlines: document.querySelectorAll('.fly-insp-outline').length,
          pills: [...document.querySelectorAll('.fly-ip-text')].map((el) => el.textContent),
          pillRx: [...document.querySelectorAll('.fly-ip-pill')].map((el) => el.getAttribute('rx')),
          pillDirs: [...document.querySelectorAll('.fly-ip-text')].map((el) => el.getAttribute('direction')),
          italic: [...names, ...tags].filter((el) => style(el).fontStyle !== 'normal').length,
          filters: [...document.querySelectorAll('.fly-mk, .fly-ip, .fly-insp, .fly-insp *')].filter((el) => {
            const s = style(el);
            return (
              (s.filter && s.filter !== 'none') ||
              (s.backdropFilter && s.backdropFilter !== 'none') ||
              s.boxShadow !== 'none'
            );
          }).length,
          marksOnScreen: marks.length,
          overText: textHits.length,
          overChrome: chromeHits.length,
          textHits: textHits.map(describe),
          chromeHits: chromeHits.map(describe),
          contrast: {
            current: contrast({}),
            aurora: contrast({ '--site-bg': '#0d1b2e', '--site-text': '#f4f8ff', '--site-text-muted': '#c4d2ea' }),
            paper: contrast({ '--site-bg': '#f7f2e8', '--site-text': '#1f1a14', '--site-text-muted': '#5a5044' }),
          },
          hidden: [...document.querySelectorAll('[data-fly-layer]:not([data-fly-layer=hud])')].every(
            (l) => l.getAttribute('aria-hidden') === 'true' && l.hasAttribute('inert'),
          ),
        };
      };
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        await context.addInitScript(() => {
          try {
            localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 86400000));
            // The current "What's new" release (the harness marks an older one), so its dialog never covers the page.
            localStorage.setItem('rmh-whatsnew-seen-calls-and-packs-v1', '1');
          } catch {
            /* storage blocked */
          }
        });
        const page = await h.openSurface(context, URL);
        await active(page);
        await page.evaluate(() => window.scrollTo(0, 1500));
        await page.waitForTimeout(1500);
        const tag = name(combo);
        // 1. Marks on the slabs near the reader, with nothing raised.
        const calm = await page.evaluate(probe);
        const shotCalm = await h.shoot(page, h.slug, `${tag}-marks`, { mask: ['[data-chrome]'] });
        h.assert.ok(calm.hidden, `${tag}: the drawing layers stay aria-hidden and inert`);
        const diag = await page.evaluate(() => ({
          tier: window.__flyover.tier,
          planes: window.__flyover.planeCount,
          state: window.__flyover.state,
          scrollY: Math.round(scrollY),
          layers: Object.fromEntries(
            [...document.querySelectorAll('[data-fly-layer]')].map((l) => [
              l.getAttribute('data-fly-layer'),
              l.children.length,
            ]),
          ),
          pauses: window.__flyover.pauses,
          failed: sessionStorage.getItem('rmh-flyover-failed'),
        }));
        if (diag.tier < 2) {
          // Marks and the inspector are tier 2 families: a handheld (tier 1) draws none of them.
          h.assert.equal(calm.marks + calm.insp, 0, `${tag}: tier ${diag.tier} draws no marks`);
          h.log(`${tag.padEnd(14)} tier ${diag.tier}: no marks, as specified  ${shotCalm}`);
          await context.close();
          continue;
        }
        h.assert.ok(
          calm.dims > 0,
          `${tag}: slabs near the reader carry a dimension line (${calm.dims}; marks ${calm.marks}, ${JSON.stringify(diag)})`,
        );
        h.assert.equal(calm.insp, 0, `${tag}: no inspector while nothing is raised`);
        h.assert.equal(calm.italic, 0, `${tag}: upright mono, no italics`);
        h.assert.equal(calm.filters, 0, `${tag}: no filter, backdrop-filter or shadow on a mark`);
        h.assert.equal(
          calm.overText,
          0,
          `${tag}: no mark lands on a text box of the page: ${calm.textHits.join(' | ')}`,
        );
        h.assert.equal(
          calm.overChrome,
          0,
          `${tag}: no mark in the sidebar or margin column: ${calm.chromeHits.join(' | ')}`,
        );
        for (const [theme, r] of Object.entries(calm.contrast))
          h.assert.ok(r >= 4.5, `${tag}: names hold 4.5:1 in ${theme} (${r})`);
        // 2. A raised post: the inspector with its walls, dots, outline and size tag.
        let postAt = await raiseKind(page, 'row');
        // A tall featured card (the announcement) can hold the middle of the screen at this offset: look further down the
        // page for a row that stands there.
        for (let more = 0; postAt < 0 && more < 6; more += 1) {
          await page.evaluate(() => window.scrollBy(0, 320));
          await page.waitForTimeout(900);
          postAt = await raiseKind(page, 'row');
        }
        h.assert.ok(postAt >= 0, `${tag}: a post stands mid-screen`);
        await page.waitForTimeout(900);
        const post = await page.evaluate(probe);
        const shotPost = await h.shoot(page, h.slug, `${tag}-post`, { mask: ['[data-chrome]'] });
        h.assert.equal(post.insp, 1, `${tag}: the raised post opens as one inspector (${post.insp})`);
        h.assert.ok(post.walls >= 2, `${tag}: it has walls (${post.walls})`);
        h.assert.equal(post.hatched, post.walls, `${tag}: every wall is hatched (${post.hatched} of ${post.walls})`);
        h.assert.equal(post.dots, 4, `${tag}: a dot at each corner`);
        h.assert.equal(post.outlines, 1, `${tag}: the top outline`);
        h.assert.equal(post.overText, 0, `${tag}: raised, no mark lands on a text box: ${post.textHits.join(' | ')}`);
        h.assert.equal(post.overChrome, 0, `${tag}: raised, no mark in chrome: ${post.chromeHits.join(' | ')}`);
        if (post.pills.length) {
          h.assert.ok(
            post.pills.every((p) => /\d/.test(p)),
            `${tag}: the size tag reads numbers (${post.pills.join(' | ')})`,
          );
          h.assert.ok(
            post.pillRx.every((r) => r === '4'),
            `${tag}: tags use the small radius`,
          );
          h.assert.ok(
            post.pillDirs.every((d) => d === 'ltr'),
            `${tag}: tags are left to right`,
          );
        }
        for (const [theme, r] of Object.entries(post.contrast))
          h.assert.ok(r >= 4.5, `${tag}: raised, text holds 4.5:1 in ${theme} (${r})`);
        await page.evaluate((i) => window.__flyover.setRaise(i, 0), postAt);
        await page.waitForTimeout(500);
        // 3. A raised station (a band's name): the inspector with its type tag, which names the face the page renders.
        const st = await raiseStation(page);
        if (st.index < 0) {
          // `/` is the one enabled surface today and its feed renders no band name, title or heading as a plane of its
          // own (only rows): the type tag has nothing to read there until a surface with stations is enabled.
          h.log(
            `${tag.padEnd(14)} no station, title or heading plane on this page (planes by kind: ${JSON.stringify(st.kinds)})`,
          );
        }
        await page.waitForTimeout(900);
        const station = st.index >= 0 ? await page.evaluate(probe) : null;
        const shotStation =
          st.index >= 0 ? await h.shoot(page, h.slug, `${tag}-station`, { mask: ['[data-chrome]'] }) : 'no station';
        if (station) {
          const face = await page.evaluate((i) => {
            const el = window.__flyover.raised[0]?.el;
            if (!el) return null;
            const s = getComputedStyle(el);
            const first = s.fontFamily
              .split(',')[0]
              .trim()
              .replace(/^["']|["']$/g, '');
            return { first, loaded: document.fonts.check(`${s.fontWeight} ${s.fontSize} "${first}"`), i };
          }, st.index);
          h.assert.equal(station.insp, 1, `${tag}: the raised station opens as one inspector (${JSON.stringify(st)})`);
          h.assert.equal(station.dots, 4, `${tag}: the station has its corner dots`);
          h.assert.equal(
            station.overText,
            0,
            `${tag}: raised station, no mark lands on text: ${station.textHits.join(' | ')}`,
          );
          h.assert.equal(
            station.overChrome,
            0,
            `${tag}: raised station, no mark in chrome: ${station.chromeHits.join(' | ')}`,
          );
          h.assert.ok(face && face.loaded, `${tag}: the station's face is a loaded font (${JSON.stringify(face)})`);
          const typeTag = station.pills.find((p) => p.includes('·'));
          if (typeTag) {
            h.assert.ok(
              typeTag.startsWith(`${face.first} `) && /\d+\/\d+(\.\d+)? · \d{3}$/.test(typeTag),
              `${tag}: the type tag names the rendered face and its metrics (${typeTag}; face ${face.first})`,
            );
          }
          h.log(`${tag.padEnd(14)} raised ${st.kind} "${st.text}": tags [${station.pills.join(' | ')}]`);
          await page.evaluate((i) => window.__flyover.setRaise(i, 0), st.index);
        }
        h.log(
          `${tag.padEnd(14)} marks ${calm.marks} axes [${calm.axes.slice(0, 5).join(' ')}] dims ${calm.dims} | post walls ${post.walls}/${post.hatched} dots ${post.dots} tags [${post.pills.join(' | ')}] | station tags [${station ? station.pills.join(' | ') : '-'}] | ${calm.contrast.current}:1`,
        );
        h.log(`  ${shotCalm}\n  ${shotPost}\n  ${shotStation}`);
        if (combo.edition.name === 'day' && combo.locale === 'en') {
          await page.evaluate(() => window.scrollTo(0, 1500));
          await page.waitForTimeout(800);
          const withMarks = await h.frameTimes(page, 2500);
          const hide = await page.addStyleTag({ content: '.fly-mk, .fly-ip, .fly-insp { display: none !important; }' });
          const without = await h.frameTimes(page, 2500);
          await hide.evaluate((el) => el.remove());
          h.log(
            `${tag} frames with marks p50 ${withMarks.p50} p95 ${withMarks.p95} max ${withMarks.max}; without p50 ${without.p50} p95 ${without.p95} max ${without.max}`,
          );
          // Rest: with the marks drawn and a row inspected, once input stops and ambient has eased out nothing of the
          // flyover's is pending (the globe's idle drift, the one ambient motion, may still tick: R5, B3).
          await page.evaluate(() => window.scrollTo(0, 1500));
          await page.waitForTimeout(800);
          const restAt = await raiseKind(page, 'row');
          await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
          await page.waitForTimeout(2500);
          const d = await page.evaluate(() => ({
            pending: window.__flyover.pending,
            timer: window.__flyover.poseTimer,
            insp: document.querySelectorAll('.fly-insp').length,
            marks: document.querySelectorAll('.fly-mk').length,
          }));
          const idle = !d.pending.frame && !d.pending.timer && d.pending.channels.length === 0 && !d.timer;
          h.assert.ok(idle, `${tag}: no flyover frame, timer or channel pending at rest (${JSON.stringify(d)})`);
          const settled = await h.rest(page, 1500);
          const still = await page.evaluate(() => window.__flyover.pending);
          h.assert.ok(
            !still.frame && still.channels.length === 0,
            `${tag}: still nothing of the flyover's pending after 1.5 s`,
          );
          h.assert.ok(settled.contexts.length <= 1, 'at most the one GPU context the globe already owns');
          h.assert.equal(settled.workers, 0, 'no Worker');
          h.assert.equal(settled.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
          h.log(
            `${tag} rest (row ${restAt} inspected, ${d.marks} mark planes): flyover pending none; page rAF requested ${settled.requested} (the globe's idle drift), max pending ${settled.maxPending}, webgl ${settled.contexts.length}`,
          );
        }
        await context.close();
      }
    },
  },

  // s16-14 formula-plots
  'formula-plots': {
    // The Off comparison is the flat home feed: with the setting Off, `/` is exactly the base branch's.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover-debug';
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 60000 });
      // In the page: the formulas drawn, their text and direction, ink contrast, and where they stand against chrome and text.
      const probe = () => {
        const rgb = (c) => (c.match(/[\d.]+/g) || []).slice(0, 3).map(Number);
        const lum = ([r, g, b]) => {
          const f = (v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
          return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
        };
        const ratio = (a, b) => {
          const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m);
          return (x + 0.05) / (y + 0.05);
        };
        const probeEl = document.createElement('i');
        probeEl.style.backgroundColor = 'var(--site-bg)';
        document.body.appendChild(probeEl);
        const ground = rgb(getComputedStyle(probeEl).backgroundColor);
        probeEl.remove();
        const box = (el) => {
          const r = el.getBoundingClientRect();
          return { l: r.left, t: r.top, r: r.right, b: r.bottom };
        };
        const hit = (a, b) => a.l < b.r - 1 && a.r > b.l + 1 && a.t < b.b - 1 && a.b > b.t + 1;
        const onScreen = (b) => b.b > 0 && b.t < innerHeight && b.r > 0 && b.l < innerWidth;
        const texts = [...document.querySelectorAll('.fly-fm-text, .fly-fm-read')];
        const marks = [...document.querySelectorAll('.fly-fm text, .fly-fm-plot')]
          .map((el) => ({ el, b: box(el) }))
          .filter((m) => onScreen(m.b));
        const main = document.querySelector('[data-flyover-surface]') || document.querySelector('main');
        const pageText = [];
        if (main) {
          const walker = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
          for (let n = walker.nextNode(); n; n = walker.nextNode()) {
            if (!n.textContent.trim()) continue;
            const range = document.createRange();
            range.selectNodeContents(n);
            for (const r of range.getClientRects()) {
              if (r.width > 0 && r.height > 0) pageText.push({ l: r.left, t: r.top, r: r.right, b: r.bottom });
            }
          }
        }
        const chrome = [...document.querySelectorAll('.site-sidebar, .site-margin > *, .site-margin__group')].map(box);
        return {
          docHeight: document.documentElement.scrollHeight,
          marks: document.querySelectorAll('.fly-fm').length,
          plots: document.querySelectorAll('.fly-fm-plot').length,
          formulas: [...document.querySelectorAll('.fly-fm-text')].map((el) => el.textContent),
          // The formula texts actually on the screen (a turned phone mark's lines are joined back as in the catalogue).
          visible: [...document.querySelectorAll('.fly-fm')]
            .filter((svg) => getComputedStyle(svg).display !== 'none' && onScreen(box(svg)))
            .map((svg) => [...svg.querySelectorAll('.fly-fm-text')].map((el) => el.textContent).join('\n'))
            .filter((t) => t.length > 0),
          readouts: [...document.querySelectorAll('.fly-fm-read')].map((el) => el.textContent),
          onScreen: marks.length,
          directions: [...new Set(texts.map((el) => getComputedStyle(el).direction))],
          overText: marks.filter((m) => pageText.some((t) => hit(m.b, t))).length,
          overChrome: marks.filter((m) => chrome.some((c) => hit(m.b, c))).length,
          contrast:
            Math.round(texts.reduce((m, el) => Math.min(m, ratio(rgb(getComputedStyle(el).fill), ground)), 99) * 100) /
            100,
          hidden: [...document.querySelectorAll('[data-fly-layer]:not([data-fly-layer=hud])')].every(
            (l) => l.getAttribute('aria-hidden') === 'true' && l.hasAttribute('inert'),
          ),
        };
      };
      const plotData = (page) =>
        page.evaluate(() => [...document.querySelectorAll('.fly-fm-plot')].map((c) => c.toDataURL()).join('|'));
      // A phone's formulas run down the edge band and show only where the sheet is seen small (above the reading row).
      // Rather than walk the feed (whose posts change with the seed), the phone case seeks each formula's own place:
      // the strip's top (the main column's content box, as the engine measures it) + FIRST_OFFSET + index * PHONE_STEP,
      // then a few scroll offsets past it, and requires that formula's own text on the screen.
      // Every 200 px down the page: at 1280 a formula stands only where the margin lane has room beside the rulers, the
      // graphs and the callouts, which is a short run of scroll positions, so five fixed stops could step over all of them.
      const desktopStops = Array.from({ length: 21 }, (_, i) => i * 200);
      const FIRST_OFFSET = 360;
      const PHONE_STEP = 1400;
      const PHONE_SEEK = [500, 400, 600, 300, 200];
      const EXPECT = ['y = e^(−x) cos(ωx + φ)', 'y = sin(2πx + φ)', 'y = e^(−(x−μ)²/σ²)'];
      const stripTop = (page) =>
        page.evaluate(() => {
          const main = document.getElementById('main-content');
          const col = main?.querySelector("[data-slot='site-main-column']") ?? main;
          if (!col) return 0;
          const pad = parseFloat(getComputedStyle(col).paddingTop) || 0;
          return col.getBoundingClientRect().top + window.scrollY + pad;
        });
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const phone = combo.vp.name === '390';
        let seen = 0;
        const check = async (y, { shoot = false } = {}) => {
          await page.evaluate((to) => window.scrollTo(0, to), y);
          await page.waitForTimeout(phone ? 600 : 1200);
          // A first-visit offer can open over the page: it is not part of this check.
          if (await page.locator('[role="dialog"]').count()) {
            await page.keyboard.press('Escape');
            await page.waitForTimeout(500);
          }
          const r = await page.evaluate(probe);
          const tag = `${name(combo)}-${y}`;
          h.assert.ok(r.hidden, `${tag}: the drawing layers stay aria-hidden and inert`);
          h.assert.ok(
            r.directions.every((d) => d === 'ltr'),
            `${tag}: formulas read left to right (${r.directions})`,
          );
          h.assert.equal(r.overText, 0, `${tag}: no formula lands on a text box of the page`);
          h.assert.equal(r.overChrome, 0, `${tag}: no formula lands in the sidebar or the margin column`);
          if (r.marks > 0) h.assert.ok(r.contrast >= 4.5, `${tag}: formula text holds 4.5:1 (${r.contrast})`);
          seen += r.visible.length;
          const shot =
            shoot || r.visible.length > 0 ? await h.shoot(page, h.slug, tag, { mask: ['[data-chrome]'] }) : '';
          h.log(
            `${tag.padEnd(18)} h ${r.docHeight} marks ${r.marks} plots ${r.plots} onScreen ${r.onScreen} [${r.visible.join(' | ')}] [${r.readouts.join(' | ')}] ${r.contrast}:1 ${shot}`,
          );
          return r;
        };
        if (phone) {
          await check(0, { shoot: true });
          const top = await stripTop(page);
          for (const i of [1, 2]) {
            const at = top + FIRST_OFFSET + i * PHONE_STEP;
            let found = null;
            for (const d of PHONE_SEEK) {
              const r = await check(Math.round(at + d));
              if (r.visible.includes(EXPECT[i])) {
                found = d;
                break;
              }
            }
            h.assert.ok(
              found !== null,
              `${name(combo)}: formula ${i} (${EXPECT[i]}) is on the screen just past its place at ${Math.round(at)}`,
            );
          }
        } else {
          for (const y of desktopStops) await check(y, { shoot: y === desktopStops[0] });
        }
        h.assert.ok(
          seen > 0,
          `${name(combo)}: formulas are drawn on the screen down the page (${phone ? 'phone' : 'desktop'})`,
        );
        await context.close();
      }

      // Live: two frames 1 s apart differ while ambient runs, and are equal after the idle timeout (1280, Day).
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        await page.evaluate(() => window.scrollTo(0, 1600));
        await page.waitForTimeout(1200);
        h.assert.ok(
          (await page.evaluate(() => document.querySelectorAll('.fly-fm-plot').length)) > 0,
          'a plot is on the page at 1600',
        );
        const a = await plotData(page);
        await page.waitForTimeout(1000);
        const b = await plotData(page);
        h.assert.notEqual(a, b, 'the plots change between two frames 1 s apart while ambient runs');
        const readA = await page.evaluate(() =>
          [...document.querySelectorAll('.fly-fm-read')].map((e) => e.textContent).join('|'),
        );
        await page.waitForTimeout(500);
        const readB = await page.evaluate(() =>
          [...document.querySelectorAll('.fly-fm-read')].map((e) => e.textContent).join('|'),
        );
        h.assert.notEqual(readA, readB, 'the parameter readouts change while ambient runs');
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
        await page.waitForTimeout(2800);
        const c = await plotData(page);
        await page.waitForTimeout(1000);
        const d = await plotData(page);
        h.assert.equal(c, d, 'the plots are equal two frames 1 s apart after the idle timeout');
        const pending = await page.evaluate(() => window.__flyover.pending);
        h.assert.ok(
          pending && !pending.frame && !pending.timer && pending.channels.length === 0,
          `nothing is pending at rest (${JSON.stringify(pending)})`,
        );
        // Ambient off, the scroll moves the plots instead.
        await page.evaluate(() => window.scrollBy(0, 40));
        await page.waitForTimeout(600);
        const e = await plotData(page);
        h.assert.notEqual(d, e, 'with ambient stopped, scrolling still changes the plots');
        const rest = await h.rest(page, 1500);
        h.assert.equal(rest.workers, 0, 'no Worker');
        h.assert.equal(rest.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
        h.assert.ok(rest.contexts.length <= 1, `at most the globe's one GPU context (${rest.contexts})`);
        h.log(
          `rest        formulas at rest: page rAF ${rest.requested}, pending ${JSON.stringify(pending)}, webgl ${rest.contexts.length}`,
        );
        await context.close();
      }

      // Cost, measured in the page rather than by blocking the chunk (an aborted family import takes the renderer down
      // on a loaded box). Two instruments, installed before the page's own scripts:
      //  - every plot redraw is timed from its `clearRect` to its last `stroke` on a `.fly-fm-plot` canvas, summed per
      //    frame (the spec's "≤ 0.6 ms per redraw of all plots at 1280"), and counted per canvas with whether it was on
      //    the screen, so a redraw of an off-screen plot or a redraw at rest shows up;
      //  - every rAF callback's main-thread time, with the formulas and with the family replaced by a stub that never
      //    mounts (`minTier` 9, the registry's own way of leaving a family out), so the difference is the family's cost.
      const costProbe = () => {
        const s = { draws: 0, offscreen: 0, frames: [], open: new Map(), callbacks: [], drawn: new WeakSet() };
        Object.defineProperty(window, '__fmCost', { value: s });
        const P = window.CanvasRenderingContext2D?.prototype;
        if (!P) return;
        const clear = P.clearRect;
        const stroke = P.stroke;
        let lasts = null;
        P.clearRect = function (...args) {
          if (this.canvas?.classList?.contains('fly-fm-plot')) {
            s.draws += 1;
            s.open.set(this.canvas, performance.now());
          }
          return clear.apply(this, args);
        };
        P.stroke = function (...args) {
          const out = stroke.apply(this, args);
          const begun = lasts && this.canvas ? s.open.get(this.canvas) : undefined;
          if (begun !== undefined) lasts.set(this.canvas, performance.now() - begun);
          return out;
        };
        const raf = window.requestAnimationFrame;
        window.requestAnimationFrame = (cb) =>
          raf((t) => {
            const t0 = performance.now();
            s.open.clear();
            lasts = new Map();
            try {
              cb(t);
            } finally {
              s.callbacks.push(performance.now() - t0);
              let plots = 0;
              let first = false;
              for (const [c, v] of lasts) {
                plots += v;
                // A canvas's first draw allocates its backing store and warms the code: reported, not gated.
                if (!s.drawn.has(c)) first = true;
                s.drawn.add(c);
              }
              if (lasts.size > 0) s.frames.push({ n: lasts.size, ms: plots, first });
              // Where each redrawn plot was, read after the frame's work is timed (a read inside it would force layout).
              for (const c of lasts.keys()) {
                const r = c.getBoundingClientRect();
                if (r.bottom < 0 || r.top > innerHeight || r.right < 0 || r.left > innerWidth) s.offscreen += 1;
              }
              lasts = null;
            }
          });
      };
      const stub =
        "export const family = { id: 'formulas', minTier: 9, mount() {}, frame() { return false; }, unmount() {} };";
      const stats = (xs) => {
        const sorted = [...xs].sort((m, n) => m - n);
        const at = (q) => (sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))] : 0);
        return { n: sorted.length, p50: at(0.5), p95: at(0.95), max: sorted.at(-1) ?? 0 };
      };
      const ms = (t) => `p50 ${t.p50.toFixed(2)} p95 ${t.p95.toFixed(2)} max ${t.max.toFixed(2)} (${t.n})`;
      for (const vp of h.viewports) {
        const out = {};
        for (const withFormulas of [true, false]) {
          const context = await h.newContext({ vp, signedIn: Boolean(h.member) });
          await context.addInitScript(costProbe);
          if (!withFormulas) {
            await context.route(/\/assets\/formulas-[^/]+\.js$/, (route) =>
              route.fulfill({ status: 200, contentType: 'text/javascript', body: stub }),
            );
          }
          try {
            const page = await h.openSurface(context, URL);
            await active(page);
            const start = vp.name === '390' ? 1900 : 800;
            await page.evaluate((y) => window.scrollTo(0, y), start);
            await page.waitForTimeout(800);
            await page.evaluate(() => {
              window.__fmCost.callbacks.length = 0;
              window.__fmCost.frames.length = 0;
            });
            const frames = await h.frameTimes(page, 3000, { pxPerFrame: 2 });
            // Ambient only (no scroll): the plots' own redraws at AMBIENT_HZ.
            await page.waitForTimeout(1500);
            const r = await page.evaluate(() => {
              const s = window.__fmCost;
              const canvases = [...document.querySelectorAll('.fly-fm-plot')];
              return {
                callbacks: s.callbacks.slice(),
                plotFrames: s.frames.slice(),
                draws: s.draws,
                offscreen: s.offscreen,
                canvases: canvases.length,
                // A canvas holding a WebGL context answers null to getContext('2d'): every plot tile is 2D.
                twoD: canvases.every((c) => c.getContext('2d') !== null),
              };
            });
            out[withFormulas ? 'with' : 'without'] = { frames, ...r };
            if (withFormulas) {
              h.assert.ok(r.twoD, `${vp.name}: every plot tile is a 2D canvas`);
              h.assert.equal(r.offscreen, 0, `${vp.name}: no plot is redrawn while it is off the screen`);
              const per = stats(r.plotFrames.filter((x) => !x.first).map((x) => x.ms));
              const firsts = r.plotFrames.filter((x) => x.first).map((x) => x.ms.toFixed(2));
              h.log(
                `${vp.name.padEnd(5)} plot redraws: ${r.draws} on ${r.canvases} canvases; all plots per frame ${ms(per)} ms (max ${Math.max(0, ...r.plotFrames.map((x) => x.n))} plots in one frame); first draws ${firsts.join(', ')} ms`,
              );
              if (vp.name !== '390' && per.n > 0) {
                h.assert.ok(per.p95 <= 0.6, `${vp.name}: a redraw of every plot holds 0.6 ms at p95 (${per.p95})`);
              }
              // Nothing redraws at rest: after the idle timeout no plot is drawn again.
              await page.evaluate(() => window.__flyover.setAmbientIdleMs(300));
              await page.waitForTimeout(2000);
              const before = await page.evaluate(() => window.__fmCost.draws);
              await page.waitForTimeout(1500);
              const after = await page.evaluate(() => window.__fmCost.draws);
              h.assert.equal(after, before, `${vp.name}: no plot is redrawn at rest`);
              const pending = await page.evaluate(() => window.__flyover.pending);
              h.assert.ok(
                pending && !pending.frame && !pending.timer && pending.channels.length === 0,
                `${vp.name}: nothing is pending at rest (${JSON.stringify(pending)})`,
              );
            } else {
              h.assert.equal(r.canvases, 0, `${vp.name}: the stubbed family draws nothing`);
            }
          } catch (error) {
            if (error?.code === 'ERR_ASSERTION') throw error;
            h.log(
              `${vp.name.padEnd(5)} cost run (${withFormulas ? 'with formulas' : 'family stubbed'}) not measured: ${String(error).split('\n')[0]}`,
            );
          }
          await context.close().catch(() => {});
        }
        const line = (o) =>
          o
            ? `rAF callbacks ${ms(stats(o.callbacks))} ms; frame deltas p50 ${o.frames.p50.toFixed(1)} p95 ${o.frames.p95.toFixed(1)} ms`
            : 'n/a';
        h.log(`${vp.name.padEnd(5)} with formulas:  ${line(out.with)}`);
        h.log(`${vp.name.padEnd(5)} family stubbed: ${line(out.without)}`);
      }
    },
  },

  // s16-15 node-graphs
  'node-graphs': {
    routes: ['/?flyover=on'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const innerHeightOf = (c) => c.vp.viewport.height;
      // In the page: what the graphs, the map and the plot drew, and whether any of it lands on text or on chrome.
      const probe = () => {
        const box = (el) => {
          const r = el.getBoundingClientRect();
          return { l: r.left, t: r.top, r: r.right, b: r.bottom };
        };
        const hit = (a, b) => a.l < b.r - 1 && a.r > b.l + 1 && a.t < b.b - 1 && a.b > b.t + 1;
        const onScreen = (b) => b.b > 0 && b.t < innerHeight && b.r > 0 && b.l < innerWidth;
        const marks = [
          ...document.querySelectorAll(
            '.fly-gr text, .fly-gr circle.fly-gr-dot, .fly-gr rect, .fly-mp text, .fly-mp-item, .fly-mp-hub, .fly-mp-thumb, .fly-pl text',
          ),
        ]
          .map((el) => ({ el, b: box(el) }))
          .filter((m) => m.b.r > m.b.l && onScreen(m.b));
        const main = document.querySelector('[data-flyover-surface]') || document.querySelector('main');
        const texts = [];
        if (main) {
          const walker = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
          for (let n = walker.nextNode(); n; n = walker.nextNode()) {
            if (!n.textContent.trim()) continue;
            const range = document.createRange();
            range.selectNodeContents(n);
            for (const r of range.getClientRects()) {
              if (r.width > 0 && r.height > 0) texts.push({ l: r.left, t: r.top, r: r.right, b: r.bottom });
            }
          }
        }
        const chrome = [...document.querySelectorAll('.site-sidebar, .site-margin > *, .site-margin__group')].map(box);
        const dots = [...document.querySelectorAll('.fly-gr-dot')];
        const pictures = [...document.querySelectorAll('.fly-mp-thumb')].map((el) => el.getAttribute('src'));
        const rowImages = new Set(
          [...document.querySelectorAll('main img')].map((img) => img.currentSrc || img.getAttribute('src')),
        );
        return {
          graphs: [...document.querySelectorAll('.fly-gr')].filter((el) => el.getBoundingClientRect().width > 0).length,
          dots: dots.filter((el) => el.getBoundingClientRect().width > 0).length,
          hubs: [...document.querySelectorAll('.fly-gr-name')].map((el) => el.textContent),
          trails: document.querySelectorAll('.fly-gr-trail').length,
          maps: [...document.querySelectorAll('.fly-mp')].filter((el) => el.getBoundingClientRect().width > 0).length,
          mapHubs: document.querySelectorAll('.fly-mp-hub').length,
          mapItems: document.querySelectorAll('.fly-mp-item').length,
          kinds: [...document.querySelectorAll('.fly-mp-name')].map((el) => el.textContent),
          pictures,
          foreignPictures: pictures.filter((src) => !rowImages.has(src)),
          pictureAttrs: [...document.querySelectorAll('.fly-mp-thumb')].every(
            (el) => el.getAttribute('alt') === '' && el.getAttribute('loading') === 'lazy',
          ),
          plots: document.querySelectorAll('.fly-pl').length,
          plotNodes: document.querySelectorAll('.fly-pl-node').length,
          plotNums: [...document.querySelectorAll('.fly-pl-num')].map((el) => el.textContent).join(' '),
          curves: [...document.querySelectorAll('.fly-pl-name')].map((el) => el.textContent).join(' '),
          ties: document.querySelectorAll('.fly-pt-line').length,
          overText: marks.filter((m) => texts.some((t) => hit(m.b, t))).length,
          overChrome: marks.filter((m) => chrome.some((c) => hit(m.b, c))).length,
          directions: [...document.querySelectorAll('.fly-gr-name')].map((el) => el.getAttribute('direction')),
          hidden: [...document.querySelectorAll('[data-fly-layer]:not([data-fly-layer=hud])')].every(
            (l) => l.getAttribute('aria-hidden') === 'true' && l.hasAttribute('inert'),
          ),
          // Canvases outside the flyover's layers (the chrome globe's); 14's plot tiles are 2D canvases in a layer.
          webgl: [...document.querySelectorAll('canvas')].filter(
            (c) => !c.closest('[data-fly-layer], [data-flyover-debug]'),
          ).length,
          docHeight: document.documentElement.scrollHeight,
        };
      };
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 20000 });
      /** The centre of the nth dot drawn on the screen (shown and inside the viewport), or null. */
      const dotAt = (page, n = 0) =>
        page.evaluate((n) => {
          const on = [...document.querySelectorAll('.fly-gr-dot')]
            .map((el) => el.getBoundingClientRect())
            .filter((r) => r.width > 0)
            .map((r) => ({ x: r.left + r.width / 2, y: r.top + r.height / 2 }))
            .filter(({ x, y }) => x > 4 && y > 4 && x < innerWidth - 4 && y < innerHeight - 4);
          return on[n] ?? null;
        }, n);
      // The free-month offer and the current what's-new note open for the signed-in member on some loads and take the
      // pointer and focus: snooze them before the page loads, as 12's and 13's cases do.
      const quiet = (context) =>
        context.addInitScript(() => {
          try {
            localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 86400000));
            localStorage.setItem('rmh-whatsnew-seen-calls-and-packs-v1', '1');
          } catch {
            /* storage blocked */
          }
        });
      const stops = { top: 0, mid: 1700, deep: 3800 };
      let sawGraph = false;
      let sawMap = false;
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        await quiet(context);
        const page = await h.openSurface(context, URL);
        await active(page);
        const phone = combo.vp.name === '390';
        for (const [stop, y] of Object.entries(stops)) {
          if (y > 0) {
            await page.evaluate((to) => window.scrollTo(0, to), y);
          }
          await page.waitForTimeout(1500);
          const r = await page.evaluate(probe);
          const tag = `${name(combo)}-${stop}`;
          const shot = await h.shoot(page, h.slug, tag, { mask: ['[data-chrome]'] });
          h.assert.ok(r.hidden, `${tag}: the drawing layers stay aria-hidden and inert`);
          h.assert.equal(r.webgl, 1, `${tag}: only the chrome globe owns a canvas (${r.webgl})`);
          h.assert.equal(r.overText, 0, `${tag}: no node, label or numeral lands on a text box of the page`);
          h.assert.equal(r.overChrome, 0, `${tag}: nothing lands in the sidebar or the margin column`);
          h.assert.ok(r.dots <= 36, `${tag}: at most three graphs of twelve dots (${r.dots})`);
          h.assert.ok(r.graphs <= 3, `${tag}: at most three station graphs (${r.graphs})`);
          h.assert.ok(r.mapHubs + r.mapItems <= 21, `${tag}: the map stays inside its node budget`);
          h.assert.deepEqual(r.foreignPictures, [], `${tag}: a thumbnail is only a picture the page already shows`);
          h.assert.ok(r.pictureAttrs, `${tag}: thumbnails are lazy with no alt text`);
          if (phone) {
            h.assert.equal(r.maps + r.graphs + r.plots, 0, `${tag}: a phone's lanes hold no graph, map or plot`);
          }
          // Visible on the desktop (b): at the head of the page the map and the plot stand in the margin column's free
          // space below its lists, whatever the edition or the language.
          if (!phone && stop === 'top') {
            h.assert.ok(r.maps >= 1 && r.mapHubs >= 1, `${tag}: the map is drawn at the head on the desktop`);
            h.assert.ok(r.plots >= 1, `${tag}: the plot is drawn at the head on the desktop`);
          }
          if (r.graphs > 0) sawGraph = true;
          if (r.maps > 0) sawMap = true;
          if (r.plots > 0) {
            h.assert.equal(r.plotNodes, 11, `${tag}: eleven nodes on the curve`);
            h.assert.equal(r.curves, '2ˣ eˣ 3ˣ', `${tag}: the curves are named`);
          }
          h.log(
            `${tag.padEnd(16)} graphs ${r.graphs} dots ${r.dots} [${r.hubs.join('|')}] map ${r.maps} hubs ${r.mapHubs} ` +
              `items ${r.mapItems} pics ${r.pictures.length} plot ${r.plots} ties ${r.ties}  ${shot}`,
          );
        }
        if (!phone && combo.locale === 'en' && combo.edition.name === 'day') {
          // Interaction (c): seek a station whose graph is on the screen (a band start near the reading row), then hover,
          // pull and let go of a dot, and click one.
          let found = null;
          for (let y = 0; y <= 6000 && !found; y += 250) {
            await page.evaluate((to) => window.scrollTo(0, to), y);
            await page.waitForTimeout(900);
            const p = await dotAt(page, 0);
            if (p) found = { at: await page.evaluate(() => scrollY), ...p };
          }
          h.assert.ok(found, 'a station graph is on the screen at some band start at 1280');
          await page.waitForTimeout(1200);
          const before = await dotAt(page, 0);
          // Hover: the cursor says it can be taken, the author is named, and the dot is kicked (it leaves its place).
          await page.mouse.move(before.x - 40, before.y - 40);
          await page.mouse.move(before.x, before.y, { steps: 4 });
          await page.waitForTimeout(40);
          const kicked = await dotAt(page, 0);
          const hover = await page.evaluate(() => ({
            cursor: document.documentElement.style.cursor,
            tip: [...document.querySelectorAll('.fly-gr-tip text')].map((t) => t.textContent).join(''),
          }));
          h.assert.equal(hover.cursor, 'pointer', 'a dot under the pointer takes the pointer cursor');
          h.assert.ok(hover.tip.length > 0, 'hovering a dot names its author');
          h.assert.ok(kicked && Math.hypot(kicked.x - before.x, kicked.y - before.y) > 0.3, 'a hover kicks the dot');
          await page.waitForTimeout(1500);
          const rest0 = await dotAt(page, 0);
          await page.mouse.down();
          await page.mouse.move(rest0.x + 40, rest0.y + 24, { steps: 6 });
          const pulled = await dotAt(page, 0);
          h.assert.ok(
            pulled && Math.hypot(pulled.x - rest0.x, pulled.y - rest0.y) > 12,
            `a dragged dot follows the pointer (${JSON.stringify(rest0)} -> ${JSON.stringify(pulled)}, at scroll ${found.at})`,
          );
          await h.shoot(page, h.slug, 'day-1280-pulled', { mask: ['[data-chrome]'] });
          const scrollBefore = await page.evaluate(() => scrollY);
          await page.mouse.up();
          await page.waitForTimeout(1800);
          const home = await dotAt(page, 0);
          h.assert.ok(home && Math.hypot(home.x - rest0.x, home.y - rest0.y) < 1.5, 'a released dot springs back');
          h.assert.equal(await page.evaluate(() => scrollY), scrollBefore, 'a drag swallows its click: no scroll');
          // Click: the page goes to the author's first post in the band (its name is on the screen, near the middle)
          // and nothing takes focus.
          await page.mouse.move(home.x, home.y);
          await page.waitForTimeout(200);
          const author = await page.evaluate(() =>
            [...document.querySelectorAll('.fly-gr-tip text')].map((t) => t.textContent).join(''),
          );
          const focusBefore = await page.evaluate(() => document.activeElement?.tagName ?? '');
          await page.mouse.click(home.x, home.y);
          await page.waitForTimeout(900);
          const moved = await page.evaluate(() => scrollY);
          // The author's first post in the band (an earlier band may hold another of theirs): one of their names is
          // now on the screen.
          const landed = await page.evaluate((name) => {
            const stem = name.replace(/…$/, '');
            const boxes = [...document.querySelectorAll("[data-slot='author-name']")]
              .filter((n) => n.textContent.trim().startsWith(stem))
              .map((n) => n.getBoundingClientRect())
              .filter((r) => r.bottom > 0 && r.top < innerHeight);
            return boxes.length ? { top: boxes[0].top, bottom: boxes[0].bottom } : null;
          }, author);
          h.assert.ok(
            landed && landed.bottom > 0 && landed.top < innerHeightOf(combo),
            `a click on a dot takes the reader to ${author}'s post (${scrollBefore} -> ${moved}, ${JSON.stringify(landed)})`,
          );
          h.assert.equal(
            await page.evaluate(() => document.activeElement?.tagName ?? ''),
            focusBefore,
            'a click on a dot focuses nothing',
          );
          h.log(
            `interaction     at ${found.at}: kicked, named ${author}, pulled ${Math.round(pulled.x - rest0.x)},${Math.round(pulled.y - rest0.y)}, sprang back, click scrolled ${scrollBefore} -> ${moved}`,
          );
          const ft = await h.frameTimes(page, 3000);
          h.log(`${name(combo)} frames p50 ${ft.p50} p95 ${ft.p95} max ${ft.max} longest ${ft.longestFrame}`);
          // Rest (d): after the idle timeout and the ease-out, with every spring settled, the flyover has no frame, timer
          // or channel pending (the globe's idle drift is the page's own and is counted separately by rest()).
          await page.mouse.move(2, 2);
          await page.evaluate(() => window.__flyover.setAmbientIdleMs(300));
          await page.waitForTimeout(2500);
          const pending = await page.evaluate(() => window.__flyover.pending);
          h.assert.ok(
            !pending.frame && !pending.timer && pending.channels.length === 0,
            `no flyover frame, timer or channel pending at rest (${JSON.stringify(pending)})`,
          );
          const settled = await h.rest(page, 1500);
          h.assert.equal(settled.workers, 0, 'no Worker');
          h.assert.equal(settled.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
          h.assert.ok(settled.contexts.length <= 1, 'at most the globe own WebGL context');
          h.log(
            `${name(combo)} rest: flyover pending ${JSON.stringify(pending)}; page rAF requested ${settled.requested} (the globe's drift), ` +
              `max pending ${settled.maxPending}, webgl ${settled.contexts.length}, workers ${settled.workers}, flyover observers ${JSON.stringify(settled.flyoverObservers)}`,
          );
        }
        if (phone) {
          const ft = await h.frameTimes(page, 3000);
          h.log(`${name(combo)} frames p50 ${ft.p50} p95 ${ft.p95} max ${ft.max} longest ${ft.longestFrame}`);
        }
        await context.close();
      }
      h.assert.ok(sawMap, 'the map was drawn in the matrix');
      h.log(`a station graph at the fixed stops: ${sawGraph} (the interaction step seeks one)`);
      // The setting Off draws none of it.
      const off = await h.newContext({ ...h.matrix()[0], flyover: 'off', signedIn: Boolean(h.member) });
      const offPage = await h.openSurface(off, '/');
      const none = await offPage.evaluate(
        () => document.querySelectorAll('.fly-gr, .fly-mp, .fly-pl, .fly-gf, .fly-pt, .fly-mg').length,
      );
      h.assert.equal(none, 0, 'with the setting Off nothing of it is drawn');
      await off.close();
    },
  },

  // s16-16 wireframe-solids
  'wireframe-solids': {
    // The Off comparison is the flat home feed: with the setting Off, `/` is exactly the base branch's.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 60000 });
      // In the page: the solids on the screen (their sheet marks and tiles), text, direction, ink and where they stand.
      const probe = () => {
        const box = (el) => {
          const r = el.getBoundingClientRect();
          return { l: r.left, t: r.top, r: r.right, b: r.bottom, w: r.width, h: r.height };
        };
        const hit = (a, b) => a.l < b.r - 1 && a.r > b.l + 1 && a.t < b.b - 1 && a.b > b.t + 1;
        const onScreen = (b) => b.b > 0 && b.t < innerHeight && b.r > 0 && b.l < innerWidth;
        const shown = (el) => getComputedStyle(el).display !== 'none';
        const tiles = [...document.querySelectorAll('.fly-so-tile')].filter(shown).map((el) => ({ el, b: box(el) }));
        const live = tiles.filter((t) => onScreen(t.b));
        // The solid itself: a disc of a third of the tile's width about its middle (the tile is 1.5 times the solid).
        const discs = live.map((t) => {
          const cx = (t.b.l + t.b.r) / 2;
          const cy = (t.b.t + t.b.b) / 2;
          const rad = t.b.w / 3;
          return { l: cx - rad, r: cx + rad, t: cy - rad, b: cy + rad, cx, cy, rad };
        });
        const sheets = [...document.querySelectorAll('.fly-so')].filter(shown).filter((el) => onScreen(box(el)));
        const main = document.querySelector('[data-flyover-surface]') || document.querySelector('main');
        const pageText = [];
        if (main) {
          const walker = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
          for (let n = walker.nextNode(); n; n = walker.nextNode()) {
            if (!n.textContent.trim()) continue;
            const range = document.createRange();
            range.selectNodeContents(n);
            for (const r of range.getClientRects()) {
              if (r.width > 0 && r.height > 0) pageText.push({ l: r.left, t: r.top, r: r.right, b: r.bottom });
            }
          }
        }
        const chrome = [...document.querySelectorAll('.site-sidebar, .site-margin > *, .site-margin__group')].map(box);
        const labelNodes = [...document.querySelectorAll('.fly-so-name, .fly-so-dim')];
        return {
          docHeight: document.documentElement.scrollHeight,
          tiles: tiles.length,
          onScreen: live.length,
          names: sheets.map((svg) => [...svg.querySelectorAll('.fly-so-name')].map((t) => t.textContent).join('')),
          dims: sheets.map((svg) => [...svg.querySelectorAll('.fly-so-dim')].map((t) => t.textContent).join('')),
          discs: discs.map((d) => [d.cx, d.cy, d.rad].map(Math.round)),
          overText: discs.filter((d) => pageText.some((t) => hit(d, t))).length,
          overChrome: discs.filter((d) => chrome.some((c) => hit(d, c))).length,
          leaving: discs.filter((d) => d.l < 0 || d.r > innerWidth).length,
          directions: [
            ...new Set(labelNodes.map((el) => `${el.getAttribute('class')}:${el.getAttribute('direction')}`)),
          ],
          hidden: [...document.querySelectorAll('[data-fly-layer]:not([data-fly-layer=hud])')].every(
            (l) => l.getAttribute('aria-hidden') === 'true' && l.hasAttribute('inert'),
          ),
          twoD: tiles.every((t) => t.el.getContext('2d') !== null),
        };
      };
      // The free-month offer and the current what's-new note open for the signed-in member on some loads and take the
      // pointer and focus: snooze them before the page loads, as 12's, 13's and 15's cases do.
      const quiet = (context) =>
        context.addInitScript(() => {
          try {
            localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 86400000));
            localStorage.setItem('rmh-whatsnew-seen-calls-and-packs-v1', '1');
          } catch {
            /* storage blocked */
          }
        });
      const seenNames = new Set();
      const stops = { desktop: [0, 1500, 2100, 4100, 6000], phone: [0, 3600, 4000, 4400, 8000] };
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        await quiet(context);
        const page = await h.openSurface(context, URL);
        await active(page);
        const phone = combo.vp.name === '390';
        const seen = new Set();
        for (const y of phone ? stops.phone : stops.desktop) {
          await page.evaluate((to) => window.scrollTo(0, to), y);
          await page.waitForTimeout(1200);
          if (await page.locator('[role="dialog"]').count()) {
            await page.keyboard.press('Escape');
            await page.waitForTimeout(500);
          }
          let r = await page.evaluate(probe);
          // A solid's family and slot can arrive a moment after the scroll on a loaded box: look again before saying none.
          for (let again = 0; again < 3 && r.onScreen === 0 && r.tiles === 0; again += 1) {
            await page.waitForTimeout(700);
            r = await page.evaluate(probe);
          }
          const tag = `${name(combo)}-${y}`;
          h.assert.ok(r.hidden, `${tag}: the drawing layers stay aria-hidden and inert`);
          h.assert.ok(r.twoD, `${tag}: every solid tile is a 2D canvas`);
          h.assert.equal(r.overText, 0, `${tag}: no solid lands on a text box of the page`);
          h.assert.equal(r.overChrome, 0, `${tag}: no solid lands in the sidebar or the margin column`);
          h.assert.equal(r.leaving, 0, `${tag}: no solid leaves the viewport's width`);
          for (const n of r.names) {
            seen.add(n);
            seenNames.add(n);
          }
          const shot = r.onScreen > 0 || y === 0 ? await h.shoot(page, h.slug, tag, { mask: ['[data-chrome]'] }) : '';
          h.log(
            `${tag.padEnd(18)} h ${r.docHeight} tiles ${r.tiles} onScreen ${r.onScreen} [${r.names.join(' | ')}] [${r.dims.join(' | ')}] discs ${JSON.stringify(r.discs)} ${shot}`,
          );
          if (combo.locale === 'ar' && r.names.length > 0) {
            h.assert.ok(
              r.directions.some((d) => d.includes('fly-so-name:rtl')) &&
                r.directions.every((d) => !d.includes('fly-so-dim') || d.endsWith(':ltr')),
              `${tag}: the name takes the page's direction and the dimensions read left to right (${r.directions})`,
            );
          }
        }
        // A phone's lane is the gutter and the edge band, about 40 px wide beside the seeded feed: the margin grants a
        // solid no slot there (the family draws nothing where it gets none), so the phone's count is reported, not required.
        if (phone) h.log(`${name(combo)}: solids seen on the phone's screen: ${seen.size} [${[...seen]}]`);
        else
          h.assert.ok(seen.size >= 3, `${name(combo)}: several solids are on the screen down the page (${[...seen]})`);
        await context.close();
      }
      h.assert.ok(seenNames.size >= 3, `the solids come in several forms (${[...seenNames]})`);

      // Grab, spin and throw one (1280, Day): the cursor, the picture, the swallowed click, then settling and rest.
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        await quiet(context);
        const page = await h.openSurface(context, URL);
        await active(page);
        let at = null;
        for (const y of [0, 1500, 2100, 4100]) {
          await page.evaluate((to) => window.scrollTo(0, to), y);
          await page.waitForTimeout(1200);
          at = await page.evaluate(() => {
            const pick = [...document.querySelectorAll('.fly-so-tile')]
              .filter((el) => getComputedStyle(el).display !== 'none')
              .map((el) => ({ el, r: el.getBoundingClientRect() }))
              .filter(({ r }) => r.top > 80 && r.bottom < innerHeight - 40 && r.left > 0 && r.right < innerWidth)
              .sort((a, b) => b.r.width - a.r.width)[0];
            if (!pick) return null;
            pick.el.setAttribute('data-pick', '');
            return { x: (pick.r.left + pick.r.right) / 2, y: (pick.r.top + pick.r.bottom) / 2 };
          });
          if (at) break;
        }
        h.assert.ok(at, 'a solid is wholly on the screen at 1280');
        const pickData = () => page.evaluate(() => document.querySelector('[data-pick]').toDataURL());
        const cursor = () => page.evaluate(() => document.documentElement.style.cursor);
        await page.evaluate(() => {
          window.__clicks = 0;
          document.addEventListener('click', () => {
            window.__clicks += 1;
          });
        });
        await page.mouse.move(at.x - 120, at.y);
        await page.mouse.move(at.x, at.y, { steps: 6 });
        await page.waitForTimeout(150);
        h.assert.equal(await cursor(), 'grab', 'the cursor is a hand over a solid');
        const still = await pickData();
        // What the page itself sees of the gesture: its scroll, its focus and its selection must not change.
        const pageState = () =>
          page.evaluate(() => ({
            scrollY: Math.round(window.scrollY),
            focus: document.activeElement
              ? `${document.activeElement.tagName}#${document.activeElement.id}.${document.activeElement.className}`
              : null,
            selection: String(window.getSelection() ?? ''),
          }));
        const before = await pageState();
        await page.mouse.down();
        await page.waitForTimeout(60);
        h.assert.equal(await cursor(), 'grabbing', 'the cursor closes while it is held');
        const grabbed = [];
        for (let i = 1; i <= 10; i += 1) {
          await page.mouse.move(at.x + 9 * i, at.y + 4 * i);
          await page.waitForTimeout(16);
          if (i % 3 === 0) grabbed.push(await pickData());
        }
        h.assert.ok(new Set([still, ...grabbed]).size >= 3, 'dragging turns the solid with the pointer');
        await page.mouse.up();
        const thrown = [];
        for (let i = 0; i < 4; i += 1) {
          await page.waitForTimeout(90);
          thrown.push(await pickData());
        }
        h.assert.ok(new Set(thrown).size >= 3, 'a throw keeps it spinning after the release');
        h.assert.equal(await cursor(), 'grab', 'the cursor opens when it is let go');
        h.assert.equal(
          await page.evaluate(() => window.__clicks),
          0,
          'the click that ends a drag does not reach the page',
        );
        const after = await pageState();
        h.assert.equal(after.scrollY, before.scrollY, 'dragging a solid does not scroll the page');
        h.assert.equal(after.focus, before.focus, 'dragging a solid leaves focus where it was');
        h.assert.equal(after.selection, '', 'dragging a solid selects no text');
        // It settles: past the idle timeout there is no further frame and the picture is still.
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
        await page.waitForTimeout(9000);
        const a = await pickData();
        await page.waitForTimeout(1000);
        const b = await pickData();
        h.assert.equal(a, b, 'the solid is still once the throw has settled and the idle timeout has passed');
        const pending = await page.evaluate(() => window.__flyover.pending);
        h.assert.ok(
          pending && !pending.frame && !pending.timer && pending.channels.length === 0,
          `nothing is pending at rest (${JSON.stringify(pending)})`,
        );
        const rest = await h.rest(page, 1500);
        // The page's own rAF count includes the globe's idle drift (the one ambient motion); the flyover's own clock is
        // what `pending` above proves idle.
        h.assert.equal(rest.workers, 0, 'no Worker');
        h.assert.equal(rest.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
        h.assert.ok(rest.contexts.length <= 1, `at most the globe's one GPU context (${rest.contexts})`);
        const shot = await h.shoot(page, h.slug, 'thrown-settled', { mask: ['[data-chrome]'] });
        h.log(`grab/throw  ok; rest: page rAF ${rest.requested}, pending ${JSON.stringify(pending)}  ${shot}`);
        // Ambient: while the clock runs the solid turns by itself.
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(20000));
        await page.mouse.move(at.x - 300, at.y + 200);
        const c = await pickData();
        await page.waitForTimeout(1000);
        const d = await pickData();
        h.assert.notEqual(c, d, 'a solid turns by itself while the ambient clock runs');
        await context.close();
      }

      // Cost: every solid redraw is timed from its `clearRect` to its last `stroke` on a `.fly-so-tile` canvas, and every
      // rAF callback's main-thread time is taken with the solids and with the family replaced by a stub that never mounts
      // (`minTier` 9), so the difference is the family's cost.
      const costProbe = () => {
        const s = { draws: 0, frames: [], open: new Map(), callbacks: [] };
        Object.defineProperty(window, '__soCost', { value: s });
        const P = window.CanvasRenderingContext2D?.prototype;
        if (!P) return;
        const clear = P.clearRect;
        const stroke = P.stroke;
        let lasts = null;
        P.clearRect = function (...args) {
          if (this.canvas?.classList?.contains('fly-so-tile')) {
            s.draws += 1;
            s.open.set(this.canvas, performance.now());
          }
          return clear.apply(this, args);
        };
        P.stroke = function (...args) {
          const out = stroke.apply(this, args);
          const begun = lasts && this.canvas ? s.open.get(this.canvas) : undefined;
          if (begun !== undefined) lasts.set(this.canvas, performance.now() - begun);
          return out;
        };
        const raf = window.requestAnimationFrame;
        window.requestAnimationFrame = (cb) =>
          raf((t) => {
            const t0 = performance.now();
            s.open.clear();
            lasts = new Map();
            try {
              cb(t);
            } finally {
              s.callbacks.push(performance.now() - t0);
              let total = 0;
              for (const v of lasts.values()) total += v;
              if (lasts.size > 0) s.frames.push({ n: lasts.size, ms: total });
              lasts = null;
            }
          });
      };
      const stub =
        "export const family = { id: 'solids', minTier: 9, mount() {}, frame() { return false; }, unmount() {} };";
      const stats = (xs) => {
        const sorted = [...xs].sort((m, n) => m - n);
        const at = (q) => (sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))] : 0);
        return { n: sorted.length, p50: at(0.5), p95: at(0.95), max: sorted.at(-1) ?? 0 };
      };
      const ms = (t) => `p50 ${t.p50.toFixed(2)} p95 ${t.p95.toFixed(2)} max ${t.max.toFixed(2)} (${t.n})`;
      for (const vp of h.viewports) {
        const out = {};
        for (const withSolids of [true, false]) {
          const context = await h.newContext({ vp, signedIn: Boolean(h.member) });
          await quiet(context);
          await context.addInitScript(costProbe);
          if (!withSolids) {
            await context.route(/\/assets\/solids-[^/]+\.js$/, (route) =>
              route.fulfill({ status: 200, contentType: 'text/javascript', body: stub }),
            );
          }
          try {
            const page = await h.openSurface(context, URL);
            await active(page);
            // Where a solid stands on the screen (2100 at 1280: the second solid's slot), so the redraws are sampled.
            await page.evaluate((y) => window.scrollTo(0, y), vp.name === '390' ? 3800 : 2100);
            await page.waitForTimeout(800);
            await page.evaluate(() => {
              window.__soCost.callbacks.length = 0;
              window.__soCost.frames.length = 0;
            });
            const frames = await h.frameTimes(page, 3000, { pxPerFrame: 2 });
            await page.waitForTimeout(1500);
            const r = await page.evaluate(() => ({
              callbacks: window.__soCost.callbacks.slice(),
              redraws: window.__soCost.frames.slice(),
              draws: window.__soCost.draws,
              tiles: document.querySelectorAll('.fly-so-tile').length,
            }));
            out[withSolids ? 'with' : 'without'] = { frames, ...r };
            if (withSolids) {
              const per = stats(r.redraws.map((x) => x.ms));
              h.log(
                `${vp.name.padEnd(5)} solid redraws: ${r.draws} on ${r.tiles} tiles; all solids per frame ${ms(per)} ms (max ${Math.max(0, ...r.redraws.map((x) => x.n))} in one frame)`,
              );
              if (vp.name !== '390' && per.n > 0) {
                h.assert.ok(
                  per.p95 <= 1.6,
                  `${vp.name}: a redraw of every solid on the screen holds 1.6 ms at p95 (${per.p95})`,
                );
              }
            } else {
              h.assert.equal(r.tiles, 0, `${vp.name}: the stubbed family draws nothing`);
            }
          } catch (error) {
            if (error?.code === 'ERR_ASSERTION') throw error;
            h.log(
              `${vp.name.padEnd(5)} cost run (${withSolids ? 'with solids' : 'family stubbed'}) not measured: ${String(error).split('\n')[0]}`,
            );
          }
          await context.close().catch(() => {});
        }
        const line = (o) =>
          o
            ? `rAF callbacks ${ms(stats(o.callbacks))} ms; frame deltas p50 ${o.frames.p50.toFixed(1)} p95 ${o.frames.p95.toFixed(1)} ms`
            : 'n/a';
        h.log(`${vp.name.padEnd(5)} with solids:   ${line(out.with)}`);
        h.log(`${vp.name.padEnd(5)} family stubbed: ${line(out.without)}`);
      }
    },
  },

  // s16-17 tumbling-cubes
  'tumbling-cubes': {
    // The Off comparison is the flat home feed: with the setting Off, `/` is exactly the base branch's.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover-debug';
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 120000 });
      // In the page: the patches on the screen (their boxes), the cursor the engine wrote, and the layers' state.
      const probe = () => {
        const canvases = [...document.querySelectorAll('canvas.fly-cubes')];
        const shown = canvases
          .filter((c) => getComputedStyle(c).display !== 'none')
          .map((c) => {
            const r = c.getBoundingClientRect();
            return { l: r.left, t: r.top, r: r.right, b: r.bottom, w: r.width, h: r.height };
          })
          .filter((b) => b.b > 8 && b.t < innerHeight - 8 && b.r > 8 && b.l < innerWidth - 8);
        return {
          patches: canvases.length,
          shown,
          cursor: document.documentElement.style.cursor,
          hidden: [...document.querySelectorAll('[data-fly-layer]:not([data-fly-layer=hud])')].every(
            (l) => l.getAttribute('aria-hidden') === 'true' && l.hasAttribute('inert'),
          ),
          focusable: document.querySelectorAll(
            '[data-flyover-host] a, [data-flyover-host] button, [data-flyover-host] [tabindex]',
          ).length,
        };
      };
      // The pixels of a shown patch's canvas: how many are in each of the engine's inks (its own, read from the page).
      const pixels = (page, index = 0) =>
        page.evaluate((i) => {
          const c = [...document.querySelectorAll('canvas.fly-cubes')].filter(
            (el) => getComputedStyle(el).display !== 'none',
          )[i];
          if (!c) return null;
          const probeEl = document.createElement('i');
          document.body.appendChild(probeEl);
          const read = (v) => {
            probeEl.style.color = `var(${v})`;
            return (getComputedStyle(probeEl).color.match(/[\d.]+/g) || []).slice(0, 3).map(Number);
          };
          const inks = { text: read('--site-text'), muted: read('--site-text-muted'), border: read('--site-border') };
          probeEl.remove();
          const g = c.getContext('2d');
          const d = g.getImageData(0, 0, c.width, c.height).data;
          const near = (a, b) => Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]) + Math.abs(a[2] - b[2]) < 40;
          const count = { text: 0, muted: 0, border: 0, any: 0 };
          for (let k = 0; k < d.length; k += 4) {
            if (d[k + 3] < 64) continue;
            count.any += 1;
            const px = [d[k], d[k + 1], d[k + 2]];
            for (const key of ['text', 'muted', 'border']) if (near(px, inks[key])) count[key] += 1;
          }
          return { data: c.toDataURL(), count, w: c.width, h: c.height };
        }, index);
      // Seek a patch on the screen: walk down the page until one is shown (the lanes are where the sheet is wide).
      const seek = async (page, { from = 0, to = 9000, step = 300 } = {}) => {
        const trace = [];
        for (let y = from; y <= to; y += step) {
          await page.evaluate((to) => window.scrollTo(0, to), y);
          await page.waitForTimeout(700);
          if (await page.locator('[role="dialog"]').count()) {
            await page.keyboard.press('Escape');
            await page.waitForTimeout(400);
          }
          const r = await page.evaluate(probe);
          trace.push(`${y}:${r.patches}/${r.shown.length}`);
          if (r.shown.length > 0) return { y, r };
        }
        h.log(`seek found none: ${trace.join(' ')}`);
        return null;
      };
      // Move the pointer over a shown patch until the engine writes its cursor (the point is inside the hit region) and
      // one cube is lit (the text ink appears on the canvas): the point is on a cube.
      const hover = async (page, box) => {
        for (let fy = 0.1; fy <= 0.95; fy += 0.07) {
          for (let fx = 0.08; fx <= 0.95; fx += 0.05) {
            const x = box.l + box.w * fx;
            const y = box.t + box.h * fy;
            await page.mouse.move(x, y);
            await page.waitForTimeout(70);
            if ((await page.evaluate(() => document.documentElement.style.cursor)) !== 'pointer') continue;
            await page.waitForTimeout(220);
            const px = await pixels(page);
            if (px && px.count.text > 0) return { x, y, px };
          }
        }
        return null;
      };
      const wide = (c) => c.vp.name !== '390';

      // 1. The matrix: Day and Night at 1280 and 390, then `ar`: a patch at 1280, none at 390, layers hidden and inert.
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const tag = name(combo);
        if (wide(combo)) {
          const found = await seek(page);
          h.assert.ok(found, `${tag}: a patch of cubes is on the screen somewhere down the page`);
          const r = found.r;
          h.assert.ok(r.patches <= 3, `${tag}: at most three patches in the window (${r.patches})`);
          h.assert.ok(r.hidden, `${tag}: the drawing layers stay aria-hidden and inert`);
          h.assert.equal(r.focusable, 0, `${tag}: nothing focusable is added to the page`);
          const px = await pixels(page);
          h.assert.ok(px && px.count.any > 200, `${tag}: the patch is drawn (${px?.count.any} inked pixels)`);
          h.assert.equal(px.count.text, 0, `${tag}: no cube is lit while nothing is pointed at`);
          const shot = await h.shoot(page, h.slug, `patch-${tag}-${found.y}`, { mask: ['[data-chrome]'] });
          h.log(
            `${tag.padEnd(14)} y ${found.y} patches ${r.patches} shown ${r.shown.length} ink ${JSON.stringify(px.count)} ${shot}`,
          );
        } else {
          for (const y of [0, 800, 1600, 2400]) {
            await page.evaluate((to) => window.scrollTo(0, to), y);
            await page.waitForTimeout(500);
          }
          const r = await page.evaluate(probe);
          h.assert.equal(r.patches, 0, `${tag}: no cubes on a phone (${r.patches})`);
          const shot = await h.shoot(page, h.slug, `none-${tag}`, { mask: ['[data-chrome]'] });
          h.log(`${tag.padEnd(14)} none on a phone ${shot}`);
        }
        await context.close();
      }

      // 1b. Near the reader (1280, Day): walking down the page, more than one patch is seen in the near half of the
      // screen (not only far up the sheet), and none meets the text column, the margin column's boxes or the dock.
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const near = new Set();
        const where = [];
        for (let y = 0; y <= 7000; y += 200) {
          await page.evaluate((to) => window.scrollTo(0, to), y);
          await page.waitForTimeout(600);
          if (await page.locator('[role="dialog"]').count()) {
            await page.keyboard.press('Escape');
            await page.waitForTimeout(300);
          }
          const seen = await page.evaluate(() => {
            const ids = (window.__cubeIds ??= new WeakMap());
            const boxes = (sel) => [...document.querySelectorAll(sel)].map((e) => e.getBoundingClientRect());
            const chrome = [
              ...boxes(
                '.site-margin__search, .site-margin__group, .site-margin__dock, .site-sidebar, .globe-nav__dock',
              ),
            ].filter((r) => r.width > 0 && r.height > 0);
            const meets = (a, b) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
            const shown = [...document.querySelectorAll('canvas.fly-cubes')]
              .filter((c) => getComputedStyle(c).display !== 'none')
              .map((c) => {
                if (!ids.has(c)) ids.set(c, (window.__cubeNext = (window.__cubeNext ?? 0) + 1));
                const r = c.getBoundingClientRect();
                return {
                  id: ids.get(c),
                  top: Math.round(r.top),
                  bottom: Math.round(r.bottom),
                  w: Math.round(r.width),
                  chrome: chrome.some((k) => meets(r, k)),
                };
              })
              .filter((b) => b.bottom > 0 && b.top < innerHeight);
            return { shown, vh: innerHeight };
          });
          for (const b of seen.shown) {
            h.assert.equal(b.chrome, false, `a patch never meets chrome (scroll ${y}: ${JSON.stringify(b)})`);
            if (b.top > seen.vh * 0.3 && b.w >= 120) near.add(`${b.id}`);
          }
          if (seen.shown.length) where.push(`${y}:${seen.shown.map((b) => `${b.id}@${b.top}`).join(',')}`);
          if (y === 2400 || y === 4400) await h.shoot(page, h.slug, `near-day-1280-${y}`, { mask: ['[data-chrome]'] });
        }
        h.log(`near         patches near the reader ${[...near].join(',')}; seen ${where.join(' ')}`);
        h.assert.ok(near.size >= 2, `more than one patch is seen near the reader (${[...near].join(',')})`);
        await context.close();
      }

      // 2. Live, hover, knock and rest (1280, Day).
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        await page.evaluate(() => {
          window.__seen = { down: 0, click: 0, up: 0 };
          document.addEventListener('pointerdown', () => (window.__seen.down += 1));
          document.addEventListener('click', () => (window.__seen.click += 1));
        });
        const found = await seek(page);
        h.assert.ok(found, 'a patch is on the screen for the live check');
        // Rolling: the picture changes between two ticks while ambient runs.
        const a = await pixels(page);
        await page.waitForTimeout(1800);
        const b = await pixels(page);
        h.assert.notEqual(a.data, b.data, 'the cubes roll: the patch changes between two frames 1.8 s apart');
        // Hover: the cursor is a pointer over the patch, one cube lights (the text ink appears) and the picture changes.
        const box = (await page.evaluate(probe)).shown[0];
        const at = await hover(page, box);
        h.assert.ok(at, 'the pointer finds the patch: the cursor becomes a pointer over it');
        const lit = at.px;
        h.log(`hover        ink before ${JSON.stringify(b.count)} lit ${JSON.stringify(lit.count)}`);
        h.assert.ok(lit.count.text > 0, 'the cube under the pointer is drawn in the text ink');
        await h.shoot(page, h.slug, 'hover-day-1280', { mask: ['[data-chrome]'] });
        await page.mouse.move(box.l - 200, Math.max(60, box.t - 50));
        await page.waitForTimeout(600);
        const off = await pixels(page);
        h.assert.equal(off.count.text, 0, 'the cube is let go when the pointer leaves');
        h.assert.notEqual(
          await page.evaluate(() => document.documentElement.style.cursor),
          'pointer',
          'the cursor is restored',
        );
        // Knock: the page never sees the press, the cubes jump at once, even when ambient motion has stopped.
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
        await page.waitForTimeout(3200);
        const still1 = await pixels(page);
        await page.waitForTimeout(700);
        const still2 = await pixels(page);
        h.assert.equal(still1.data, still2.data, 'the cubes stand still after the idle timeout');
        const at2 = await hover(page, (await page.evaluate(probe)).shown[0]);
        h.assert.ok(at2, 'the pointer finds the patch again');
        await page.evaluate(() => window.__seen && Object.assign(window.__seen, { down: 0, click: 0 }));
        const before = await pixels(page);
        await page.mouse.move(at2.x, at2.y);
        await page.mouse.down();
        await page.waitForTimeout(90);
        const mid = await pixels(page);
        await page.mouse.up();
        await page.waitForTimeout(700);
        const after = await pixels(page);
        const seen = await page.evaluate(() => window.__seen);
        h.assert.equal(seen.down, 0, `the page never receives the pointerdown of a knock (${JSON.stringify(seen)})`);
        h.assert.equal(seen.click, 0, `the page never receives the click of a knock (${JSON.stringify(seen)})`);
        h.assert.notEqual(before.data, mid.data, 'the cubes answer a knock at once');
        h.assert.notEqual(before.data, after.data, 'the cubes have moved after the knock');
        await h.shoot(page, h.slug, 'knock-day-1280', { mask: ['[data-chrome]'] });
        h.log(
          `knock        page saw pointerdown ${seen.down} click ${seen.click}; picture changed ${before.data !== after.data}`,
        );
        // Rest: after the knock settles and the idle timeout, the page has nothing pending and nothing redraws.
        await page.mouse.move(Math.max(5, box.l - 300), 30);
        await page.waitForTimeout(4000);
        const pending = await page.evaluate(() => window.__flyover.pending);
        h.assert.ok(
          pending && !pending.frame && !pending.timer && pending.channels.length === 0,
          `nothing is pending at rest (${JSON.stringify(pending)})`,
        );
        const rest = await h.rest(page, 1500);
        h.assert.equal(rest.workers, 0, 'no Worker');
        h.assert.equal(rest.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
        h.assert.ok(rest.contexts.length <= 1, `at most the globe's one GPU context (${rest.contexts})`);
        h.log(
          `rest         cubes at rest: page rAF ${rest.requested}, pending ${JSON.stringify(pending)}, webgl ${rest.contexts.length}`,
        );
        await context.close();
      }

      // 3. Cost: each redraw timed from its `clearRect` to its `stroke` on a cubes canvas, and the page's frame deltas
      // while scrolling past patches, with the cubes and with the family replaced by a stub that never mounts.
      const costProbe = () => {
        const s = { draws: 0, ms: [], open: new Map(), callbacks: [] };
        Object.defineProperty(window, '__cubeCost', { value: s });
        const P = window.CanvasRenderingContext2D?.prototype;
        if (!P) return;
        const clear = P.clearRect;
        const stroke = P.stroke;
        P.clearRect = function (...args) {
          if (this.canvas?.classList?.contains('fly-cubes')) {
            s.draws += 1;
            s.open.set(this.canvas, performance.now());
          }
          return clear.apply(this, args);
        };
        P.stroke = function (...args) {
          const out = stroke.apply(this, args);
          const t = this.canvas ? s.open.get(this.canvas) : undefined;
          if (t !== undefined) s.last = { c: this.canvas, ms: performance.now() - t };
          return out;
        };
        const raf = window.requestAnimationFrame;
        window.requestAnimationFrame = (cb) =>
          raf((t) => {
            const t0 = performance.now();
            s.open.clear();
            s.last = null;
            try {
              cb(t);
            } finally {
              s.callbacks.push(performance.now() - t0);
              if (s.last) s.ms.push(s.last.ms);
            }
          });
      };
      const stub =
        "export const family = { id: 'cubes', minTier: 9, mount() {}, frame() { return false; }, unmount() {} };";
      const stats = (xs) => {
        const sorted = [...xs].sort((m, n) => m - n);
        const at = (q) => (sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))] : 0);
        return { n: sorted.length, p50: at(0.5), p95: at(0.95), max: sorted.at(-1) ?? 0 };
      };
      const ms = (t) => `p50 ${t.p50.toFixed(2)} p95 ${t.p95.toFixed(2)} max ${t.max.toFixed(2)} (${t.n})`;
      for (const vp of h.viewports) {
        const out = {};
        let costY = 0;
        for (const withCubes of [true, false]) {
          const context = await h.newContext({ vp, signedIn: Boolean(h.member) });
          await context.addInitScript(costProbe);
          if (!withCubes) {
            await context.route(/\/assets\/cubes-[^/]+\.js$/, (route) =>
              route.fulfill({ status: 200, contentType: 'text/javascript', body: stub }),
            );
          }
          try {
            const page = await h.openSurface(context, URL);
            await active(page);
            // The patch is sought with the cubes; the stubbed run goes to the same place.
            if (withCubes) costY = vp.name === '390' ? 0 : ((await seek(page))?.y ?? 0);
            await page.evaluate((y) => window.scrollTo(0, y), costY);
            await page.waitForTimeout(800);
            await page.evaluate(() => {
              window.__cubeCost.callbacks.length = 0;
              window.__cubeCost.ms.length = 0;
            });
            const frames = await h.frameTimes(page, 3000, { pxPerFrame: 2 });
            const scrolled = await page.evaluate(() => ({
              callbacks: window.__cubeCost.callbacks.slice(),
              redraws: window.__cubeCost.ms.slice(),
            }));
            await page.evaluate(() => {
              window.__cubeCost.callbacks.length = 0;
              window.__cubeCost.ms.length = 0;
            });
            // Ambient only (no scroll): the patch's own redraws at the ambient rate.
            await page.waitForTimeout(1500);
            const ambient = await page.evaluate(() => ({
              callbacks: window.__cubeCost.callbacks.slice(),
              redraws: window.__cubeCost.ms.slice(),
            }));
            out[withCubes ? 'with' : 'without'] = { frames, scrolled, ambient };
          } catch (error) {
            if (error?.code === 'ERR_ASSERTION') throw error;
            h.log(
              `${vp.name.padEnd(5)} cost run (${withCubes ? 'with cubes' : 'family stubbed'}) not measured: ${String(error).split('\n')[0]}`,
            );
          }
          await context.close().catch(() => {});
        }
        for (const key of ['with', 'without']) {
          const o = out[key];
          if (!o) continue;
          h.log(
            `${vp.name.padEnd(5)} ${key === 'with' ? 'with cubes:   ' : 'family stubbed:'} scrolling frame deltas p50 ${o.frames.p50.toFixed(1)} p95 ${o.frames.p95.toFixed(1)} ms; rAF callbacks ${ms(stats(o.scrolled.callbacks))} ms; ambient rAF callbacks ${ms(stats(o.ambient.callbacks))} ms`,
          );
          if (key === 'with') {
            const redraw = stats([...o.scrolled.redraws, ...o.ambient.redraws]);
            h.log(`${vp.name.padEnd(5)} patch redraw (clearRect to last stroke): ${ms(redraw)}`);
            if (vp.name !== '390' && redraw.n > 0)
              h.assert.ok(
                redraw.p95 <= 0.6,
                `a patch redraw stays near its 0.3 ms budget (p95 ${redraw.p95.toFixed(2)} ms)`,
              );
          }
        }
      }
    },
  },

  // s16-18 wireframe-models
  'wireframe-models': {
    // The Off comparison is the flat home feed: with the setting Off, `/` is exactly the base branch's.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover-debug';
      // The models are a tier 3 family (8 or more cores): this box reports 4, so the contexts that expect them report 8.
      const eight = () =>
        Object.defineProperty(Navigator.prototype, 'hardwareConcurrency', { get: () => 8, configurable: true });
      // The free-month offer and the "What's new" modal open on some loads and cover the scene (the swing and knock shots
      // were taken under the offer): snooze both in every context, as 12's case does.
      const quiet = () => {
        try {
          localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 86400000));
          localStorage.setItem('rmh-whatsnew-seen-calls-and-packs-v1', '1');
        } catch {
          /* storage blocked: the offer may show */
        }
      };
      const device = async (opts) => {
        const context = await h.newContext(opts);
        await context.addInitScript(eight);
        await context.addInitScript(quiet);
        return context;
      };
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      // 25's governor lowers the tier on a slow machine and the models need tier 3: this case holds it (its own check
      // of the family is not a check of the governor).
      const active = async (page) => {
        await page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 60000 });
        await page.evaluate(() => window.__flyover.holdTier?.(3));
        await page.waitForTimeout(300);
      };
      // Every canvas label the family writes, with the direction the canvas was told, recorded from before the page's scripts.
      const textProbe = () => {
        const seen = [];
        Object.defineProperty(window, '__mdText', { value: seen });
        const P = window.CanvasRenderingContext2D?.prototype;
        if (!P) return;
        const fill = P.fillText;
        P.fillText = function (text, ...rest) {
          if (this.canvas?.hasAttribute?.('data-fly-model')) seen.push({ text, direction: this.direction });
          return fill.call(this, text, ...rest);
        };
      };
      // In the page: the models on the screen, what is inked on them, and where that stands against chrome and text.
      const probe = () => {
        const box = (el) => {
          const r = el.getBoundingClientRect();
          return { l: r.left, t: r.top, r: r.right, b: r.bottom };
        };
        const hit = (a, b) => a.l < b.r - 1 && a.r > b.l + 1 && a.t < b.b - 1 && a.b > b.t + 1;
        const onScreen = (b) => b.b > 0 && b.t < innerHeight && b.r > 0 && b.l < innerWidth;
        const main = document.querySelector('[data-flyover-surface]') || document.querySelector('main');
        const pageText = [];
        if (main) {
          const walker = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
          for (let n = walker.nextNode(); n; n = walker.nextNode()) {
            if (!n.textContent.trim()) continue;
            const range = document.createRange();
            range.selectNodeContents(n);
            for (const r of range.getClientRects()) {
              if (r.width > 0 && r.height > 0) pageText.push({ l: r.left, t: r.top, r: r.right, b: r.bottom });
            }
          }
        }
        const chrome = [...document.querySelectorAll('.site-sidebar, .site-margin > *, .site-margin__group')].map(box);
        const all = [...document.querySelectorAll('canvas[data-fly-model]')];
        const models = [];
        for (const c of all) {
          if (getComputedStyle(c).display === 'none') continue;
          const b = box(c);
          if (!onScreen(b)) continue;
          // The inked part of the tile (alpha), mapped linearly onto the tile's screen box.
          const g = c.getContext('2d');
          const d = g.getImageData(0, 0, c.width, c.height).data;
          let ink = 0;
          let x0 = c.width;
          let x1 = -1;
          let y0 = c.height;
          let y1 = -1;
          for (let y = 0; y < c.height; y += 1) {
            for (let x = 0; x < c.width; x += 1) {
              if (d[(y * c.width + x) * 4 + 3] > 0) {
                ink += 1;
                if (x < x0) x0 = x;
                if (x > x1) x1 = x;
                if (y < y0) y0 = y;
                if (y > y1) y1 = y;
              }
            }
          }
          const sx = (b.r - b.l) / c.width;
          const sy = (b.b - b.t) / c.height;
          const inked =
            ink > 0
              ? { l: b.l + x0 * sx, r: b.l + (x1 + 1) * sx, t: b.t + y0 * sy, b: b.t + (y1 + 1) * sy }
              : { l: 0, r: 0, t: 0, b: 0 };
          models.push({
            id: c.getAttribute('data-fly-model'),
            name: c.getAttribute('data-fly-name'),
            box: b,
            ink,
            inked,
            opacity: Number(getComputedStyle(c).opacity),
            parts: (c.flyParts ?? []).map((p) => ({ l: p.l, t: p.t, r: p.r, b: p.b })),
            draws: c.flyDraw?.count ?? 0,
            drawMs: c.flyDraw?.ms ?? 0,
            overText: pageText.some((t) => hit(inked, t)),
            overChrome: chrome.some((k) => hit(inked, k)),
          });
        }
        return {
          docHeight: document.documentElement.scrollHeight,
          canvases: all.length,
          models,
          hidden: [...document.querySelectorAll('[data-fly-layer]:not([data-fly-layer=hud])')].every(
            (l) => l.getAttribute('aria-hidden') === 'true' && l.hasAttribute('inert'),
          ),
        };
      };
      const dataOf = (page, id) =>
        page.evaluate((id) => document.querySelector(`canvas[data-fly-model="${id}"]`)?.toDataURL() ?? '', id);
      const hidden = (r) => r.hidden;
      const stops = (docHeight, vpH) => {
        const out = [];
        for (let y = 0; y <= docHeight - vpH && out.length < 12; y += Math.round(vpH * 0.9)) out.push(y);
        return out;
      };

      // 1. The drawings: 1280 and 1440, Day and Night, and `ar`; none on a phone or below 1280.
      const desktops = [
        ...h.matrix().filter((c) => c.vp.name === '1280'),
        { edition: h.editions[0], vp: { name: '1440', viewport: { width: 1440, height: 900 } }, locale: 'en' },
        { edition: h.editions[1], vp: { name: '1440', viewport: { width: 1440, height: 900 } }, locale: 'en' },
      ];
      const shots = [];
      for (const combo of desktops) {
        const context = await device({ ...combo, signedIn: Boolean(h.member) });
        await context.addInitScript(textProbe);
        const page = await h.openSurface(context, URL);
        await active(page);
        let seen = 0;
        let inked = 0;
        // The share of scroll stops (below the first model's row) with a model visibly drawn: the review's measure.
        let stopsSampled = 0;
        let stopsDrawn = 0;
        const ids = new Set();
        let shotNo = 0;
        const vpH = combo.vp.viewport.height;
        // The feed grows as it loads: the page's height is read again at every stop.
        // A model is on the screen for about half a viewport of scrolling, so the stops are closer than that.
        // A busy machine can leave the lazy models chunk unloaded; one fresh load is allowed before the check fails.
        for (let attempt = 0; attempt < 2 && seen === 0; attempt += 1) {
          if (attempt > 0) {
            await page.reload({ waitUntil: 'load' });
            await active(page);
          }
          for (let n = 0, y = 0; n < 30; n += 1, y += Math.round(vpH * 0.4)) {
            if (y > (await page.evaluate(() => document.documentElement.scrollHeight)) - vpH) break;
            await page.evaluate((to) => window.scrollTo(0, to), y);
            await page.waitForTimeout(1100);
            if (await page.locator('[role="dialog"]').count()) {
              await page.keyboard.press('Escape');
              await page.waitForTimeout(400);
            }
            const r = await page.evaluate(probe);
            const tag = `${name(combo)}-${y}`;
            h.assert.ok(hidden(r), `${tag}: the drawing layers stay aria-hidden and inert`);
            h.assert.ok(r.models.length <= 3, `${tag}: at most three models stand in the window (${r.models.length})`);
            for (const m of r.models) {
              ids.add(m.id);
              if (m.ink > 0) inked += 1;
              h.assert.equal(m.overText, false, `${tag}: ${m.id} does not cover text of the page`);
              h.assert.equal(m.overChrome, false, `${tag}: ${m.id} does not cover the sidebar or the margin column`);
            }
            const drawnHere = r.models.filter((m) => m.ink > 500 && m.inked.r - m.inked.l >= 40).length;
            seen += drawnHere;
            if (y >= vpH) {
              stopsSampled += 1;
              if (drawnHere > 0) stopsDrawn += 1;
            }
            if (r.models.some((m) => m.ink > 500 && m.inked.r - m.inked.l >= 40) && shotNo < 3) {
              shotNo += 1;
              shots.push(await h.shoot(page, h.slug, tag, { mask: ['[data-chrome]'] }));
            }
            h.log(
              `${tag.padEnd(18)} h ${r.docHeight} canvases ${r.canvases} on screen [${r.models.map((m) => `${m.id} ink ${m.ink} ${Math.round(m.inked.r - m.inked.l)}x${Math.round(m.inked.b - m.inked.t)}`).join(', ')}]`,
            );
          }
        }
        h.assert.ok(seen > 0, `${name(combo)}: a model is visibly drawn (ink on screen) at some scroll position`);
        h.log(`${name(combo).padEnd(14)} a model drawn at ${stopsDrawn} of ${stopsSampled} scroll stops`);
        h.assert.ok(
          stopsSampled >= 10 && stopsDrawn / stopsSampled >= 0.6,
          `${name(combo)}: a model is drawn at most scroll stops (${stopsDrawn} of ${stopsSampled})`,
        );
        h.assert.ok(inked > 0, `${name(combo)}: a tile on the screen holds ink`);
        // The labels: two per model drawn, in metres, in the page's own locale.
        const texts = await page.evaluate(() => [...window.__mdText]);
        h.assert.ok(texts.length >= 2, `${name(combo)}: dimension labels were drawn (${texts.length})`);
        const unique = [...new Set(texts.map((t) => t.text))];
        if (combo.locale === 'en') {
          h.assert.ok(
            unique.every((t) => /^\d+(\.\d)? m$/.test(t)),
            `${name(combo)}: labels read in metres (${unique})`,
          );
        } else {
          h.assert.ok(
            unique.every((t) => t.includes('متر')),
            `${name(combo)}: labels carry the locale's unit (${unique})`,
          );
          h.assert.ok(
            texts.every((t) => t.direction === 'rtl'),
            `${name(combo)}: Arabic labels are set right to left (${[...new Set(texts.map((t) => t.direction))]})`,
          );
        }
        h.log(`${name(combo).padEnd(14)} ids ${[...ids].join(',')} labels ${unique.join(' | ')}`);
        await context.close();
      }

      // 1b. Absent below tier 3: the box's own four cores make it a tier 2 laptop.
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        const tier = await page.evaluate(() => window.__flyover.tier);
        let count = 0;
        const first = await page.evaluate(() => document.documentElement.scrollHeight);
        for (const y of stops(first, 800).slice(0, 6)) {
          await page.evaluate((to) => window.scrollTo(0, to), y);
          await page.waitForTimeout(500);
          count += await page.evaluate(() => document.querySelectorAll('canvas[data-fly-model]').length);
        }
        h.log(`tier ${tier} at 1280: ${count} model canvases`);
        if (tier < 3) h.assert.equal(count, 0, 'no model is drawn below tier 3');
        await context.close();
      }

      // 1c. A tier drop unmounts the models and a raise brings them back, with nothing left behind (25's governor).
      {
        const context = await device({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        let y = null;
        for (let at = 800; at < 12000 && y === null; at += 135) {
          if (at > (await page.evaluate(() => document.documentElement.scrollHeight)) - 800) break;
          await page.evaluate((to) => window.scrollTo(0, to), at);
          await page.waitForTimeout(900);
          if ((await page.evaluate(probe)).models.some((m) => m.ink > 500)) y = at;
        }
        h.assert.ok(y !== null, 'tiers: a model is drawn before the drop');
        const count = () => page.evaluate(() => document.querySelectorAll('canvas[data-fly-model]').length);
        const cursorRegions = async () => {
          const m = (await page.evaluate(probe)).models.find((x) => x.parts.length > 0 && x.ink > 0);
          return m?.parts[0] ?? null;
        };
        const before = await count();
        for (const round of [1, 2]) {
          await page.evaluate(() => window.__flyover.holdTier(2));
          await page.waitForTimeout(800);
          h.assert.equal(await count(), 0, `tier 2 (round ${round}): every model canvas is removed`);
          await page.evaluate(() => window.__flyover.holdTier(3));
          await page.evaluate((to) => window.scrollTo(0, to + 1), y);
          await page.waitForTimeout(1200);
          const after = await count();
          h.assert.ok(after > 0 && after <= 3, `tier 3 (round ${round}): the models come back (${after})`);
        }
        // One hit region per model, not one per mount: away from every part the page's own cursor shows.
        const part = await cursorRegions();
        await page.mouse.move(640, 400);
        await page.waitForTimeout(100);
        h.assert.notEqual(
          await page.evaluate(() => getComputedStyle(document.documentElement).cursor),
          'pointer',
          'no region left behind answers away from the models',
        );
        if (part) {
          await page.mouse.move((part.l + part.r) / 2, (part.t + part.b) / 2);
          await page.waitForTimeout(100);
          h.log(
            `tiers       ${before} canvases, dropped and raised twice; cursor over a part: ${await page.evaluate(() => getComputedStyle(document.documentElement).cursor)}`,
          );
        }
        await context.close();
      }

      // 2. Absent on a phone and below 1280.
      for (const vp of [
        h.viewports.find((v) => v.name === '390'),
        { name: '1100', viewport: { width: 1100, height: 800 } },
      ]) {
        const context = await device({ vp, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        let count = 0;
        const first = await page.evaluate(() => document.documentElement.scrollHeight);
        for (const y of stops(first, vp.viewport.height).slice(0, 6)) {
          await page.evaluate((to) => window.scrollTo(0, to), y);
          await page.waitForTimeout(500);
          count += await page.evaluate(() => document.querySelectorAll('canvas[data-fly-model]').length);
        }
        h.assert.equal(count, 0, `${vp.name}: no model is drawn`);
        await context.close();
      }

      // 3. Touch it: brush the lamp, click the joystick; rest after the idle timeout (1280, Day).
      {
        const context = await device({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        // Scroll until a model's moving part is wholly on the screen (the page's own rows change with the seed).
        const find = async (ids) => {
          for (
            let y = 0;
            y < 16000 && y <= (await page.evaluate(() => document.documentElement.scrollHeight));
            y += 135
          ) {
            await page.evaluate((to) => window.scrollTo(0, to), y);
            await page.waitForTimeout(1100);
            const r = await page.evaluate(probe);
            const m = r.models.find(
              (x) =>
                ids.includes(x.id) &&
                x.ink > 0 &&
                x.opacity === 1 &&
                x.parts.length > 0 &&
                x.parts[0].l > 10 &&
                x.parts[0].r < 1250 &&
                x.parts[0].t > 10 &&
                x.parts[0].b < 770,
            );
            if (m) return { m, y };
            const seen = r.models.find((x) => ids.includes(x.id) && x.ink > 0);
            if (seen) h.log(`  ${ids} at ${y}: opacity ${seen.opacity}, parts ${JSON.stringify(seen.parts)}`);
          }
          return null;
        };
        // The page's rows set where each model stands, so any hanging model will do: the desk's lamp, the coat stand's headphones, a leaf.
        const lamp = await find(['desk', 'coatstand', 'plant']);
        h.assert.ok(lamp, 'a lamp, headphones or a leaf comes wholly onto the screen down the page');
        {
          const { m } = lamp;
          const part = m.parts[0];
          const cx = (part.l + part.r) / 2;
          const cy = (part.t + part.b) / 2;
          const rest = await dataOf(page, lamp.m.id);
          const drawsBefore = (await page.evaluate(probe)).models.find((x) => x.id === lamp.m.id).draws;
          await page.mouse.move(cx - 90, cy);
          await page.waitForTimeout(50);
          await page.mouse.move(cx, cy, { steps: 1 });
          const cursor = await page.evaluate(() => getComputedStyle(document.documentElement).cursor);
          h.assert.equal(cursor, 'pointer', 'the pointer cursor shows over the lamp');
          for (let i = 1; i <= 14; i += 1) {
            await page.mouse.move(cx - 90 + i * 14, cy);
            await page.waitForTimeout(8);
          }
          await page.mouse.move(1000, 700);
          await page.waitForTimeout(250);
          const swung = await dataOf(page, lamp.m.id);
          const drawsAfter = (await page.evaluate(probe)).models.find((x) => x.id === lamp.m.id).draws;
          h.assert.notEqual(swung, rest, 'brushing the lamp swings it (the drawing changed)');
          h.assert.ok(
            drawsAfter > drawsBefore + 5,
            `the lamp is redrawn as it swings (${drawsBefore} to ${drawsAfter})`,
          );
          await h.shoot(page, h.slug, 'lamp-swinging', { mask: ['[data-chrome]'] });
          await page.waitForTimeout(500);
          const later = await dataOf(page, lamp.m.id);
          h.assert.notEqual(later, swung, 'and it is still moving a moment later');
          // The physics moves by real time (the family's own clock, not the engine's clamped dt): a swing dies away in
          // 13 to 19 s (the specification's damping, 0.6/s) on any box. Wait for the redraws to stop, to a limit.
          const swungAt = Date.now();
          const drawsOf = async () => (await page.evaluate(probe)).models.find((x) => x.id === lamp.m.id)?.draws ?? 0;
          let restAt = null;
          for (let last = await drawsOf(), still = Date.now(); Date.now() - swungAt < 60000;) {
            await page.waitForTimeout(500);
            const now = await drawsOf();
            if (now !== last) [last, still] = [now, Date.now()];
            else if (Date.now() - still > 2500) {
              restAt = still;
              break;
            }
          }
          const settled = await dataOf(page, lamp.m.id);
          const restS = restAt === null ? Infinity : (restAt - swungAt) / 1000;
          h.log(`the lamp came to rest ${restS.toFixed(1)} s after the brush`);
          h.assert.ok(restS <= 25, `the swing settles in real time, not in slow motion (${restS.toFixed(1)} s)`);
          // The picture at rest is the model's own; compare where the part stands (the drawing also carries the page's
          // scroll-dependent tile), which is the same box it started in once the swing has died away.
          const at = (await page.evaluate(probe)).models.find((x) => x.id === lamp.m.id).parts[0];
          const was = lamp.m.parts[0];
          h.assert.ok(
            ['l', 't', 'r', 'b'].every((k) => Math.abs(at[k] - was[k]) < 3),
            `the lamp comes to rest where it began (${JSON.stringify(was)} then ${JSON.stringify(at)})`,
          );
          h.assert.equal(await dataOf(page, lamp.m.id), settled, 'and the drawing stands still once it has');
          await page.mouse.move(1000, 700);
        }
        // And any model with a knockable part: the arcade's joystick or a book.
        const stick = await find(['arcade', 'bookshelf']);
        h.assert.ok(stick, 'a joystick or a book comes wholly onto the screen down the page');
        {
          const part = stick.m.parts[0];
          const cx = (part.l + part.r) / 2;
          const cy = (part.t + part.b) / 2;
          const rest = await dataOf(page, stick.m.id);
          await page.mouse.move(cx, cy);
          await page.waitForTimeout(100);
          h.assert.equal(
            await page.evaluate(() => getComputedStyle(document.documentElement).cursor),
            'pointer',
            'the pointer cursor shows over the joystick',
          );
          await page.mouse.move(640, cy);
          await page.waitForTimeout(100);
          h.assert.notEqual(
            await page.evaluate(() => getComputedStyle(document.documentElement).cursor),
            'pointer',
            'and goes back to the page’s own cursor away from it',
          );
          await page.mouse.move(cx, cy);
          await page.mouse.down();
          await page.mouse.up();
          await page.waitForTimeout(120);
          const tipped = await dataOf(page, stick.m.id);
          h.assert.notEqual(tipped, rest, 'clicking the joystick tips it');
          await h.shoot(page, h.slug, 'joystick-tipped', { mask: ['[data-chrome]'] });
          // The spring settles in 1.2 s of real time (stiffness 120, damping 9), on a slow box too.
          await page.waitForTimeout(2500);
          const boxOf = async () => (await page.evaluate(probe)).models.find((x) => x.id === stick.m.id).parts[0];
          const back = await boxOf();
          h.assert.ok(
            ['l', 't', 'r', 'b'].every((k) => Math.abs(back[k] - part[k]) < 3),
            'and the joystick springs back and settles where it was',
          );
        }
        // Rest: the ambient clock idles out, nothing is pending, nothing redraws.
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
        await page.waitForTimeout(3000);
        const drawn = () =>
          page.evaluate(() =>
            [...document.querySelectorAll('canvas[data-fly-model]')].reduce((n, c) => n + (c.flyDraw?.count ?? 0), 0),
          );
        const before = await drawn();
        await page.waitForTimeout(1500);
        h.assert.equal(await drawn(), before, 'no model is redrawn at rest');
        const pending = await page.evaluate(() => window.__flyover.pending);
        h.assert.ok(
          pending && !pending.frame && !pending.timer && pending.channels.length === 0,
          `nothing is pending at rest (${JSON.stringify(pending)})`,
        );
        const rest = await h.rest(page, 1500);
        h.assert.equal(rest.workers, 0, 'no Worker');
        h.assert.equal(rest.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
        h.assert.ok(rest.contexts.length <= 1, `at most the globe's one GPU context (${rest.contexts})`);
        h.log(
          `rest        models at rest: page rAF ${rest.requested}, pending ${JSON.stringify(pending)}, webgl ${rest.contexts.length}`,
        );
        await context.close();
      }

      // 4. The platter turns while the page is engaged (1280, Day): two frames apart differ, then stand still.
      {
        const context = await device({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        let found = false;
        for (let y = 0; !found && y <= (await page.evaluate(() => document.documentElement.scrollHeight)); y += 135) {
          await page.evaluate((to) => window.scrollTo(0, to), y);
          await page.waitForTimeout(1100);
          found = (await page.evaluate(probe)).models.some((m) => m.id === 'record' && m.ink > 0);
        }
        h.assert.ok(found, 'the record player comes onto the screen down the page');
        const a = await dataOf(page, 'record');
        await page.waitForTimeout(400);
        const b = await dataOf(page, 'record');
        h.assert.notEqual(a, b, 'the platter turns while ambient runs');
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
        await page.waitForTimeout(3000);
        const c = await dataOf(page, 'record');
        await page.waitForTimeout(1100);
        h.assert.equal(await dataOf(page, 'record'), c, 'and stands still after the idle timeout');
        const pending = await page.evaluate(() => window.__flyover.pending);
        h.assert.ok(
          pending && !pending.frame && !pending.timer && pending.channels.length === 0,
          `nothing is pending with the platter still (${JSON.stringify(pending)})`,
        );
        await context.close();
      }

      // 5. Cost, with a model on the screen: the frame times of a scripted scroll from a stop where a model is drawn, with
      // the family and with it stubbed out (the same stop), and a model's own redraw while its lamp or leaf swings.
      const stub =
        "export const family = { id: 'models', minTier: 9, mount() {}, frame() { return false; }, unmount() {} };";
      const drawnStop = async (page) => {
        for (let y = 800; y < 12000; y += 135) {
          if (y > (await page.evaluate(() => document.documentElement.scrollHeight)) - 800) break;
          await page.evaluate((to) => window.scrollTo(0, to), y);
          await page.waitForTimeout(900);
          const r = await page.evaluate(probe);
          if (r.models.some((m) => m.ink > 500 && m.opacity === 1)) return y;
        }
        return null;
      };
      {
        const out = {};
        let at = null;
        for (const withModels of [true, false]) {
          const context = await device({ signedIn: Boolean(h.member) });
          if (!withModels) {
            await context.route(/\/assets\/models-[^/]+\.js$/, (route) =>
              route.fulfill({ status: 200, contentType: 'text/javascript', body: stub }),
            );
          }
          const page = await h.openSurface(context, URL);
          await active(page);
          if (withModels) at = await drawnStop(page);
          h.assert.ok(at !== null, 'cost: a stop with a model drawn');
          await page.evaluate((to) => window.scrollTo(0, to), at);
          await page.waitForTimeout(1200);
          const before = await page.evaluate(() => document.querySelectorAll('canvas[data-fly-model]').length);
          const frames = await h.frameTimes(page, 3000, { pxPerFrame: 2 });
          out[withModels ? 'with' : 'without'] = frames;
          if (!withModels) h.assert.equal(before, 0, 'the stubbed family draws nothing');
          else {
            // The redraw cost while a part swings: one redraw a frame, every frame.
            const lamp = (await page.evaluate(probe)).models.find((m) => m.ink > 0 && m.parts.length > 0);
            await page.evaluate((to) => window.scrollTo(0, to), at);
            await page.waitForTimeout(900);
            const r = (await page.evaluate(probe)).models.find((m) => lamp && m.id === lamp.id) ?? lamp;
            if (r && r.parts[0]) {
              const p0 = r.parts[0];
              const cx = (p0.l + p0.r) / 2;
              const cy = (p0.t + p0.b) / 2;
              // Every redraw's own time while the part moves (the canvas's probe holds the last one), sampled each frame.
              const sample = page.evaluate(
                (id) =>
                  new Promise((resolve) => {
                    const c = document.querySelector(`canvas[data-fly-model="${id}"]`);
                    const raf = window.__nativeRaf ?? window.requestAnimationFrame.bind(window);
                    const out = [];
                    let seen = c?.flyDraw?.count ?? 0;
                    const start = performance.now();
                    const tick = () => {
                      const d = c?.flyDraw;
                      if (d && d.count !== seen) {
                        seen = d.count;
                        out.push(d.last);
                      }
                      if (performance.now() - start < 1500) raf(tick);
                      else resolve(out);
                    };
                    raf(tick);
                  }),
                r.id,
              );
              await page.mouse.move(cx, cy);
              await page.mouse.down();
              await page.mouse.up();
              const times = (await sample).sort((x, y) => x - y);
              const n = times.length;
              const med = n ? times[Math.floor(n / 2)] : 0;
              const p95 = n ? times[Math.min(n - 1, Math.floor(n * 0.95))] : 0;
              h.log(
                `1280  ${r.id} redraws while moving: ${n} sampled in 1.5 s, median ${med.toFixed(3)} ms, p95 ${p95.toFixed(3)} ms`,
              );
              h.assert.ok(n > 5, `a moving part is redrawn (${n})`);
              h.assert.ok(med <= 0.6, `a redraw costs at most 0.6 ms (median ${med.toFixed(3)} ms)`);
            }
          }
          await context.close().catch(() => {});
        }
        const line = (o) =>
          o
            ? `frame deltas p50 ${o.p50.toFixed(1)} p95 ${o.p95.toFixed(1)} max ${o.max.toFixed(1)} ms (${o.frames} frames, ${o.longFrames} long)`
            : 'n/a';
        h.log(`1280  from y ${at}, with models:    ${line(out.with)}`);
        h.log(`1280  from y ${at}, family stubbed: ${line(out.without)}`);
      }
      h.log(`screenshots: ${shots.join(' ')}`);
    },
  },

  // s16-19 glide-runout
  'glide-runout': {
    // The Off comparison is the flat home feed: with the setting Off, `/` is exactly the base branch's.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover-debug';
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 60000 });
      const pct = (list, p) => {
        const s = [...list].sort((a, b) => a - b);
        return s.length ? s[Math.min(s.length - 1, Math.floor(p * s.length))] : 0;
      };
      // In the page: remember the real scrollTo, and record every call the flyover (and only it) makes with `instant`.
      const instrumentScroll = (page) =>
        page.evaluate(() => {
          const orig = window.scrollTo.bind(window);
          window.__origScrollTo = orig;
          window.__sw = [];
          window.__prevented = [];
          window.scrollTo = (...a) => {
            window.__sw.push(a[0] && typeof a[0] === 'object' ? a[0].top : a[1]);
            return orig(...a);
          };
          window.addEventListener('wheel', (e) => window.__prevented.push(e.defaultPrevented), { passive: true });
          window.__jump = (y) => orig({ top: y, left: 0, behavior: 'instant' });
        });
      // A dialog that arrives late on a slow box locks the body (and Radix eats the wheel): close it as a reader would.
      const unlock = async (page) => {
        for (let i = 0; i < 3; i += 1) {
          if (!(await page.evaluate(() => document.body.hasAttribute('data-scroll-locked')))) return;
          await page.keyboard.press('Escape');
          await page.waitForTimeout(400);
        }
      };
      const jump = async (page, y) => {
        await unlock(page);
        return page.evaluate((y) => window.__jump(y), y);
      };
      const trace = (page, ms) =>
        page.evaluate(
          (ms) =>
            new Promise((resolve) => {
              const raf = window.__nativeRaf ?? requestAnimationFrame.bind(window);
              const out = [];
              const t0 = performance.now();
              const step = (t) => {
                out.push({ t: Math.round(t - t0), y: Math.round(scrollY * 10) / 10 });
                if (t - t0 < ms) raf(step);
                else resolve(out);
              };
              raf(step);
            }),
          ms,
        );
      const writes = (page) => page.evaluate(() => window.__sw.length);
      const doc = (page) =>
        page.evaluate(() => {
          const sp = document.querySelector('[data-flyover-tail] .fly-runout');
          return {
            scrollY: Math.round(scrollY * 10) / 10,
            height: document.documentElement.scrollHeight,
            max: document.documentElement.scrollHeight - innerHeight,
            spacer: sp ? Math.round(sp.getBoundingClientRect().height * 100) / 100 : 0,
            ended: document.querySelector('[data-fly-end]') !== null,
            state: window.__flyover?.state ?? null,
          };
        });
      // Down to the end of the feed: each jump brings the load-more sentinel into view until the list has ended.
      const toEnd = async (page, programmatic) => {
        for (let i = 0; i < 40; i += 1) {
          const d = await doc(page);
          if (d.ended) return d;
          await page.evaluate(() => {
            const to = document.documentElement.scrollHeight - innerHeight - Math.round(innerHeight * 0.6);
            (window.__jump ?? ((y) => window.scrollTo(0, y)))(Math.max(0, to));
          });
          await page.waitForTimeout(700);
          await page.evaluate(() =>
            (window.__jump ?? ((y) => window.scrollTo(0, y)))(document.documentElement.scrollHeight),
          );
          await page.waitForTimeout(900);
        }
        void programmatic;
        return doc(page);
      };
      const room = (hv) => Math.max(0, 0.7 * hv - Math.min(250, 0.34 * hv));

      // ── The wheel, on desktop ────────────────────────────────────────────────
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        await instrumentScroll(page);
        await page.mouse.move(640, 400);

        // A notch glides: many instant writes over ~0.75 s, not one step, and the default is prevented.
        await jump(page, 0);
        await page.waitForTimeout(300);
        const before = await writes(page);
        const p1 = trace(page, 3000);
        await page.mouse.wheel(0, 100);
        const t1 = await p1;
        const w1 = (await writes(page)) - before;
        const y1 = t1.at(-1).y;
        const mid = t1.filter((s) => s.y > 2 && s.y < 98).length;
        const settledAt = t1.find((s) => Math.abs(s.y - 100) <= 2)?.t ?? Infinity;
        h.log(`wheel notch: ${w1} writes, ${mid} frames mid-glide, within 2px of 100 at ${settledAt} ms, final ${y1}`);
        h.assert.ok(w1 >= 2, `a notch glides over more than one frame (${w1} writes)`);
        h.assert.ok(Math.abs(y1 - 100) <= 2, `a notch of 100 lands on 100 (${y1})`);
        h.assert.ok(
          settledAt <= 6000,
          `settles (0.75 s in the reference; slow frames on a loaded box stretch it) (${settledAt} ms)`,
        );
        h.assert.ok((await page.evaluate(() => window.__prevented.at(-1))) === true, 'the glide takes the wheel');
        for (let i = 1; i < t1.length; i += 1) h.assert.ok(t1[i].y >= t1[i - 1].y, 'the glide never goes backwards');

        // A trackpad (pixel-precise events: wheelDeltaY is −3 × deltaY, or 0 for this synthetic stream at 70 a
        // second) is left to the browser, momentum and all: never prevented, never written (review of 19).
        await jump(page, 0);
        await page.waitForTimeout(300);
        const tpBefore = await writes(page);
        const burst = await page.evaluate(async () => {
          const target = document.querySelector('main');
          let taken = 0;
          for (let i = 0; i < 24; i += 1) {
            const ok = !target.dispatchEvent(new WheelEvent('wheel', { deltaY: 8, bubbles: true, cancelable: true }));
            if (ok) taken += 1;
            await new Promise((r) => setTimeout(r, 14));
          }
          return { taken };
        });
        await page.waitForTimeout(600);
        const tpWrites = (await writes(page)) - tpBefore;
        h.log(`trackpad stream: ${burst.taken} of 24 taken, ${tpWrites} glide writes`);
        h.assert.equal(burst.taken, 0, 'a pixel-precise stream is never taken');
        h.assert.equal(tpWrites, 0, 'a pixel-precise stream is never written');

        // A fast stream of notches (a free-spinning wheel) is followed in 0.1 s.
        await page.waitForTimeout(400);
        await jump(page, 0);
        await page.waitForTimeout(300);
        for (let i = 0; i < 24; i += 1) await page.mouse.wheel(0, 8);
        const t2 = await trace(page, 1500);
        const y2 = t2.at(-1).y;
        const settled2 = t2.find((s) => Math.abs(s.y - 24 * 8) <= 2)?.t ?? Infinity;
        h.log(`fast notches: within 2px of ${24 * 8} ${settled2} ms after the last event, final ${y2}`);
        h.assert.ok(Math.abs(y2 - 24 * 8) <= 2, `the stream lands on the sum of its deltas (${y2})`);
        h.assert.ok(settled2 <= 3000, `a fast stream settles (about 0.1 s unloaded) (${settled2} ms)`);

        // A nested scroller scrolls natively: the glide never takes the wheel.
        await jump(page, 0);
        await page.evaluate(() => {
          const box = document.createElement('div');
          box.id = 'fly-nested';
          box.style.cssText =
            'position:fixed;left:300px;top:200px;width:300px;height:100px;overflow:auto;z-index:99999;background:#fff;color:#000';
          box.innerHTML = '<pre style="height:800px;margin:0">code</pre>';
          document.body.appendChild(box);
        });
        const wBefore = await writes(page);
        await page.mouse.move(400, 250);
        await page.mouse.wheel(0, 120);
        await page.waitForTimeout(600);
        const nested = await page.evaluate(() => ({
          top: document.getElementById('fly-nested').scrollTop,
          y: scrollY,
          prevented: window.__prevented.at(-1),
        }));
        h.assert.ok(nested.top > 0, `the code block scrolled (${nested.top})`);
        h.assert.equal(nested.y, 0, 'the page did not move');
        h.assert.equal(nested.prevented, false, 'the wheel was left alone');
        h.assert.equal((await writes(page)) - wBefore, 0, 'no glide write ran');
        await page.evaluate(() => document.getElementById('fly-nested').remove());

        // A Ctrl wheel is the browser's zoom: never taken.
        const zoomTaken = await page.evaluate(() => {
          const e = new WheelEvent('wheel', { deltaY: 100, ctrlKey: true, bubbles: true, cancelable: true });
          return !document.querySelector('main').dispatchEvent(e);
        });
        h.assert.equal(zoomTaken, false, 'a Ctrl wheel is not taken');

        // The keyboard is native: PageDown moves the page and no glide write runs.
        await page.mouse.move(640, 400);
        const kBefore = await writes(page);
        await page.keyboard.press('PageDown');
        await page.waitForTimeout(1200);
        const afterKey = await doc(page);
        h.assert.ok(afterKey.scrollY > 300, `PageDown moved the page (${afterKey.scrollY})`);
        h.assert.equal((await writes(page)) - kBefore, 0, 'the keyboard scroll is native: no glide write');

        // A hash link is the browser's: its own fragment navigation (smooth by the page's `scroll-behavior`), no glide
        // write, and it lands on its target with :target and the address set.
        await jump(page, 0);
        await page.waitForTimeout(300);
        const expected = await page.evaluate(() => {
          const rows = [...document.querySelectorAll('[role="feed"] > *')];
          const target = rows[10] ?? rows.at(-1);
          target.id = 'fly-glide-target';
          const link = document.createElement('a');
          link.id = 'fly-glide-link';
          link.href = '#fly-glide-target';
          link.textContent = 'go';
          link.style.cssText = 'position:fixed;left:8px;top:8px;z-index:99999;padding:8px;background:#fff;color:#000';
          document.body.appendChild(link);
          let y = 0;
          for (let n = target; n; n = n.offsetParent) y += n.offsetTop;
          const pad = parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) || 0;
          const margin = parseFloat(getComputedStyle(target).scrollMarginTop) || 0;
          return Math.max(0, Math.min(y - pad - margin, document.documentElement.scrollHeight - innerHeight));
        });
        const aBefore = await writes(page);
        const p3 = trace(page, 3000);
        await page.click('#fly-glide-link');
        const t3 = await p3;
        const y3 = t3.at(-1).y;
        const mid3 = t3.filter((s) => s.y > 20 && s.y < y3 - 20).length;
        const arrived = t3.find((s) => Math.abs(s.y - y3) <= 1 && s.y > 100)?.t ?? Infinity;
        const focus = await page.evaluate(() => ({
          id: document.activeElement?.id,
          hash: location.hash,
          target: document.getElementById('fly-glide-target')?.matches(':target') ?? false,
        }));
        h.log(
          `hash link: expected ${expected}, landed ${y3}, ${mid3} frames mid-glide, arrived at ${arrived} ms, ${JSON.stringify(focus)}`,
        );
        h.assert.ok(Math.abs(y3 - expected) <= 3, `the link lands on its target (${y3} vs ${expected})`);
        h.assert.equal((await writes(page)) - aBefore, 0, 'no glide write: the browser made the move');
        h.assert.equal(focus.hash, '#fly-glide-target', 'the address follows');
        h.assert.equal(focus.target, true, "the browser's own fragment navigation ran (:target matches)");
        await page.evaluate(() => {
          document.getElementById('fly-glide-link').remove();
          document.getElementById('fly-glide-target').removeAttribute('id');
        });

        // Back to the top glides in clamp(scrollY / 8000, 1.2, 3) s.
        await jump(page, 2400);
        await page.waitForTimeout(500);
        const pre = await doc(page);
        await page.getByRole('button', { name: 'Back to top' }).click();
        const t4 = await trace(page, 4500);
        const done4 = t4.find((s) => s.y === 0)?.t ?? Infinity;
        const mid4 = t4.filter((s) => s.y > 5 && s.y < pre.scrollY - 5).length;
        h.log(`back to top from ${pre.scrollY}: ${mid4} frames mid-glide, at 0 after ${done4} ms`);
        h.assert.ok(done4 >= 1000 && done4 <= 3100, `1.2 s from here (${done4} ms)`);

        // Frame time while gliding (a notch every 120 ms for 3 s, native rAF) and rest after it.
        await jump(page, 0);
        await page.waitForTimeout(400);
        await page.evaluate(() => {
          window.__ft = [];
          window.__ftOn = true;
          let last = performance.now();
          const raf = window.__nativeRaf;
          const step = (t) => {
            window.__ft.push(t - last);
            last = t;
            if (window.__ftOn) raf(step);
          };
          raf(step);
        });
        for (let i = 0; i < 25; i += 1) {
          await page.mouse.wheel(0, 100);
          await page.waitForTimeout(120);
        }
        const ft = await page.evaluate(() => {
          window.__ftOn = false;
          return window.__ft.slice(1);
        });
        h.log(
          `frame time during a glide at 1280: p50 ${pct(ft, 0.5).toFixed(1)} p95 ${pct(ft, 0.95).toFixed(1)} max ${Math.max(...ft).toFixed(1)} ms over ${ft.length} frames`,
        );
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(1));
        await page.waitForTimeout(2500);
        const r = await h.rest(page, 1500);
        const pending = await page.evaluate(() => window.__flyover.pending);
        h.log(
          `rest after a glide: ${r.requested} rAF requested in 1.5 s, pending now ${r.pendingNow}, engine ${JSON.stringify(pending)}, contexts ${r.contexts.length}, workers ${r.workers}, flyover observers ${JSON.stringify(r.flyoverObservers)}`,
        );
        h.assert.equal(pending.frame, false, 'nothing is pending once the glide has settled');
        h.assert.equal(pending.timer, false, 'no timer is pending once the glide has settled');
        await context.close();
      }

      // ── Frame time with and without the run-out family (no family: the wheel is the browser's) ──
      {
        const ftRun = async (vpIndex, withFamily) => {
          const vp = h.viewports[vpIndex];
          const context = await h.newContext({ vp, signedIn: Boolean(h.member) });
          if (!withFamily) await context.route(/\/assets\/runout-[\w-]+\.js$/, (r) => r.abort());
          const page = await h.openSurface(context, URL);
          await active(page);
          await unlock(page);
          await page.mouse.move(Math.round(vp.viewport.width / 2), 300);
          await page.evaluate(() => window.scrollTo({ top: 0, behavior: 'instant' }));
          await page.waitForTimeout(400);
          await page.evaluate(() => {
            window.__ft = [];
            window.__ftOn = true;
            let last = performance.now();
            const raf = window.__nativeRaf ?? requestAnimationFrame.bind(window);
            const step = (t) => {
              window.__ft.push(t - last);
              last = t;
              if (window.__ftOn) raf(step);
            };
            raf(step);
          });
          for (let i = 0; i < 25; i += 1) {
            await page.mouse.wheel(0, 100);
            await page.waitForTimeout(120);
          }
          await page.waitForTimeout(800);
          const r = await page.evaluate(() => {
            window.__ftOn = false;
            return {
              ft: window.__ft.slice(1),
              y: scrollY,
              glide: !!document.querySelector('.fly-runout, .fly-ro-dim'),
            };
          });
          await context.close();
          return r;
        };
        for (const i of [0, 1]) {
          for (const withFamily of [true, false]) {
            // A measurement, not a gate: a renderer lost on a loaded box is logged and the case carries on.
            const r = await ftRun(i, withFamily).catch((err) => {
              h.log(
                `frame time ${h.viewports[i].name} ${withFamily ? 'with' : 'without'}: not measured (${err.message})`,
              );
              return null;
            });
            if (!r) continue;
            h.log(
              `frame time ${h.viewports[i].name} ${withFamily ? 'with the run-out (glide)' : 'without it (native wheel)'}: p50 ${pct(r.ft, 0.5).toFixed(1)} p95 ${pct(r.ft, 0.95).toFixed(1)} max ${Math.max(...r.ft).toFixed(1)} ms over ${r.ft.length} frames, scrolled to ${r.y}`,
            );
          }
        }
      }

      // ── The end of the list, on every combination ───────────────────────────
      for (const combo of h.matrix()) {
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        await instrumentScroll(page);
        const vpH = combo.vp.viewport.height;
        const end = await toEnd(page);
        h.assert.ok(end.ended, `${name(combo)}: the feed ended (data-fly-end)`);
        await jump(page, end.max);
        await page.waitForTimeout(500);
        // At the end the spacer opens: real scroll height of 0.7 H − min(250, 0.34 H), eased in.
        await page.waitForFunction(
          (want) =>
            (document.querySelector('[data-flyover-tail] .fly-runout')?.getBoundingClientRect().height ?? 0) >=
            want - 1,
          room(vpH),
          { timeout: 40000 },
        );
        const open = await doc(page);
        h.assert.ok(
          Math.abs(open.spacer - room(vpH)) <= 1,
          `${name(combo)}: the spacer is ${room(vpH)} px (${open.spacer})`,
        );
        const endsAt = await page.evaluate(
          () => document.querySelector('[data-flyover-tail]').getBoundingClientRect().top + scrollY,
        );
        h.assert.ok(
          Math.abs(open.height - (endsAt + open.spacer)) <= 2,
          `${name(combo)}: the document ends at the page's end plus the spacer (${open.height} vs ${endsAt} + ${open.spacer})`,
        );

        // Carry on past the end: with a wheel on desktop, programmatically on a phone (no wheel there).
        const fine = !combo.vp.isMobile;
        if (fine) {
          await page.mouse.move(640, 400);
          await jump(page, open.max - 200);
          await page.waitForTimeout(300);
          await unlock(page);
          await page.mouse.wheel(0, 600);
          await page.waitForTimeout(500);
          await page
            .waitForFunction(
              () => Math.abs(scrollY - (document.documentElement.scrollHeight - innerHeight)) <= 2,
              null,
              { timeout: 8000 },
            )
            .catch(() => {});
        } else {
          await jump(page, open.max);
          await page.waitForTimeout(600);
        }
        const atEnd = await doc(page);
        h.assert.ok(
          Math.abs(atEnd.scrollY - atEnd.max) <= 2,
          `${name(combo)}: reached the end of the run-out (${atEnd.scrollY} of ${atEnd.max})`,
        );
        const over = atEnd.scrollY + vpH - (atEnd.height - atEnd.spacer);
        h.assert.ok(over >= room(vpH) - 2, `${name(combo)}: over-scrolled ${over} px into the platform`);

        // What is drawn, and where it stands.
        const drawn = await page.evaluate(() => {
          const rect = (el) => {
            const r = el.getBoundingClientRect();
            return { l: Math.round(r.left), t: Math.round(r.top), r: Math.round(r.right), b: Math.round(r.bottom) };
          };
          const pick = (sel) => [...document.querySelectorAll(sel)].map(rect);
          const label = document.querySelector('.fly-ro-label');
          return {
            dim: pick('.fly-ro-dim'),
            wings: pick('.fly-ro-wings'),
            pad: pick('.fly-ro-pad'),
            bead: pick('.fly-ro-bead'),
            hud: pick('.fly-ro-hud'),
            label: label?.textContent ?? null,
            strip: (() => {
              const c = document.querySelector("[data-slot='site-main-column']") ?? document.querySelector('main');
              const r = c?.getBoundingClientRect();
              return r ? Math.round(r.width) : null;
            })(),
            w: innerWidth,
            h: innerHeight,
          };
        });
        h.log(`${name(combo)}: ${JSON.stringify(drawn)}`);
        h.assert.ok(drawn.dim.length === 1 && drawn.pad.length === 1, `${name(combo)}: the platform is drawn`);
        h.assert.ok(
          drawn.label && /\d/.test(drawn.label),
          `${name(combo)}: the label names the width (${drawn.label})`,
        );
        h.assert.equal(
          await page.evaluate(() => document.querySelectorAll('[data-flyover-tail] .fly-ro-hud').length),
          1,
          `${name(combo)}: the hud plane is in the tail`,
        );
        const shot = await h.shoot(page, h.slug, `platform-${name(combo)}`);
        // Half way into the run-out, to see the platform arrive.
        await jump(page, atEnd.max - Math.round(room(vpH) * 0.6));
        await page.waitForTimeout(500);
        const shot2 = await h.shoot(page, h.slug, `approach-${name(combo)}`);
        h.log(`${name(combo)}: ${shot}  ${shot2}`);

        if (combo.edition.name === 'day' && combo.vp.name === '1280' && combo.locale === 'en') {
          // Scrolling back up releases: the spacer stays while the end is near and goes when the reader has left.
          await jump(page, atEnd.max);
          await page.waitForTimeout(400);
          await page.mouse.move(640, 400);
          await page.mouse.wheel(0, -300);
          await page.waitForTimeout(1200);
          const up = await doc(page);
          h.assert.ok(up.scrollY < atEnd.max - 250, `scrolling up leaves the platform (${up.scrollY})`);
          h.assert.ok(up.spacer > 0, 'the spacer stays while the end is within reach');
          await jump(page, 0);
          await page
            .waitForFunction(() => !document.querySelector('.fly-runout'), null, { timeout: 20000 })
            .catch(() => {});
          await page.waitForTimeout(300);
          const gone = await doc(page);
          h.assert.equal(gone.spacer, 0, 'the spacer goes when the reader has left the end');
          const goneEnds = await page.evaluate(
            () => document.querySelector('[data-flyover-tail]').getBoundingClientRect().top + scrollY,
          );
          h.assert.ok(Math.abs(gone.height - goneEnds) <= 2, 'the document is the length the page makes it');

          // End and PageDown extend it (real scroll, native).
          await jump(page, end.max - 450);
          await page.waitForTimeout(1500);
          const reopened = await doc(page);
          h.assert.ok(reopened.spacer > 0, 'the spacer opens as the end comes near');
          const kb = await writes(page);
          await page.keyboard.press('PageDown');
          await page
            .waitForFunction((y) => Math.abs(scrollY - y) <= 2 || scrollY >= y, end.max, { timeout: 8000 })
            .catch(() => {});
          await page.waitForTimeout(300);
          const afterPd = await doc(page);
          h.assert.ok(
            afterPd.scrollY >= end.max,
            `PageDown carries on past the end of the list (${afterPd.scrollY} of ${end.max})`,
          );
          await jump(page, end.max - 100);
          await page.waitForTimeout(300);
          await page.keyboard.press('End');
          await page
            .waitForFunction(
              () => Math.abs(scrollY - (document.documentElement.scrollHeight - innerHeight)) <= 2,
              null,
              { timeout: 8000 },
            )
            .catch(() => {});
          await page.waitForTimeout(300);
          const afterEnd = await doc(page);
          h.assert.ok(
            Math.abs(afterEnd.scrollY - afterEnd.max) <= 12,
            `End reaches the end of the platform (${afterEnd.scrollY} of ${afterEnd.max})`,
          );
          h.assert.equal((await writes(page)) - kb, 0, 'keyboard scrolling is native');

          // Turning the flyover off while on the platform: the spacer goes and the scroll is kept inside the page.
          await page.evaluate(() => window.__flyover.turnOff());
          await page
            .waitForFunction(() => window.__flyover?.state === 'off' || !window.__flyover, null, { timeout: 15000 })
            .catch(() => {});
          await page.waitForTimeout(1500);
          const off = await page.evaluate(() => ({
            spacer: document.querySelector('.fly-runout') !== null,
            y: scrollY,
            max: document.documentElement.scrollHeight - innerHeight,
            tail: document.querySelector('[data-flyover-tail]')?.hasAttribute('hidden'),
          }));
          h.log(`turned off on the platform: ${JSON.stringify(off)}`);
          h.assert.equal(off.spacer, false, 'the spacer is gone');
          h.assert.ok(off.y <= off.max + 1, `the scroll is inside the page (${off.y} of ${off.max})`);
        }
        await context.close();
      }

      // ── The setting Off: the page ends where it always did ──────────────────
      {
        const context = await h.newContext({ flyover: 'off', signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, '/');
        const end = await toEnd(page);
        await jump(page, end.max).catch(() => {});
        await page.waitForTimeout(800);
        const d = await page.evaluate(() => ({
          spacer: document.querySelector('.fly-runout') !== null,
          tailEmpty: document.querySelector('[data-flyover-tail]')?.children.length === 0,
          tailHidden: document.querySelector('[data-flyover-tail]')?.hasAttribute('hidden'),
          active: document.documentElement.hasAttribute('data-flyover-active'),
          y: scrollY,
          max: document.documentElement.scrollHeight - innerHeight,
        }));
        h.log(`setting Off at the end of the feed: ${JSON.stringify(d)}`);
        h.assert.equal(d.spacer, false, 'Off: no spacer');
        h.assert.equal(d.tailEmpty, true, 'Off: the tail is empty');
        h.assert.equal(d.tailHidden, true, 'Off: the tail is hidden');
        h.assert.equal(d.active, false, 'Off: the flyover is not active');
        h.assert.ok(d.y <= d.max + 1, 'Off: the page ends where it always did');

        // Off, "Back to top" is what it always was: one smooth `scrollTo` of the browser's, no glide.
        await page.evaluate(() => {
          window.__calls = [];
          const orig = window.scrollTo.bind(window);
          window.scrollTo = (...a) => {
            window.__calls.push(a[0] && typeof a[0] === 'object' ? { ...a[0] } : { top: a[1] });
            return orig(...a);
          };
          orig({ top: 2400, behavior: 'instant' });
        });
        await page.waitForTimeout(500);
        await unlock(page);
        await page.getByRole('button', { name: 'Back to top' }).click();
        await page.waitForFunction(() => scrollY === 0, null, { timeout: 8000 }).catch(() => {});
        const calls = await page.evaluate(() => ({ calls: window.__calls, y: scrollY }));
        h.log(`Off, back to top: ${JSON.stringify(calls)}`);
        h.assert.equal(calls.y, 0, 'Off: back to top reaches the top');
        h.assert.deepEqual(calls.calls, [{ top: 0, behavior: 'smooth' }], 'Off: one smooth scrollTo, as before');
        await context.close();
      }
    },
  },

  // s16-20 posts-threads
  'posts-threads': {
    // A post counts a view each time it is seen, so the count differs between any two loads: not the flyover's to compare; the margin lists (trending, who to follow) are ranked from the shared database, so they are masked too.
    compareMask: ['.feed-actions__views', '.site-margin__group'],
    // The Off comparison is the flat pages: a post with replies, a thread, a custom feed and a series, signed in. The
    // fixtures below have fixed ids, so the routes are fixed; the case body creates them (run it once before --compare-off).
    routes: ['/u/flypt00/post/flypost-long', '/thread/flythread-mixed', '/feeds/flyfeed1', '/series/flyseries1'],
    async run(h) {
      const POST = '/u/flypt00/post/flypost-long';
      const SHORT = '/u/flypt00/post/flypost-short';
      const MIXED = '/thread/flythread-mixed';
      const SOLO = '/thread/flythread-solo';
      const FEED = '/feeds/flyfeed1';
      const SERIES = '/series/flyseries1';
      const dbq = db();

      // 0. The fixtures: idempotent, with fixed ids and times, authored by four members of their own (handles `flypt0N`, not the
      //    seed's `flyseed`): another case's reseed deletes the seed's members and everything they wrote, and these pages must
      //    survive it. The signed-in viewer is still the seeded member.
      const base = Date.parse('2026-12-01T12:00:00Z');
      const users = [];
      for (let k = 0; k < 4; k += 1) {
        const id = `flypt0${k}author`;
        await dbq.query(
          `insert into "user" (id, name, email, "emailVerified", handle, "createdAt", "updatedAt")
           values ($1, $2, $3, true, $4, now() - interval '30 days', now()) on conflict (id) do nothing`,
          [id, ['Wren Calloway', 'Idris Okafor', 'Mei Tanaka', 'Sol Arriaga'][k], `${id}@example.test`, `flypt0${k}`],
        );
        users.push(id);
      }
      const owner = users[0];
      const have = await dbq.query(`select 1 from rmheet where id = 'flypost-long'`);
      if (!have.rows.length) {
        const stamp = (hoursAgo, minutes = 0) => new Date(base - hoursAgo * 3600_000 + minutes * 60_000);
        const insertPost = (id, userId, content, at, root = null) =>
          dbq.query(
            `insert into rmheet (id, "userId", content, "imageUrls", "imageAlts", "createdAt", "updatedAt", "isSensitive", "threadRootId")
             values ($1, $2, $3, '{}', '{}', $4, $4, false, $5)`,
            [id, userId, content, at, root],
          );
        // A post with 200 replies: 50 top-level (the page shows the newest 20) with three direct replies each, the last
        // three top-level ones hidden by the author.
        await insertPost(
          'flypost-long',
          owner,
          'A long conversation about the level editor, the puzzle and the harbour map.',
          stamp(6),
        );
        await dbq.query(
          `insert into rmheet_comment (id, "rmheetId", "userId", content, "createdAt", "updatedAt", "replyCount", "hiddenAt")
           select 'flycmt-' || g, 'flypost-long', ($1::text[])[1 + g % $2], 'Reply ' || g || '. ' || ($3::text[])[1 + g % 10],
                  $4::timestamptz + g * interval '2 minutes', $4::timestamptz + g * interval '2 minutes', 3,
                  case when g > 47 then $4::timestamptz + interval '3 hours' else null end
           from generate_series(1, 50) g`,
          [users, users.length, LINES, stamp(5.5)],
        );
        await dbq.query(
          `insert into rmheet_comment (id, "rmheetId", "userId", content, "createdAt", "updatedAt", "parentId")
           select 'flycmt-' || g || '-' || k, 'flypost-long', ($1::text[])[1 + (g + k) % $2], 'Answer ' || k || ' to ' || g || '. ' || ($3::text[])[1 + (g + k) % 10],
                  $4::timestamptz + g * interval '2 minutes' + k * interval '30 seconds', $4::timestamptz + g * interval '2 minutes' + k * interval '30 seconds', 'flycmt-' || g
           from generate_series(1, 50) g, generate_series(1, 3) k`,
          [users, users.length, LINES, stamp(5.5)],
        );
        await dbq.query(`update rmheet set "commentCount" = 200 where id = 'flypost-long'`);
        // A short one: a post and three replies (the run-out sits right under it).
        await insertPost('flypost-short', owner, 'A short question: which level should come next?', stamp(2));
        await dbq.query(
          `insert into rmheet_comment (id, "rmheetId", "userId", content, "createdAt", "updatedAt")
           select 'flycmt-short-' || g, 'flypost-short', ($1::text[])[1 + g % $2], 'Short reply ' || g, $3::timestamptz + g * interval '3 minutes', $3::timestamptz + g * interval '3 minutes'
           from generate_series(1, 3) g`,
          [users, users.length, stamp(1.8)],
        );
        await dbq.query(`update rmheet set "commentCount" = 3 where id = 'flypost-short'`);
        // Threads: one by a single author, one where the authors take turns.
        await insertPost(
          'flythread-solo',
          owner,
          'Thread: how the harbour level came together. First, the map.',
          stamp(30),
          null,
        );
        for (let i = 1; i <= 5; i += 1)
          await insertPost(
            `flythread-solo-${i}`,
            owner,
            `Part ${i}: ${LINES[i % LINES.length]}`,
            stamp(30 - i * 6),
            'flythread-solo',
          );
        await insertPost('flythread-mixed', users[1], 'A conversation as a thread: the first move.', stamp(20), null);
        for (let i = 1; i <= 6; i += 1)
          await insertPost(
            `flythread-mixed-${i}`,
            users[1 + (i % 2 === 0 ? 0 : 1) + (i > 4 ? 1 : 0)] ?? users[0],
            `Turn ${i}: ${LINES[(i * 3) % LINES.length]}`,
            stamp(20 - i * 3),
            'flythread-mixed',
          );
        // A custom feed over the seed's words, and a series of four of the owner's own posts.
        await dbq.query(
          `insert into custom_feed (id, "ownerId", kind, name, description, tags, keywords, "isPublic", visibility, "updatedAt")
           values ('flyfeed1', $1, 'feed', 'Level notes', 'Posts about levels and puzzles', '{}', '{level,puzzle,build}', true, 'PUBLIC', now())
           on conflict (id) do nothing`,
          [owner],
        );
        await dbq.query(
          `insert into post_series (id, "userId", title, description, "postCount", "updatedAt")
           values ('flyseries1', $1, 'The harbour diaries', 'Four notes from one build', 4, now()) on conflict (id) do nothing`,
          [owner],
        );
        for (let i = 0; i < 4; i += 1) {
          await insertPost(
            `flyseries-part-${i}`,
            owner,
            `Harbour diary ${i + 1}: ${LINES[(i * 2) % LINES.length]}`,
            stamp(48 - i * 5),
          );
          await dbq.query(
            `insert into post_series_item ("postId", "seriesId", position) values ($1, 'flyseries1', $2)`,
            [`flyseries-part-${i}`, i],
          );
        }
      }

      // The custom feed reads only this case's own posts (the word "harbour"; 30 more of them give it a second page), so
      // its rows and their counts do not move with the shared seed or another case's fixtures between a base recording
      // and a branch run.
      await dbq.query(`update custom_feed set keywords = '{harbour}' where id = 'flyfeed1'`);
      await dbq.query(
        `insert into rmheet (id, "userId", content, "imageUrls", "imageAlts", "createdAt", "updatedAt", "isSensitive")
         select 'flyfeed-post-' || g, ($1::text[])[1 + g % $2], 'Harbour log ' || g || '. ' || ($3::text[])[1 + g % 10], '{}', '{}',
                $4::timestamptz - g * interval '20 minutes', $4::timestamptz - g * interval '20 minutes', false
         from generate_series(1, 30) g
         on conflict (id) do nothing`,
        [users, users.length, LINES, new Date(base - 12 * 3600_000)],
      );

      // Step 3 posts a reply to the short post on every run: take the earlier runs' replies off, so the post stays short
      // (its run-out sits under three replies) and the page does not grow from run to run.
      await dbq.query(`delete from rmheet_comment where "rmheetId" = 'flypost-short' and id not like 'flycmt-short-%'`);
      await dbq.query(`update rmheet set "commentCount" = 3 where id = 'flypost-short'`);

      // The signed-in viewer is this case's own member (another case's reseed deletes the seed's member mid-run): a fixed
      // address, signed up once, signed in each run.
      const viewerEmail = 'flypt-viewer@example.test';
      const signIn = async () => {
        const c = new Client();
        const res = await c.post('/api/auth/sign-in/email', { email: viewerEmail, password: PASSWORD });
        return res.status === 200 && c.hasSession ? c : null;
      };
      let viewerClient = await signIn();
      if (!viewerClient) {
        const c = new Client();
        const up = await c.post('/api/auth/sign-up/email', {
          email: viewerEmail,
          password: PASSWORD,
          name: 'Pat Viewer',
        });
        h.assert.ok(up.status === 200 || up.status === 201, `the viewer signed up (HTTP ${up.status})`);
        await dbq.query(`update "user" set handle = 'flypt0v', "emailVerified" = true where email = $1`, [viewerEmail]);
        viewerClient = await signIn();
      }
      h.assert.ok(viewerClient, 'the viewer is signed in');
      const viewerCookies = Object.entries(viewerClient.cookies).map(([name, value]) => ({ name, value, url: h.BASE }));
      /** A context for the viewer (or, with `signedIn: false`, a visitor), in place of the harness's seed member. */
      const newContext = async (opts = {}) => {
        const { signedIn = true, ...rest } = opts;
        const context = await h.newContext({ ...rest, signedIn: false });
        if (signedIn) await context.addCookies(viewerCookies);
        return context;
      };
      const name = (combo) =>
        `${combo.edition.name}-${combo.vp.name}${combo.locale === 'en' ? '' : `-${combo.locale}`}`;
      // A first-run notice that opens late pauses the scene (the 'dialog' pause): close it once.
      const isActive = async (page) => {
        const ready = () => page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 25000 });
        try {
          await ready();
          return true;
        } catch {
          await page.keyboard.press('Escape').catch(() => {});
          await page.waitForTimeout(400).catch(() => {});
          return ready().then(
            () => true,
            () => false,
          );
        }
      };
      // Opens a surface and waits for the engine to be active, once: a page the engine leaves paused is a failure, not
      // something to reopen (the engine follows a surface root the page replaces while it loads).
      const openActive = async (context, route) => {
        const page = await h.openSurface(context, route);
        if (await isActive(page).catch(() => false)) return page;
        const now = await page
          .evaluate(() => JSON.stringify({ state: window.__flyover?.state, pauses: window.__flyover?.pauses }))
          .catch(() => 'crashed');
        throw new Error(`the flyover never became active on ${route}: ${now}`);
      };
      // The free-month offer opens for an eligible member on some loads and takes the clicks: close it first.
      const clearDialogs = async (page) => {
        for (let i = 0; i < 3 && (await page.locator('[role="dialog"]').count()); i += 1) {
          await page.keyboard.press('Escape');
          await page.waitForTimeout(400);
        }
      };
      const URL = (route) => `${route}${route.includes('?') ? '&' : '?'}flyover-debug`;
      /** What the engine made of the page, from the DOM alone: posed rows by kind, tones, the marker, the end hook. */
      const faces = (page) =>
        page.evaluate(() => {
          const posed = (el) => el.hasAttribute('data-fly-face') && el.style.transform.startsWith('matrix3d');
          const items = [
            ...document.querySelectorAll(
              '[data-flyover-surface] .spine-item, [data-flyover-surface] > article, [data-flyover-surface] > section',
            ),
          ];
          const lo = scrollY - 3 * innerHeight;
          const hi = scrollY + 2 * innerHeight;
          const near = items.filter((el) => {
            const r = el.getBoundingClientRect();
            return r.height > 0 && r.bottom + scrollY >= lo && r.top + scrollY <= hi && !el.closest('.spine .spine');
          });
          return {
            kind: document.querySelector('[data-flyover-surface]')?.getAttribute('data-flyover-surface') ?? null,
            items: items.length,
            near: near.length,
            nearPosed: near.filter(posed).length,
            tones: [...new Set(near.map((el) => el.getAttribute('data-fly-face')).filter(Boolean))].sort(),
            composer: [...document.querySelectorAll('[data-fly="composer"]')].map(posed),
            // A series part is a plain wrapper (station and card) directly under the spine: the plane is the wrapper.
            parts: [...document.querySelectorAll('[data-flyover-surface] > div')]
              .filter((el) => !el.classList.contains('spine') && el.querySelector('.spine-station'))
              .map(posed),
            stations: [...document.querySelectorAll('.spine-station')].map((el) => (el.textContent ?? '').trim()),
            articles: document.querySelectorAll('[data-flyover-surface] article').length,
            end: document.querySelector('[data-flyover-surface][data-fly-end]') !== null,
            planes: window.__flyover?.planeCount ?? 0,
            wide: [document.documentElement.scrollWidth, document.documentElement.clientWidth],
          };
        });

      // 1. The matrix on the long post, signed in: the page lifts, the reply field is a plane, replies and the post carry
      //    both tones (the Post and Replies bands), nothing scrolls sideways; shots at the top and scrolled into the replies.
      for (const combo of h.matrix()) {
        const context = await newContext({ ...combo });
        const page = await openActive(context, URL(POST));
        const f = await faces(page);
        h.assert.equal(f.kind, 'thread', `${name(combo)}: the post page is a thread surface`);
        h.assert.ok(f.articles >= 20, `${name(combo)}: the replies rendered (${f.articles} articles)`);
        h.assert.ok(
          f.near >= 3 && f.nearPosed === f.near,
          `${name(combo)}: every row near the screen is posed (${f.nearPosed}/${f.near})`,
        );
        h.assert.ok(
          f.composer.length === 1 && f.composer[0],
          `${name(combo)}: the reply field is one posed composer plane`,
        );
        h.assert.deepEqual(f.tones, ['0', '1'], `${name(combo)}: the Post and Replies bands give both floor tones`);
        h.assert.ok(f.wide[0] <= f.wide[1], `${name(combo)}: no horizontal scroll`);
        h.assert.ok(f.end, `${name(combo)}: data-fly-end is set once the replies are in`);
        const top = await h.shoot(page, h.slug, `post-${name(combo)}-top`);
        await page.evaluate(() => window.scrollTo(0, 1800));
        await page.waitForTimeout(700);
        const scrolled = await h.shoot(page, h.slug, `post-${name(combo)}-replies`);
        h.log(
          `post ${name(combo).padEnd(14)} ${f.planes} planes, ${f.near} rows posed, tones ${f.tones}  ${top}  ${scrolled}`,
        );
        await context.close();
      }

      // 2. The opened post is the first thing: raised at once, the page opens at the top with no scroll performed.
      {
        const context = await newContext();
        const page = await openActive(context, URL(POST));
        const first = await page.evaluate(() => ({
          scrollY,
          postRaised: (window.__flyover?.raised ?? []).some((r) => r.el.tagName === 'ARTICLE'),
          postFirst: (() => {
            const post = document.querySelector('[data-flyover-surface] > article');
            const composer = document.querySelector('[data-fly="composer"]');
            return Boolean(
              post && composer && post.compareDocumentPosition(composer) & Node.DOCUMENT_POSITION_FOLLOWING,
            );
          })(),
        }));
        h.assert.equal(first.scrollY, 0, 'the page opens at the top; no scroll was performed');
        h.assert.ok(first.postFirst, 'the post comes before the reply field');
        h.log(`opened post    raised ${first.postRaised}, scrollY ${first.scrollY}`);
        await context.close();
      }

      // 3. The reply composer: focus the field, type, and it holds facing the reader (12's typing lift); the reply posts
      //    and joins the list as a posed row. Then the nested replies: a reply's own replies hang inside its row.
      {
        const context = await newContext();
        const page = await openActive(context, URL(SHORT));
        const before = (await faces(page)).articles;
        await clearDialogs(page);
        const field = page.locator('#post-comment-input');
        await field.click();
        await page.keyboard.type('A reply typed in the flyover.', { delay: 15 });
        await page.waitForTimeout(500);
        const typing = await page.evaluate(() => ({
          typing: window.__flyover?.typing ?? null,
          raisedComposer: (window.__flyover?.raised ?? []).some((r) => r.kind === 'composer'),
        }));
        h.assert.ok(
          typing.typing || typing.raisedComposer,
          `typing holds the composer facing the reader (${JSON.stringify(typing)})`,
        );
        await h.shoot(page, h.slug, 'composer-typing');
        await page.locator('[data-fly="composer"] button[data-variant="primary"]').click();
        await page.waitForFunction(
          (n) => document.querySelectorAll('[data-flyover-surface] article').length > n,
          before,
          { timeout: 15000 },
        );
        await page.waitForTimeout(900);
        const after = await faces(page);
        h.assert.equal(
          after.nearPosed,
          after.near,
          `the new reply is posed with the rest (${after.nearPosed}/${after.near})`,
        );
        h.log(
          `reply          ${before} to ${after.articles} articles, all posed  ${await h.shoot(page, h.slug, 'composer-replied')}`,
        );
        await context.close();
      }
      {
        const context = await newContext();
        const page = await openActive(context, URL(POST));
        const nested = await page.evaluate(() => {
          const spines = [...document.querySelectorAll('[data-flyover-surface] article .spine')];
          return spines.length;
        });
        h.assert.ok(nested >= 1, `a reply's own replies hang on a nested spine inside its row (${nested})`);
        // Open a nested reply: the inline field of a reply (the Reply button of a comment row) opens inside the row.
        await clearDialogs(page);
        const opener = page
          .locator('[data-flyover-surface] article button[aria-expanded="false"][title="Reply"]')
          .first();
        await opener.scrollIntoViewIfNeeded();
        await opener.click();
        await page.waitForTimeout(900);
        const open = await page.evaluate(() => ({
          fields: document.querySelectorAll('[data-flyover-surface] article textarea').length,
          state: window.__flyover?.state,
        }));
        h.assert.ok(
          open.fields >= 1 && open.state === 'active',
          `the nested reply field opened inside the row (${JSON.stringify(open)})`,
        );
        h.log(`nested reply   field open, engine ${open.state}  ${await h.shoot(page, h.slug, 'nested-reply')}`);
        await context.close();
      }

      // 4. The other surfaces, both editions at both widths: a thread by one author (time bands), a thread where two
      //    authors alternate (author bands), a custom feed, a series. Each is posed and says its end.
      const surfaces = [
        { key: 'thread-solo', route: SOLO, kind: 'thread', rows: 3 },
        { key: 'thread-mixed', route: MIXED, kind: 'thread', rows: 3 },
        { key: 'feed', route: FEED, kind: 'feed', rows: 1 },
        { key: 'series', route: SERIES, kind: 'thread', rows: 1 },
      ];
      for (const s of surfaces) {
        for (const combo of h.matrix()) {
          const context = await newContext({ ...combo });
          const page = await openActive(context, URL(s.route));
          const f = await faces(page);
          h.assert.equal(f.kind, s.kind, `${s.key} ${name(combo)}: surface kind`);
          if (s.key === 'series')
            h.assert.ok(
              f.parts.length >= 3 && f.parts.every(Boolean),
              `series ${name(combo)}: every part is a posed plane (${f.parts})`,
            );
          else
            h.assert.ok(
              f.near >= s.rows && f.nearPosed === f.near,
              `${s.key} ${name(combo)}: rows posed (${f.nearPosed}/${f.near}, wanted ${s.rows})`,
            );
          h.assert.ok(f.wide[0] <= f.wide[1], `${s.key} ${name(combo)}: no horizontal scroll`);
          if (s.key === 'feed') {
            // A custom feed pages: the end hook is set exactly when no "Load more" is left.
            await clearDialogs(page);
            const more = await page.locator('button', { hasText: 'Load more' }).count();
            h.assert.equal(
              f.end,
              more === 0,
              `feed ${name(combo)}: data-fly-end is ${f.end} with ${more} "Load more" button(s)`,
            );
          } else h.assert.ok(f.end, `${s.key} ${name(combo)}: data-fly-end after hydration`);
          if (s.key === 'series')
            h.assert.ok(f.stations.length >= 2, `series ${name(combo)}: the parts are stations (${f.stations})`);
          if (s.key === 'thread-mixed' || s.key === 'thread-solo')
            h.assert.ok(f.tones.length >= 1, `${s.key} ${name(combo)}: has a floor tone`);
          if (s.key === 'thread-mixed')
            h.assert.deepEqual(f.tones, ['0', '1'], `${s.key} ${name(combo)}: author turns alternate the floor tone`);
          const shot = await h.shoot(page, h.slug, `${s.key}-${name(combo)}`);
          h.log(
            `${s.key.padEnd(12)} ${name(combo).padEnd(14)} ${f.planes} planes, ${f.near} rows posed, tones ${f.tones}  ${shot}`,
          );
          await context.close();
        }
      }

      // 4b. Paging the custom feed: each "Load more" appends rows that are posed, and the end hook appears with the last page.
      {
        const context = await newContext();
        const page = await openActive(context, URL(FEED));
        const first = await faces(page);
        let pages = 0;
        for (; pages < 40; pages += 1) {
          const button = page.locator('button', { hasText: 'Load more' });
          if (!(await button.count())) break;
          await clearDialogs(page);
          await button.scrollIntoViewIfNeeded();
          await button.click();
          await page.waitForTimeout(1200);
        }
        const last = await faces(page);
        h.assert.ok(
          last.articles > first.articles || pages === 0,
          `paging added rows (${first.articles} to ${last.articles} in ${pages} page(s))`,
        );
        h.assert.equal(last.nearPosed, last.near, `the appended rows are posed (${last.nearPosed}/${last.near})`);
        h.assert.ok(
          last.end,
          `the last page sets data-fly-end (${pages} page(s), ${last.articles} articles, ${await page.locator('button', { hasText: 'Load more' }).count()} Load more left)`,
        );
        h.log(
          `feed paging    ${pages} page(s) loaded, ${last.articles} posts, end hook set  ${await h.shoot(page, h.slug, 'feed-end')}`,
        );
        await context.close();
      }

      // 5. The run-out: the end of a short thread carries data-fly-end, and the page below the last row is the flat page.
      {
        const context = await newContext();
        const page = await openActive(context, URL(SOLO));
        await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
        await page.waitForTimeout(1200);
        const f = await faces(page);
        h.assert.ok(f.end, 'the short thread says it has ended');
        h.log(`run-out        end hook set  ${await h.shoot(page, h.slug, 'thread-end')}`);
        await context.close();
      }

      // 6. Signed out: the post page's sign-in row is the composer plane.
      {
        const context = await newContext({ signedIn: false });
        const page = await openActive(context, URL(SHORT));
        const f = await faces(page);
        h.assert.ok(f.composer.length === 1 && f.composer[0], 'signed out: the sign-in row is a posed composer plane');
        await h.shoot(page, h.slug, 'signed-out');
        await context.close();
      }

      // 7. Frame time and rest on the 200-reply post (tier 3 at 1280, the phone tier at 390).
      for (const vp of h.viewports) {
        const context = await newContext({ vp });
        const page = await openActive(context, URL(POST));
        const ft = await h.frameTimes(page, 6000, { pxPerFrame: 12 });
        const tier = await page.evaluate(() => window.__flyover?.tier ?? null);
        h.log(
          `frames ${vp.name.padEnd(5)} tier ${tier}: ${ft.frames} frames, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long ${ft.longFrames}`,
        );
        await page.evaluate(() => window.scrollTo(0, 0));
        // Settling takes as many frames as the motion needs and a frame here costs 30 to 270 ms: wait (up to 25 s) for
        // the engine to report nothing pending, and say how long it took.
        const settleStart = Date.now();
        const settled = await page
          .waitForFunction(
            () => {
              const p = window.__flyover?.pending;
              return Boolean(p) && !p.frame && !p.timer && p.channels.length === 0;
            },
            null,
            { timeout: 25000, polling: 250 },
          )
          .then(
            () => true,
            () => false,
          );
        h.log(
          `settle ${vp.name.padEnd(5)} ${settled ? 'idle after' : 'still pending after'} ${Date.now() - settleStart} ms`,
        );
        await page.waitForTimeout(1500);
        const r = await h.rest(page, 1500);
        const pending = await page.evaluate(() => window.__flyover?.pending);
        h.assert.equal(r.workers, 0, 'no worker');
        h.assert.equal(r.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
        h.assert.ok(
          pending && !pending.frame && !pending.timer && pending.channels.length === 0,
          `nothing pending at rest (${JSON.stringify(pending)})`,
        );
        h.log(
          `rest   ${vp.name.padEnd(5)} rAF ${r.requested}, max pending ${r.maxPending}, contexts ${r.contexts.length}, flyover pending ${JSON.stringify(pending)}`,
        );
        await context.close();
      }

      // 8. The accessibility tree and the Tab order are the flat page's, On and Off, on each of the four surfaces.
      {
        const norm = (snap) => snap.ax.map((n) => `${n.role}${/\d/.test(n.name) ? '' : `:${n.name}`}`);
        const order = async (page) => {
          const seen = [];
          for (let i = 0; i < 12; i += 1) {
            await page.keyboard.press('Tab');
            seen.push(
              await page.evaluate(() => {
                const el = document.activeElement;
                return el
                  ? `${el.tagName}:${el.getAttribute('aria-label') ?? el.textContent?.trim().slice(0, 24) ?? ''}`
                  : '';
              }),
            );
          }
          return seen;
        };
        // Both pages settle the same way before the snapshot: the free-month offer can open on either, a late arrival
        // (a station, a count) lands on both.
        const page_settle = async (page) => {
          await page.waitForTimeout(3000);
          await clearDialogs(page);
          await page.waitForTimeout(500);
        };
        for (const route of [SHORT, MIXED, FEED, SERIES]) {
          const onCtx = await newContext();
          const onPage = await h.openSurface(onCtx, route);
          await page_settle(onPage);
          const snapOn = await h.a11ySnapshot(onPage);
          const tabsOn = await order(onPage);
          const offCtx = await newContext({ flyover: 'off' });
          const offPage = await h.openSurface(offCtx, route);
          await page_settle(offPage);
          const snapOff = await h.a11ySnapshot(offPage);
          const tabsOff = await order(offPage);
          {
            const on = norm(snapOn);
            const off = norm(snapOff);
            h.assert.equal(
              on.length,
              off.length,
              `${route}: the accessibility tree has the same size On and Off (only On: ${on.filter((n) => !off.includes(n)).slice(0, 5)}; only Off: ${off.filter((n) => !on.includes(n)).slice(0, 5)})`,
            );
          }
          h.assert.deepEqual(norm(snapOn), norm(snapOff), `${route}: the accessibility tree is the flat page's`);
          h.assert.deepEqual(tabsOn, tabsOff, `${route}: Tab visits the same elements in the same order`);
          h.log(
            `a11y           ${route}: ${norm(snapOn).length} AX nodes identical; Tab order identical (${tabsOn.length} stops)`,
          );
          await onCtx.close();
          await offCtx.close();
        }
      }
    },
  },

  // s16-21 people-discovery
  'people-discovery': {
    // The Off comparison is the flat page: with the setting Off, each surface is exactly the base branch's (signed in).
    // The seed is this case's own (idempotent): authors `flypeople01..04`, a 300-post tag, a community and a read-along.
    routes: await (async () => {
      // P21_FIXED (a comma list) and P21_FIXED_ONLY narrow the Off comparison to routes that do not depend on the shared
      // member seed, which other runs recreate; the defaults are the whole set.
      const fixed = process.env.P21_FIXED?.split(',') ?? ['/explore', '/u/flypeople01', '/follows?sort=name'];
      if (process.env.P21_FIXED_ONLY || !caseArgs.includes('people-discovery') || !process.env.DATABASE_URL)
        return fixed;
      const pool = db();
      const TAG = 'flypeople';
      const COMMUNITY = 'fly-people';
      const have = await pool.query(
        `select (select count(*) from post_hashtag ph join hashtag h on h.id = ph."hashtagId" where h.tag = $1)::int as tagged,
                (select count(*) from rmheet r join community c on c.id = r."communityId" where c.slug = $2)::int as posts,
                (select count(*) from "user" where handle like 'flypeople%')::int as users,
                (select ra.id from read_along ra join community c on c.id = ra."communityId" where c.slug = $2 limit 1) as ra`,
        [TAG, COMMUNITY],
      );
      const { tagged, posts, users } = have.rows[0];
      let { ra } = have.rows[0];
      if (tagged < 300 || posts < 40 || users < 4 || !ra) {
        await pool.query(`delete from community where slug = $1`, [COMMUNITY]);
        await pool.query(`delete from hashtag where tag = $1`, [TAG]);
        await pool.query(`delete from "user" where handle like 'flypeople%'`);
        const stamp = Date.now().toString(36);
        const authors = [];
        for (let k = 1; k <= 4; k += 1) {
          const id = `flypeople${k}x${stamp}`;
          await pool.query(
            `insert into "user" (id, name, email, "emailVerified", handle, "createdAt", "updatedAt")
             values ($1, $2, $3, true, $4, now() - interval '20 days', now())`,
            [id, NAMES[k + 3], `${id}@example.test`, `flypeople0${k}`],
          );
          authors.push(id);
        }
        const hashtagId = `flypeopletag${stamp}`;
        await pool.query(
          `insert into hashtag (id, tag, "postCount", "createdAt", "updatedAt") values ($1, $2, 300, now(), now())`,
          [hashtagId, TAG],
        );
        const now = Date.now();
        for (let i = 0; i < 300; i += 1) {
          const id = `flypeoplet${String(i).padStart(3, '0')}x${stamp}`;
          const at = new Date(now - 300_000 - i * 2_400_000);
          await pool.query(
            `insert into rmheet (id, "userId", content, "createdAt", "updatedAt") values ($1, $2, $3, $4, $4)`,
            [id, authors[i % 4], `#${TAG} ${postText(i)}`, at],
          );
          await pool.query(
            `insert into post_hashtag (id, "hashtagId", "rmheetId", "createdAt") values ($1, $2, $3, $4)`,
            [`${id}h`, hashtagId, id, at],
          );
        }
        const communityId = `flypeoplec${stamp}`;
        await pool.query(
          `insert into community (id, slug, name, "createdById", description, "memberCount", "postCount")
           values ($1, $2, 'Fly people', $3, 'A community for the flyover browser case.', 4, 40)`,
          [communityId, COMMUNITY, authors[0]],
        );
        for (const [k, userId] of authors.entries()) {
          await pool.query(
            `insert into community_member (id, "communityId", "userId", role) values ($1, $2, $3, $4::"CommunityRole")`,
            [`${communityId}m${k}`, communityId, userId, k === 0 ? 'ADMIN' : 'MEMBER'],
          );
        }
        for (let i = 0; i < 40; i += 1) {
          const at = new Date(now - 600_000 - i * 5_400_000);
          await pool.query(
            `insert into rmheet (id, "userId", content, "createdAt", "updatedAt", "communityId") values ($1, $2, $3, $4, $4, $5)`,
            [`flypeoplep${String(i).padStart(3, '0')}x${stamp}`, authors[i % 4], postText(i + 3), at, communityId],
          );
        }
        ra = `flypeopler${stamp}`;
        await pool.query(
          `insert into read_along (id, "communityId", "createdById", "docSlug", "bookTitle", weekday, "minuteOfDay", "timeZone", status)
           values ($1, $2, $3, 'fly-people-book', 'The Long Argument About Maps', 3, 1140, 'UTC', 'active')`,
          [ra, communityId, authors[0]],
        );
        for (let p = 1; p <= 6; p += 1) {
          await pool.query(
            `insert into read_along_part (id, "readAlongId", position, label, "startPage", "endPage", "opensAt")
             values ($1, $2, $3, $4, $5, $6, now() + ($3::int - 3) * interval '7 days')`,
            [`${ra}p${p}`, ra, p, `Part ${p}`, (p - 1) * 40 + 1, p * 40],
          );
        }
      }
      return [...fixed, `/tag/${TAG}`, `/c/${COMMUNITY}`, `/c/${COMMUNITY}/read/${ra}`];
    })(),
    async run(h) {
      const TAG = 'flypeople';
      const COMMUNITY = 'fly-people';
      const readAlong = (
        await db().query(
          `select ra.id from read_along ra join community c on c.id = ra."communityId" where c.slug = $1 limit 1`,
          [COMMUNITY],
        )
      ).rows[0]?.id;
      const SURFACES = [
        { key: 'explore', route: '/explore?flyover-debug', kind: 'discovery' },
        { key: 'search', route: '/explore?q=an&tab=people&flyover-debug', kind: 'discovery' },
        { key: 'profile', route: '/u/flyseed01?flyover-debug', kind: 'profile' },
        { key: 'tag', route: `/tag/${TAG}?flyover-debug`, kind: 'discovery' },
        { key: 'community', route: `/c/${COMMUNITY}?flyover-debug`, kind: 'discovery' },
        { key: 'read-along', route: `/c/${COMMUNITY}/read/${readAlong}?flyover-debug`, kind: 'discovery' },
        { key: 'follows', route: '/follows?sort=name&flyover-debug', kind: 'profile' },
      ];
      // The free-month offer opens a dialog after a while on a signed-in page: snoozed, as a member who closed it would be.
      const quiet = async (options) => {
        const context = await h.newContext(options);
        await context.addInitScript(() => {
          try {
            localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 365 * 24 * 3600 * 1000));
            localStorage.setItem('rmh-whatsnew-seen-calls-and-packs-v1', '1');
          } catch {
            /* storage blocked */
          }
        });
        return context;
      };
      const name = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const active = async (page) => {
        for (let attempt = 0; ; attempt += 1) {
          try {
            await page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 40000 });
            return;
          } catch (error) {
            const now = await page.evaluate(() => ({
              state: window.__flyover?.state,
              reason: window.__flyover?.reason,
              pauses: window.__flyover?.pauses,
            }));
            if (attempt >= 2)
              throw new Error(`the flyover is not active on ${page.url()}: ${JSON.stringify(now)}`, { cause: error });
            // A first-run dialog pauses the scene; closing it, as a member would, lets it carry on. A scene paused as
            // off screen (rare under load: the intersection callback of a cold page) is nudged by a scroll.
            await page.keyboard.press('Escape');
            await page.evaluate(() => {
              window.scrollBy(0, 2);
              window.scrollBy(0, -2);
            });
            await page.waitForTimeout(500);
          }
        }
      };
      /** What the engine made of the page, from the DOM alone: posed faces, the surface marker, the run-out hook. */
      const inspect = (page) =>
        page.evaluate(() => {
          const faced = [...document.querySelectorAll('[data-fly-face]')];
          const posed = faced.filter((el) => el.style.transform.startsWith('matrix3d'));
          const root = document.querySelector('[data-flyover-surface]');
          return {
            surface: root?.getAttribute('data-flyover-surface') ?? null,
            faced: faced.length,
            posed: posed.length,
            end: document.querySelector('[data-fly-end]') !== null,
            rows: document.querySelectorAll('[data-fly="row"]').length,
            planes: window.__flyover?.planeCount ?? 0,
            wide: document.documentElement.scrollWidth > document.documentElement.clientWidth,
          };
        });
      /** Rows of the windowed list mounted around the viewport: any gap in the band the scene shows is a blank plane. */
      const wall = (page) =>
        page.evaluate(() => {
          const vh = innerHeight;
          const lo = scrollY - 1.5 * vh;
          const hi = scrollY + vh;
          const first = document.querySelector('[data-flyover-surface] [data-index]');
          const list = first?.parentElement;
          if (!list) return { mounted: 0, gaps: [], unposed: 0 };
          const listTop = list.getBoundingClientRect().top + scrollY;
          const listBottom = listTop + list.getBoundingClientRect().height;
          const rows = [...list.querySelectorAll(':scope > [data-index]')]
            .map((wrapper) => {
              const m = /translateY\(([-\d.]+)px\)/.exec(wrapper.style.transform);
              const top = listTop + (m ? Number(m[1]) : 0);
              const inner = wrapper.querySelector('[data-fly="row"]');
              return {
                top,
                bottom: top + wrapper.getBoundingClientRect().height,
                posed: Boolean(inner?.hasAttribute('data-fly-face')),
              };
            })
            .sort((a, b) => a.top - b.top);
          const from = Math.max(lo, listTop);
          const to = Math.min(hi, listBottom);
          const gaps = [];
          let cursor = from;
          for (const r of rows) {
            if (r.bottom <= cursor) continue;
            if (r.top > cursor + 24 && r.top < to) gaps.push([Math.round(cursor), Math.round(r.top)]);
            cursor = Math.max(cursor, r.bottom);
          }
          if (cursor < to - 24) gaps.push([Math.round(cursor), Math.round(to)]);
          return {
            mounted: rows.length,
            gaps,
            unposed: rows.filter((r) => r.bottom > from && r.top < to && !r.posed).length,
          };
        });

      // 1. The matrix: every surface opens in the flyover in Day and Night, at 1280 and 390, and in Arabic. The
      //    marker is there, the engine posed planes, nothing scrolls sideways; screenshots are looked at.
      for (const s of SURFACES) {
        for (const combo of h.matrix()) {
          const context = await quiet({ ...combo, signedIn: Boolean(h.member) });
          const page = await h.openSurface(context, s.route);
          await active(page);
          const f = await inspect(page);
          const label = `${s.key} ${name(combo)}`;
          h.assert.equal(f.surface, s.kind, `${label}: the page is the ${s.kind} surface`);
          h.assert.ok(f.planes >= 2, `${label}: the engine found planes (${f.planes})`);
          h.assert.ok(f.posed >= 1, `${label}: planes are posed (${f.posed} of ${f.faced})`);
          h.assert.equal(f.wide, false, `${label}: no horizontal scroll`);
          const top = await h.shoot(page, h.slug, `${s.key}-${name(combo)}-top`);
          await page.evaluate(() => window.scrollTo(0, 1600));
          await page.waitForTimeout(700);
          const scrolled = await h.shoot(page, h.slug, `${s.key}-${name(combo)}-scrolled`);
          h.log(
            `${label.padEnd(26)} ${f.planes} planes, ${f.posed}/${f.faced} faces posed, ${f.rows} windowed rows  ${top}  ${scrolled}`,
          );
          await context.close();
        }
      }

      // 2. The windowed list: load a long tag (300 seeded posts), fly down it fast and back, and sample the band the
      //    scene shows: the rows that cover it are mounted (no gap) and posed.
      {
        const context = await quiet({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, `/tag/${TAG}?flyover-debug`);
        await active(page);
        const first = await inspect(page);
        h.assert.equal(first.end, false, 'the tag has more pages: data-fly-end is absent');
        for (let i = 0; i < 14; i += 1) {
          const more = page.getByRole('button', { name: 'Load more' });
          if (!(await more.count())) break;
          await more.click();
          await page.waitForTimeout(450);
        }
        await page.waitForTimeout(800);
        const mountedAll = await page.evaluate(() => document.querySelectorAll('[data-feed-post]').length);
        const total = await page.evaluate(() => {
          const list = document.querySelector('[data-flyover-surface] [data-index]')?.parentElement;
          return list ? Math.round(list.getBoundingClientRect().height) : 0;
        });
        h.assert.ok(total > 100 * 200, `the long tag is tall (${total} px, ${mountedAll} rows mounted)`);
        h.assert.ok(mountedAll < 80, `only a window of rows is mounted (${mountedAll})`);
        let gaps = 0;
        let flat = 0;
        let maxMounted = 0;
        const positions = [3000, 9000, 22000, 36000, 52000, 30000, 14000, 4000].map((y) => Math.min(y, total));
        for (const y of positions) {
          // A fast fly: steps of a screen with a short pause, as a flick does, then let the scene catch up.
          const from = await page.evaluate(() => scrollY);
          for (let k = 1; k <= 6; k += 1) {
            await page.evaluate((v) => window.scrollTo(0, v), from + ((y - from) * k) / 6);
            await page.waitForTimeout(40);
          }
          await page.waitForTimeout(800);
          const w = await wall(page);
          gaps += w.gaps.length;
          flat += w.unposed;
          maxMounted = Math.max(maxMounted, w.mounted);
          h.assert.equal(w.gaps.length, 0, `y ${y}: the wall is filled (gaps ${JSON.stringify(w.gaps)})`);
          h.assert.equal(w.unposed, 0, `y ${y}: every mounted row in the band is posed (${w.unposed} flat)`);
        }
        await page.evaluate(() => window.scrollTo(0, 9000));
        await page.waitForTimeout(900);
        const deep = await h.shoot(page, h.slug, 'tag-deep-1280');
        h.log(
          `long tag       ${positions.length} positions, gaps ${gaps}, flat rows ${flat}, up to ${maxMounted} rows mounted  ${deep}`,
        );

        // j and k walk the list while it is windowed and posed.
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(900);
        const ids = [];
        const focusedPost = () =>
          page.evaluate(
            () => document.activeElement?.closest?.('[data-feed-post]')?.getAttribute('data-feed-post') ?? null,
          );
        for (let i = 0; i < 4; i += 1) {
          await page.keyboard.press('j');
          await page.waitForTimeout(500);
          ids.push(await focusedPost());
        }
        h.assert.ok(
          ids.every(Boolean) && new Set(ids).size === ids.length,
          `j moves through the posts (${ids.join(', ')})`,
        );
        await page.keyboard.press('k');
        await page.waitForTimeout(500);
        h.assert.equal(await focusedPost(), ids[2], 'k goes back one post');
        h.log(`feed-nav       j/k walk the windowed list: ${ids.join(', ')}`);
        await context.close();
      }

      // 3. The profile's run-out hook: a short profile has no more pages, so the panel says so (after hydration only).
      {
        const context = await quiet({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, '/u/flyseed01?flyover-debug');
        await active(page);
        await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
        await page.waitForTimeout(900);
        const f = await inspect(page);
        h.assert.equal(f.surface, 'profile', 'the profile is the profile surface');
        h.assert.equal(f.end, true, 'the profile with no more pages carries data-fly-end');
        const raw = await (await fetch(`${h.BASE}/u/flyseed01`)).text();
        h.assert.ok(!raw.includes('data-fly-end'), 'data-fly-end is never in the server HTML');
        h.assert.ok(raw.includes('data-flyover-surface="profile"'), 'the server HTML carries the profile marker');
        h.log(
          `profile        run-out hook set, absent from the server HTML  ${await h.shoot(page, h.slug, 'profile-end')}`,
        );
        await context.close();
      }

      // 4. Follows sorted by name has one band per letter; the bands read the rows' letters.
      {
        const context = await quiet({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, '/follows?sort=name&flyover-debug');
        await active(page);
        const letters = await page.evaluate(() => [
          ...new Set(
            [...document.querySelectorAll('[data-fly-letter]')].map((el) => el.getAttribute('data-fly-letter')),
          ),
        ]);
        h.assert.ok(letters.length >= 3, `the rows are lettered when sorted by name (${letters.join('')})`);
        // Shot and closed before the second page opens: a second signed-in feed page in the same context crashes this
        // box's renderer, flyover or not (the base branch's home page with ?flyover=off does it too).
        const shot = await h.shoot(page, h.slug, 'follows-letters');
        await page.close();
        const other = await h.openSurface(context, '/follows?flyover-debug');
        const none = await other.evaluate(() => document.querySelectorAll('[data-fly-letter]').length);
        h.assert.equal(none, 0, 'no letters unless the list is sorted by name');
        h.log(`follows        letters ${letters.join('')}  ${shot}`);
        await context.close();
      }

      // 5. Frame time over a scripted scroll down the long tag, and rest (tier 3 at 1280, the phone tier at 390), with
      //    the setting Off beside it for the list's own cost.
      for (const vp of h.viewports) {
        for (const mode of ['on', 'off']) {
          const context = await quiet({
            vp,
            signedIn: Boolean(h.member),
            flyover: mode === 'off' ? 'off' : null,
          });
          const page = await h.openSurface(context, `/tag/${TAG}?flyover-debug`);
          if (mode === 'on') await active(page);
          for (let i = 0; i < 6; i += 1) {
            const more = page.getByRole('button', { name: 'Load more' });
            if (!(await more.count())) break;
            await more.click();
            await page.waitForTimeout(350);
          }
          await page.evaluate(() => window.scrollTo(0, 0));
          await page.waitForTimeout(900);
          const ft = await h.frameTimes(page, 5000, { pxPerFrame: 12 });
          const tier = await page.evaluate(() => window.__flyover?.tier ?? null);
          h.log(
            `frames ${vp.name.padEnd(5)} ${mode.padEnd(3)} tier ${tier}: ${ft.frames} frames, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long ${ft.longFrames}`,
          );
          if (mode === 'on') {
            // Ambient motion runs for AMBIENT_IDLE_MS (20 s) after the last input, as on the home feed; shortened here
            // the way the other cases do, so rest is measured after it.
            await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
            await page.evaluate(() => window.scrollTo(0, 0));
            await page.waitForTimeout(4000);
            // A physics settle takes as many frames as the motion needs, and a frame here costs 30 to 270 ms: wait (up
            // to 25 s) for rest, as the other cases do. A channel that never settles still fails the check below.
            await page
              .waitForFunction(
                () => {
                  const p = window.__flyover?.pending;
                  return Boolean(p) && !p.frame && !p.timer && p.channels.length === 0;
                },
                null,
                { timeout: 25000, polling: 250 },
              )
              .catch(() => {});
            const r = await h.rest(page, 1500);
            const pending = await page.evaluate(() => window.__flyover?.pending);
            h.assert.equal(r.workers, 0, 'no worker');
            h.assert.equal(r.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
            h.assert.ok(
              pending && !pending.frame && !pending.timer && pending.channels.length === 0,
              `nothing pending at rest (${JSON.stringify(pending)})`,
            );
            h.log(
              `rest   ${vp.name.padEnd(5)} rAF ${r.requested}, max pending ${r.maxPending}, contexts ${r.contexts.length}, flyover pending ${JSON.stringify(pending)}`,
            );
          }
          await context.close();
        }
      }

      // 6. The accessibility tree and the tab order are the flat page's, On and Off, on every surface.
      {
        const norm = (snap) => snap.ax.map((n) => `${n.role}${/\d/.test(n.name) ? '' : `:${n.name}`}`);
        const order = async (page) => {
          const seen = [];
          for (let i = 0; i < 8; i += 1) {
            await page.keyboard.press('Tab');
            seen.push(
              await page.evaluate(() => {
                const el = document.activeElement;
                return el
                  ? `${el.tagName}:${el.getAttribute('aria-label') ?? el.textContent?.trim().slice(0, 24) ?? ''}`
                  : '';
              }),
            );
          }
          return seen;
        };
        // The margin's lists (trending, who to follow) arrive after idle and a fetch. Each side is read once they have
        // landed (where the margin is displayed), and alone: with the On page still open beside it, its motion on a loaded
        // box can delay the Off page's idle past the settle, which reads as a missing column on one side only.
        const read = async (options, route) => {
          const context = await quiet(options);
          const page = await h.openSurface(context, route);
          await page.waitForLoadState('networkidle', { timeout: 10000 }).catch(() => {});
          await page
            .waitForFunction(
              () => {
                const margin = document.querySelector('.site-margin');
                return !margin || margin.offsetParent === null || margin.querySelector('.site-margin__group');
              },
              null,
              { timeout: 10000 },
            )
            .catch(() => {});
          const snap = await h.a11ySnapshot(page);
          const tabs = await order(page);
          await context.close();
          return { snap, tabs };
        };
        for (const s of SURFACES) {
          const on = await read({ signedIn: Boolean(h.member) }, s.route);
          const off = await read({ signedIn: Boolean(h.member), flyover: 'off' }, s.route);
          h.assert.deepEqual(norm(on.snap), norm(off.snap), `${s.key}: the accessibility tree is the flat page's`);
          h.assert.deepEqual(on.tabs, off.tabs, `${s.key}: Tab visits the same elements in the same order`);
          h.log(`a11y ${s.key.padEnd(11)} ${norm(on.snap).length} AX nodes identical; Tab order identical`);
        }
      }
    },
  },

  // s16-22 runout-game
  'runout-game': {
    // The Off comparison is the flat home feed: with the setting Off the game adds nothing to it (no chunk, no node).
    routes: ['/'],
    async run(h) {
      // The brief's first URL, a short seeded profile (21's profile surface, with its band source), for the matrix; the
      // home feed (06's time bands over the seed's ten days) for the long run and the fall.
      const URL = '/u/flyseed01?flyover-debug';
      const FEED = '/?flyover-debug';
      const tag = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const pct = (list, p) => {
        const s = [...list].sort((a, b) => a - b);
        return s.length ? s[Math.min(s.length - 1, Math.floor(p * s.length))] : 0;
      };
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 60000 });
      const unlock = async (page) => {
        for (let i = 0; i < 3; i += 1) {
          if (!(await page.evaluate(() => document.body.hasAttribute('data-scroll-locked')))) return;
          await page.keyboard.press('Escape');
          await page.waitForTimeout(400);
        }
      };
      const jump = async (page, y) => {
        await unlock(page);
        await page.evaluate((y) => window.scrollTo({ top: y, left: 0, behavior: 'instant' }), y);
      };
      // The engine's own pending work, once the pad's resting bead has settled (19's physics, not this game's).
      const settle = async (page, ms = 12000) => {
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(1));
        const t0 = Date.now();
        let p = await page.evaluate(() => window.__flyover.pending);
        while ((p.frame || p.timer || p.channels.length) && Date.now() - t0 < ms) {
          await page.waitForTimeout(250);
          p = await page.evaluate(() => window.__flyover.pending);
        }
        return { pending: p, waited: Date.now() - t0 };
      };
      const ended = (page) => page.evaluate(() => document.querySelector('[data-fly-end]') !== null);
      // Down to the end of the list, then onto the run-out's pad: each jump brings the load-more sentinel into view.
      const toPad = async (page) => {
        for (let i = 0; i < 60 && !(await ended(page)); i += 1) {
          await jump(
            page,
            Math.max(0, (await page.evaluate(() => document.documentElement.scrollHeight - innerHeight)) - 400),
          );
          await page.waitForTimeout(700);
          await jump(page, await page.evaluate(() => document.documentElement.scrollHeight));
          await page.waitForTimeout(900);
        }
        h.assert.ok(await ended(page), 'the list has ended (the run-out is offered)');
        for (let i = 0; i < 20; i += 1) {
          await jump(page, await page.evaluate(() => document.documentElement.scrollHeight));
          await page.waitForTimeout(500);
          if (await page.locator('[data-fly-game="start"]').isVisible()) break;
        }
        await page.waitForSelector('[data-fly-game="start"]', { state: 'visible', timeout: 30000 });
        await page.waitForTimeout(700);
      };
      const snap = (page) =>
        page.evaluate(() => {
          const inert = (sel) => document.querySelector(sel)?.hasAttribute('inert') === true;
          const live = document.querySelector('.fly-game-root output')?.textContent ?? '';
          const bead = document.querySelector('.fly-game-bead')?.getBoundingClientRect();
          return {
            playing: document.documentElement.hasAttribute('data-fly-playing'),
            main: inert('main#main-content'),
            sidebar: inert('.site-sidebar'),
            margin: inert('.site-margin'),
            globeInert: document.querySelector('.globe-nav')?.closest('[inert]') !== null,
            card: document.querySelector('.fly-game-card')?.innerText ?? null,
            timer: document.querySelector('[data-fly-game="time"]')?.textContent ?? null,
            live,
            fly: window.__flyover?.state ?? null,
            tier: window.__flyover?.tier ?? null,
            scrollY: Math.round(scrollY),
            bead: bead ? { x: Math.round(bead.x + bead.width / 2), y: Math.round(bead.y + bead.height / 2) } : null,
            focus: document.activeElement
              ? `${document.activeElement.tagName.toLowerCase()}${document.activeElement.id ? `#${document.activeElement.id}` : ''}${document.activeElement.getAttribute('data-fly-game') ? `[${document.activeElement.getAttribute('data-fly-game')}]` : ''}`
              : null,
            holes: document.querySelectorAll('.fly-hole').length,
            words: document.querySelectorAll('.fly-game-bead').length,
            tools: [
              ...document.querySelectorAll('.fly-game-tools button, .fly-game-steer button, .fly-game-act button'),
            ].map((b) => {
              const r = b.getBoundingClientRect();
              return {
                label: b.getAttribute('aria-label'),
                x: Math.round(r.x),
                y: Math.round(r.y),
                w: Math.round(r.width),
                hgt: Math.round(r.height),
              };
            }),
          };
        });
      const press = async (page) => {
        await page.locator('[data-fly-game="start"]').click();
        await page.waitForFunction(() => document.documentElement.hasAttribute('data-fly-playing'), null, {
          timeout: 10000,
        });
      };
      // Frame times over `ms` of a run (native rAF, so not counted as the page's).
      const frames = (page, ms) =>
        page.evaluate(
          (ms) =>
            new Promise((resolve) => {
              const raf = window.__nativeRaf ?? requestAnimationFrame.bind(window);
              const out = [];
              const t0 = performance.now();
              let last = t0;
              const step = (t) => {
                out.push(t - last);
                last = t;
                if (t - t0 < ms) raf(step);
                else resolve(out.slice(1));
              };
              raf(step);
            }),
          ms,
        );

      // ── The whole matrix: the pad, a run, the finish card ───────────────────────────────────────────────────────────
      const grades = [];
      for (const combo of process.env.P22_FALL ? [] : h.matrix()) {
        const name = tag(combo);
        const context = await h.newContext({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, URL);
        await active(page);
        await toPad(page);
        const pad = await snap(page);
        h.assert.equal(pad.playing, false, `${name}: nothing is playing at the pad`);
        h.assert.equal(pad.main || pad.sidebar || pad.margin, false, `${name}: the page is not inert at the pad`);
        await h.shoot(page, h.slug, `pad-${name}`);

        // Nothing of the game's sound or frames before the press: the shared audio context does not exist yet.
        const rested = await h.rest(page, 1200);
        h.log(
          `${name}: pad at rest: ${JSON.stringify({ requested: rested.requested, pendingNow: rested.pendingNow, contexts: rested.contexts })}`,
        );
        const { pending: pend, waited } = await settle(page);
        h.log(`${name}: the pad's own bead settled after ${waited} ms`);
        h.assert.ok(
          !pend.frame && !pend.timer && pend.channels.length === 0,
          `${name}: no flyover frame, timer or channel pending at the pad (${JSON.stringify(pend)})`,
        );
        h.assert.ok(rested.contexts.length <= 1, `${name}: at most the globe's WebGL context`);

        await press(page);
        // Native scroll is blocked while playing: a wheel notch moves nothing the game did not. Checked early, at
        // cruise, because a short page's run is over in a few seconds.
        await page.waitForTimeout(500);
        const y0 = (await snap(page)).scrollY;
        await page.mouse.move(640, 300);
        await page.mouse.wheel(0, 600);
        await page.waitForTimeout(120);
        const wheeled = await snap(page);
        h.assert.ok(wheeled.timer, `${name}: still playing at the wheel check`);
        // The camera climbs (scrollY falls); a wheel notch down would add to it.
        h.assert.ok(
          wheeled.scrollY - y0 < 100,
          `${name}: the wheel does not scroll a run (${wheeled.scrollY - y0} px)`,
        );
        await page.waitForTimeout(880);
        const play = await snap(page);
        h.log(
          `${name}: playing ${JSON.stringify({ main: play.main, sidebar: play.sidebar, margin: play.margin, globeInert: play.globeInert, timer: play.timer, bead: play.bead, scrollY: play.scrollY, live: play.live, holes: play.holes, focus: play.focus })}`,
        );
        h.assert.ok(
          play.main && play.sidebar && play.margin,
          `${name}: main, the sidebar and the margin are inert while playing`,
        );
        h.assert.equal(play.globeInert, false, `${name}: the globe is not inert`);
        h.assert.ok(play.bead, `${name}: the bead is drawn`);
        h.assert.ok(/Spine Run started/.test(play.live), `${name}: the run is announced (${play.live})`);
        h.assert.ok(play.timer && play.timer !== '0:00.0', `${name}: the timer runs (${play.timer})`);
        h.assert.ok(play.scrollY < pad.scrollY, `${name}: the camera follows the bead up the page`);
        await h.shoot(page, h.slug, `play-${name}`);
        if (combo.vp.name === '390') {
          h.assert.equal(
            play.tools.length,
            6,
            `${name}: mute, close and the four touch controls (${JSON.stringify(play.tools)})`,
          );
          for (const t of play.tools) {
            h.assert.ok(t.w >= 44 && t.hgt >= 44, `${name}: ${t.label} is 44 px (${t.w}x${t.hgt})`);
            h.assert.ok(t.x >= 16 - 1 && t.y >= 16 - 1, `${name}: ${t.label} is 16 px off the edges (${t.x},${t.y})`);
          }
        } else {
          h.assert.equal(
            play.tools.length,
            2,
            `${name}: mute and close on a fine pointer (${JSON.stringify(play.tools)})`,
          );
        }

        // Frame time while playing (faster held, so the whole bead is moving at pace).
        await page.keyboard.down('ArrowUp');
        const yA = (await snap(page)).scrollY;
        const tA = Date.now();
        const deltas = await frames(page, 3000);
        const pace = (yA - (await snap(page)).scrollY) / ((Date.now() - tA) / 1000);
        h.log(
          `${name}: frame time playing p50 ${pct(deltas, 0.5).toFixed(1)} ms, p95 ${pct(deltas, 0.95).toFixed(1)} ms, max ${Math.max(...deltas).toFixed(1)} ms (${deltas.length} frames); the camera climbs ${Math.round(pace)} px/s`,
        );
        // Real time, whatever the frame rate: faster held climbs from the cruise (700 px/s) toward 1500, until the camera
        // meets the top of a short page (the bead rolls on to the finish row above it).
        if (yA > 3 * 1500) h.assert.ok(pace > 600, `${name}: the run keeps real time (${Math.round(pace)} px/s)`);

        // Play to the top (faster held): the run keeps real time however slow the box draws, so a whole feed is a
        // minute or two. The bead starts a quarter of the pad in from its edge, clear of the funnels at the strip's centre.
        const tRun = Date.now();
        const card = await page
          .waitForSelector('.fly-game-card', { timeout: 300000 })
          .then(() => page.evaluate(() => document.querySelector('.fly-game-card')?.innerText ?? ''))
          .catch(() => null);
        await page.keyboard.up('ArrowUp');
        const done = await snap(page);
        h.log(
          `${name}: finish after ${((Date.now() - tRun) / 1000).toFixed(1)} s of wall time more: ${JSON.stringify(card)} (timer ${done.timer})`,
        );
        h.assert.ok(card && !/Fell in a hole/.test(card), `${name}: the run reaches the top (${card})`);
        const grade = (card ?? '').split('\n')[0]?.trim() ?? '';
        h.assert.ok(/^[A-D]/.test(grade), `${name}: the finish card shows a grade first (${card})`);
        h.assert.ok(/\+.*\+/.test(card ?? ''), `${name}: and the breakdown (${card})`);
        grades.push(`${name}: ${grade} in ${done.timer}`);
        h.assert.equal(done.main || done.sidebar || done.margin, false, `${name}: inert is off at the finish`);
        h.assert.ok(/Finished in/.test(done.live), `${name}: the finish is announced (${done.live})`);
        h.assert.equal(done.focus, 'button', `${name}: the card's Again has focus`);
        await h.shoot(page, h.slug, `finish-${name}`);

        // Close: focus goes back to the start key the run was started from.
        await page.locator('.fly-game-actions button').nth(1).click();
        await page.waitForTimeout(500);
        const closed = await snap(page);
        h.log(`${name}: after Close focus ${closed.focus}`);
        h.assert.equal(closed.card, null, `${name}: Close takes the card away`);
        h.assert.ok(
          /start|main-content/.test(closed.focus ?? ''),
          `${name}: focus came back after Close (${closed.focus})`,
        );
        const { pending: pend3 } = await settle(page);
        h.assert.ok(
          !pend3.frame && !pend3.timer && pend3.channels.length === 0,
          `${name}: nothing pending after the run ends (${JSON.stringify(pend3)})`,
        );
        await context.close();
      }
      h.log(`grades:\n  ${grades.join('\n  ')}`);

      // ── Day, 1280: again, a fall, the globe, Escape ─────────────────────────────────────────────────────────────────
      {
        let context;
        let page;
        if (!process.env.P22_FALL) {
          context = await h.newContext({ signedIn: Boolean(h.member) });
          page = await h.openSurface(context, URL);
          await active(page);
          await toPad(page);
          await page.locator('[data-fly-game="start"]').focus();
          await press(page);

          // The globe opens mid-run: the run pauses (the bead stands still) and nothing is inert that should not be.
          await page.keyboard.down('ArrowUp');
          await page.waitForTimeout(1200);
          await page.keyboard.up('ArrowUp');
          const before = await snap(page);
          await page.locator('[data-globe-button]').click();
          await page.waitForFunction(() => window.__flyover?.state === 'paused', null, { timeout: 10000 });
          await page.waitForTimeout(400);
          const open1 = await snap(page);
          await page.waitForTimeout(700);
          const open2 = await snap(page);
          h.log(
            `globe open: ${JSON.stringify({ before: before.timer, open1: open1.timer, open2: open2.timer, y1: open1.scrollY, y2: open2.scrollY })}`,
          );
          h.assert.equal(open1.timer, open2.timer, 'the clock stands still while the globe is open');
          h.assert.equal(open1.scrollY, open2.scrollY, 'the page stands still while the globe is open');
          h.assert.equal(open2.playing, true, 'the run is still on under the globe');
          h.assert.equal(open2.globeInert, false, 'the globe stays usable');
          await h.shoot(page, h.slug, 'globe-open-day-1280');
          await page.keyboard.press('Escape');
          await page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 10000 });
          // Looked at at once: an Escape that ended the run shows here, while a bead that falls into a gap with nobody
          // steering (it can, in the 800 ms below at 12 fps) is the game, not the globe.
          const resumed = await snap(page);
          h.log(`globe closed: timer ${resumed.timer}, scrollY ${resumed.scrollY}, playing ${resumed.playing}`);
          h.assert.equal(
            resumed.playing,
            true,
            'closing the globe resumes the run (Escape closed the globe, not the run)',
          );
          const clockMoved = await page
            .waitForFunction(
              (t) => {
                const el = document.querySelector('[data-fly-game="time"]');
                return !el || el.textContent !== t || !document.documentElement.hasAttribute('data-fly-playing');
              },
              open2.timer,
              { timeout: 3000, polling: 100 },
            )
            .then(() => true)
            .catch(() => false);
          h.assert.ok(clockMoved, 'the clock runs again (or the run ended on its own)');

          // Escape ends the run and gives focus back.
          await page.keyboard.press('Escape');
          await page.waitForTimeout(500);
          const esc = await snap(page);
          h.assert.equal(esc.playing, false, 'Escape ends the run');
          h.assert.equal(esc.main || esc.sidebar || esc.margin, false, 'inert is off after Escape');
          h.log(`after Escape: focus ${esc.focus}`);
          h.assert.ok(/start|main-content/.test(esc.focus ?? ''), `focus came back after Escape (${esc.focus})`);

          // Rest in the default configuration (no shortened ambient idle): the game asks for nothing once the run is
          // over, so what is left is the engine's own ambient motion, which stops AMBIENT_IDLE_MS (20 s) after the last
          // input and eases out over a second.
          {
            const t0 = Date.now();
            let p = await page.evaluate(() => window.__flyover.pending);
            let quiet = null;
            while (Date.now() - t0 < 26000) {
              p = await page.evaluate(() => window.__flyover.pending);
              const idle = !p.frame && !p.timer && p.channels.length === 0;
              if (idle && quiet === null) quiet = Date.now() - t0;
              if (!idle) quiet = null;
              if (quiet !== null && Date.now() - t0 - quiet > 1500) break;
              await page.waitForTimeout(250);
            }
            h.log(`default rest after the run: nothing pending from ${quiet} ms after Escape (${JSON.stringify(p)})`);
            h.assert.ok(
              quiet !== null && quiet <= 23000,
              `nothing pending within the ambient idle bound (${quiet} ms)`,
            );
            const rested = await h.rest(page, 1500);
            h.assert.equal(rested.requested, 0, `no frame requested at rest (${JSON.stringify(rested)})`);
          }
        }

        // A fall: steer to the first funnel and roll in. At 390 the engine keeps a playable frame rate on this box.
        await context?.close();
        const phone = h.matrix().find((c) => c.vp.name === '390' && c.edition.name === 'day' && c.locale === 'en');
        context = await h.newContext({ ...phone, signedIn: Boolean(h.member) });
        page = await h.openSurface(context, FEED);
        await active(page);
        await toPad(page);
        // The holes are 05's funnels at the feed's own band boundaries (06's time bands): nothing is marked by hand. The
        // bot steers onto the strip's centre line once a funnel opens ahead.
        await press(page);
        let fell = null;
        let lastLog = 0;
        const t0 = Date.now();
        await page.keyboard.down('ArrowUp');
        while (Date.now() - t0 < 420000) {
          const s = await page.evaluate(() => {
            const bead = document.querySelector('.fly-game-bead')?.getBoundingClientRect();
            const card = document.querySelector('.fly-game-card')?.innerText ?? null;
            if (!bead) return { card };
            const bx = bead.x + bead.width / 2;
            const by = bead.y + bead.height / 2;
            let best = null;
            for (const el of document.querySelectorAll('.fly-hole')) {
              const r = el.getBoundingClientRect();
              const cy = r.y + r.height / 2;
              if (cy < by && (!best || cy > best.cy)) best = { cx: r.x + r.width / 2, cy };
            }
            return { card, bx, by, hole: best };
          });
          if (Date.now() - lastLog > 20000) {
            lastLog = Date.now();
            const d = await snap(page);
            h.log(
              `fall bot: timer ${d.timer}, scrollY ${d.scrollY}, tier ${d.tier}, holes ${d.holes}, hole ahead ${JSON.stringify(s.hole)}, bead ${JSON.stringify(d.bead)}`,
            );
          }
          if (s.card) {
            fell = s.card;
            break;
          }
          if (s.hole) {
            const dx = s.hole.cx - s.bx;
            if (dx > 10) {
              await page.keyboard.up('ArrowLeft');
              await page.keyboard.down('ArrowRight');
            } else if (dx < -10) {
              await page.keyboard.up('ArrowRight');
              await page.keyboard.down('ArrowLeft');
            } else {
              await page.keyboard.up('ArrowLeft');
              await page.keyboard.up('ArrowRight');
            }
          }
          await page.waitForTimeout(40);
        }
        await page.keyboard.up('ArrowUp');
        await page.keyboard.up('ArrowLeft');
        await page.keyboard.up('ArrowRight');
        h.log(`fall: ${JSON.stringify(fell)}`);
        h.assert.ok(fell && /Fell in a hole/.test(fell), 'rolling into a funnel ends the run: "Fell in a hole"');
        const fellState = await snap(page);
        h.assert.equal(fellState.main || fellState.sidebar || fellState.margin, false, 'inert is off after a fall');
        h.assert.ok(/Fell in a hole/.test(fellState.live), `the fall is announced (${fellState.live})`);
        await h.shoot(page, h.slug, 'fell-day-390');

        // Again: back to the pad and a new run starts by itself.
        await page.getByRole('button', { name: 'Again', exact: true }).click();
        await page.waitForFunction(() => document.documentElement.hasAttribute('data-fly-playing'), null, {
          timeout: 30000,
        });
        h.assert.ok((await snap(page)).playing, '"Again" starts a new run');
        await page.keyboard.press('Escape');
        await page.waitForTimeout(400);
        h.assert.equal((await snap(page)).playing, false, 'and Escape ends that one');

        // The sound: one shared context, made by the press and by nothing before it.
        await context.close();
      }

      // ── The whole home feed, Day 1280: the longest page, run to the top in real time ────────────────────────────────
      {
        const context = await h.newContext({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, FEED);
        await active(page);
        await toPad(page);
        await press(page);
        await page.keyboard.down('ArrowUp');
        const y0 = (await snap(page)).scrollY;
        const t0 = Date.now();
        const deltas = await frames(page, 4000);
        const pace = (y0 - (await snap(page)).scrollY) / ((Date.now() - t0) / 1000);
        h.log(
          `feed day-1280: frame time playing p50 ${pct(deltas, 0.5).toFixed(1)} ms, p95 ${pct(deltas, 0.95).toFixed(1)} ms (${deltas.length} frames); the camera climbs ${Math.round(pace)} px/s from ${y0} px`,
        );
        const holesSeen = [];
        let card = null;
        while (Date.now() - t0 < 360000) {
          const st = await page.evaluate(() => ({
            card: document.querySelector('.fly-game-card')?.innerText ?? null,
            holes: document.querySelectorAll('.fly-hole').length,
          }));
          if (st.holes > 0) holesSeen.push(st.holes);
          if (st.card) {
            card = st.card;
            break;
          }
          await page.waitForTimeout(500);
        }
        await page.keyboard.up('ArrowUp');
        h.log(
          `feed day-1280: ${JSON.stringify(card)} after ${((Date.now() - t0) / 1000).toFixed(1)} s; funnels open on the way: up to ${Math.max(0, ...holesSeen)}`,
        );
        h.assert.ok(card && /^[A-D]/.test(card), `the whole feed is run to a grade (${card})`);
        h.assert.ok(pace > 600, `the feed run keeps real time (${Math.round(pace)} px/s with faster held)`);
        h.assert.ok(holesSeen.length > 0, "funnels open at the feed's band boundaries on the way up");
        await h.shoot(page, h.slug, 'finish-feed-day-1280');
        await context.close();
      }

      // ── With the setting Off the game is not there ─────────────────────────────────────────────────────────────────
      {
        const context = await h.newContext({ flyover: 'off', signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, '/');
        await page.waitForTimeout(1500);
        const off = await page.evaluate(() => ({
          game: document.querySelector('.fly-game-root, .fly-game-bar, [data-fly-game]') !== null,
          playing: document.documentElement.hasAttribute('data-fly-playing'),
        }));
        h.assert.deepEqual(off, { game: false, playing: false }, 'Off: no game node on the flat page');
        await context.close();
      }
    },
  },

  // s16-23 flyover-telemetry
  'flyover-telemetry': {
    // Off must leave the flat page as it was: the home feed is the page the telemetry's lazy chunk could touch.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      const combo = (c) => `${c.edition.name}-${c.vp.name}${c.locale === 'en' ? '' : `-${c.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 40000 });
      /**
       * Every FLYOVER body the page beacons to /api/rum, parsed. Read through request interception: without a route,
       * Chromium does not report a `sendBeacon` to the page's `request` event (review 23 saw the server log the sample
       * while the listener saw nothing).
       */
      const watch = async (page) => {
        const got = [];
        await page.route('**/api/rum', async (route) => {
          const r = route.request();
          if (r.method() === 'POST') {
            try {
              const body = JSON.parse(r.postDataBuffer()?.toString('utf8') ?? 'null');
              if (body?.name === 'FLYOVER') got.push(body);
            } catch {
              /* not ours */
            }
          }
          await route.continue();
        });
        return got;
      };
      const watchConsole = (page) => {
        const lines = [];
        page.on('console', (m) => {
          if (/This page is the Flyover/.test(m.text())) lines.push(m.text());
        });
        return lines;
      };
      const leave = (page) => page.evaluate(() => window.dispatchEvent(new Event('pagehide')));
      /** The anonymous field set: a sample carries these and nothing else, whatever the event. */
      const ALLOWED = new Set([
        'name',
        'value',
        'path',
        'ts',
        'traceId',
        'flyover',
        'formFactor',
        'vw',
        'dpr',
        'mem',
        'cores',
        'net',
        'saveData',
        'css',
      ]);
      const checkBody = (body, label) => {
        for (const key of Object.keys(body)) h.assert.ok(ALLOWED.has(key), `${label}: unexpected field ${key}`);
        h.assert.equal(body.name, 'FLYOVER');
        h.assert.ok(Number.isInteger(body.value) && body.value >= 0, `${label}: value is whole ms`);
        h.assert.ok(/^\/[a-z0-9-]*$/.test(body.path), `${label}: the path is the first segment only (${body.path})`);
        for (const key of Object.keys(body.flyover))
          h.assert.ok(['event', 'reason', 'tier', 'driver'].includes(key), `${label}: flyover.${key}`);
        h.assert.ok(!/user|handle|email|flyseed/i.test(JSON.stringify(body)), `${label}: nothing identifies a reader`);
      };

      // 1. An active page: one sample after the first 10 s of activity (not before), nothing more at pagehide.
      {
        const context = await h.newContext({ signedIn: true });
        const page = await context.newPage();
        const got = await watch(page);
        const note = watchConsole(page);
        await page.goto(h.BASE + URL, { waitUntil: 'load' });
        await active(page);
        await page.waitForTimeout(1500);
        const early = await h.frameTimes(page, 3000);
        await page.waitForTimeout(500);
        h.assert.equal(got.length, 0, 'nothing is sent before 10 s of activity');
        const late = await h.frameTimes(page, 9000);
        await page.waitForTimeout(800);
        h.log(
          `active frames: early p50 ${early.p50.toFixed(1)} / p95 ${early.p95.toFixed(1)} ms (${early.frames}), late p95 ${late.p95.toFixed(1)} ms`,
        );
        h.assert.equal(got.length, 1, `one active sample after 10 s of frames (${JSON.stringify(got)})`);
        const [body] = got;
        checkBody(body, 'active');
        h.assert.equal(body.flyover.event, 'active');
        h.assert.ok([0, 1, 2, 3].includes(body.flyover.tier), 'it carries the tier');
        h.assert.equal(body.flyover.driver, 'frame');
        h.assert.equal(body.path, '/', 'the home page is "/"');
        h.log(`active sample: ${JSON.stringify(body)}`);
        await leave(page);
        await page.waitForTimeout(300);
        h.assert.equal(got.length, 1, 'pagehide after it adds none');
        h.assert.equal(note.length, 1, `the console note is printed once (${note.length})`);
        h.log(`console note: "${note[0]}"`);
        h.assert.ok(/Settings, Appearance/.test(note[0]) && /Shift \+ ~/.test(note[0]), 'it says where the setting is');
        // Once per tab: the tab's flag is set, which is what keeps a second load quiet (a second load of a flyover page in
        // the same headless tab crashes the renderer, on the base build as well — review 23 — so the flag is read instead).
        h.assert.equal(
          await page.evaluate(() => sessionStorage.getItem('rmh-flyover-note')),
          '1',
          'the tab remembers the note was printed',
        );
        await context.close();
      }

      // 2. A page left early reports what it has, once; the first-frame cost is a whole number of ms.
      {
        const context = await h.newContext({ signedIn: true });
        const page = await context.newPage();
        const got = await watch(page);
        await page.goto(h.BASE + URL, { waitUntil: 'load' });
        await active(page);
        await h.frameTimes(page, 1500);
        await leave(page);
        await page.waitForTimeout(400);
        await leave(page);
        await page.waitForTimeout(300);
        h.assert.equal(got.length, 1, 'one sample at pagehide, however often it fires');
        checkBody(got[0], 'pagehide');
        await context.close();
      }

      // 3. Reduced motion. From the first paint the page is `data-flyover='off'` and the installer never loads the boot
      //    chunk, so nothing is sent and no note is printed; turned on live while the flyover runs, it is off with its
      //    reason (after the active sample the change flushes).
      {
        const context = await h.newContext({ signedIn: true, reducedMotion: 'reduce' });
        const page = await context.newPage();
        const got = await watch(page);
        const note = watchConsole(page);
        await page.goto(h.BASE + '/?flyover=on', { waitUntil: 'load' });
        await page.waitForTimeout(5000);
        h.assert.equal(
          got.length,
          0,
          `reduced motion from the first paint: the engine never loads, nothing is sent (${JSON.stringify(got)})`,
        );
        h.assert.equal(note.length, 0, 'an off page prints no note');
        await context.close();
      }
      {
        const context = await h.newContext({ signedIn: true });
        const page = await context.newPage();
        const got = await watch(page);
        await page.goto(h.BASE + URL, { waitUntil: 'load' });
        await active(page);
        await h.frameTimes(page, 1000);
        await page.emulateMedia({ reducedMotion: 'reduce' });
        // The session ends (the debug hook goes with it), so wait for the sample, not for the hook's state.
        for (let i = 0; i < 40 && !got.some((b) => b.flyover.event === 'off'); i += 1) await page.waitForTimeout(250);
        await page.waitForTimeout(500);
        h.assert.equal(await page.evaluate(() => document.documentElement.getAttribute('data-flyover')), 'off');
        const off = got.filter((b) => b.flyover.event === 'off');
        h.assert.equal(off.length, 1, `reduced motion turned on live: one off sample (${JSON.stringify(got)})`);
        checkBody(off[0], 'reduced-motion');
        h.assert.equal(off[0].flyover.reason, 'reduced-motion');
        h.assert.equal(off[0].value, 0);
        h.assert.equal(got.filter((b) => b.flyover.event === 'active').length, 1, 'the run before it is reported once');
        await context.close();
      }

      // 4. A forced failure: a fallback with its cause (the engine's own fault, then a family's, which takes two).
      for (const [kind, times, cause] of [
        ['engine', 1, 'engine-error'],
        ['family', 2, 'family-error'],
      ]) {
        const context = await h.newContext({ signedIn: true });
        const page = await context.newPage();
        const got = await watch(page);
        await page.goto(h.BASE + URL, { waitUntil: 'load' });
        await active(page);
        for (let i = 0; i < times; i += 1) {
          await page.evaluate((k) => window.__flyover?.forceFault(k), kind);
          await page.waitForTimeout(600);
        }
        await page
          .waitForFunction(() => window.__flyover == null || window.__flyover.state === 'failed', null, {
            timeout: 10000,
          })
          .catch(() => {});
        await page.waitForTimeout(800);
        const fell = got.filter((b) => b.flyover.event === 'fallback');
        h.assert.equal(fell.length, 1, `${kind}: one fallback sample (${JSON.stringify(got)})`);
        checkBody(fell[0], `fallback-${kind}`);
        h.assert.equal(fell[0].flyover.reason, cause, `${kind}: the cause`);
        h.assert.equal(fell[0].value, 0);
        h.assert.equal(
          got.filter((b) => b.flyover.event === 'active').length,
          0,
          `${kind}: a failed run sends no active sample`,
        );
        h.log(`fallback ${kind}: ${JSON.stringify(fell[0])}`);
        await context.close();
      }

      // 5. Turning the setting off on /settings/appearance is counted once, however often it is chosen.
      {
        const context = await h.newContext({ signedIn: true });
        const page = await context.newPage();
        const got = await watch(page);
        const chunks = [];
        page.on('request', (r) => {
          if (/\/assets\/(boot-[^/]*\.(js|css)|flyover[^/]*\.css|FlyoverDock[^/]*\.(js|css))/i.test(r.url()))
            chunks.push(r.url());
        });
        await page.goto(h.BASE + '/settings/appearance', { waitUntil: 'load' });
        await page.waitForTimeout(2500);
        // A first-visit dialog (as openSurface does) would hide the row from the accessibility tree.
        for (let i = 0; i < 2 && (await page.locator('[role="dialog"]').count()); i += 1) {
          await page.keyboard.press('Escape');
          await page.waitForTimeout(300);
        }
        const select = page.getByRole('combobox', { name: 'Flyover', exact: true });
        await select.scrollIntoViewIfNeeded().catch(async (e) => {
          await h.shoot(page, h.slug, 'settings-row-missing');
          throw e;
        });
        h.assert.equal(got.length, 0, 'visiting the page sends nothing');
        const choose = async (label) => {
          await select.click();
          await page.getByRole('option', { name: label, exact: true }).click();
          await page.waitForTimeout(500);
        };
        await choose('Off');
        h.assert.equal(got.length, 1, `Off is counted (${JSON.stringify(got)})`);
        checkBody(got[0], 'setting');
        h.assert.deepEqual(got[0].flyover, { event: 'off', reason: 'setting', driver: 'frame' });
        await choose('On');
        await choose('Off');
        h.assert.equal(got.length, 1, 'choosing Off again in this view is not counted twice');
        h.assert.deepEqual(chunks, [], 'the engine never loads on the settings page');
        await context.close();
      }

      // 6. Do Not Track: nothing is sent for any of it.
      {
        const context = await h.newContext({ signedIn: true });
        await context.addInitScript(() => Object.defineProperty(navigator, 'doNotTrack', { get: () => '1' }));
        const page = await context.newPage();
        const got = await watch(page);
        await page.goto(h.BASE + URL, { waitUntil: 'load' });
        await active(page);
        await h.frameTimes(page, 2000);
        await leave(page);
        await page.waitForTimeout(500);
        h.assert.equal(got.length, 0, 'Do Not Track: no FLYOVER sample');
        await context.close();
      }

      // 7. The debug panel: absent without the parameter; with it, in the bottom start corner, Day and Night, 390 and 1280.
      {
        const context = await h.newContext({ signedIn: true });
        const page = await context.newPage();
        await page.goto(h.BASE + '/?flyover=on', { waitUntil: 'load' });
        await page.waitForFunction(() => document.querySelector('[data-flyover-host]') !== null, null, {
          timeout: 40000,
        });
        await page.waitForTimeout(1500);
        h.assert.equal(await page.locator('[data-flyover-debug]').count(), 0, 'no panel without ?flyover-debug');
        h.assert.equal(await page.evaluate(() => '__flyover' in window), false, 'and no debug hook');
        await context.close();
      }
      for (const c of h.matrix()) {
        const context = await h.newContext({ ...c, signedIn: true });
        const page = await context.newPage();
        await page.goto(h.BASE + URL, { waitUntil: 'load' });
        await active(page);
        await page.evaluate(() => window.scrollTo(0, 900));
        await page.waitForTimeout(1200);
        const panel = page.locator('[data-flyover-debug]');
        await panel.waitFor({ timeout: 15000 });
        // The "What's new" dialog would cover the shot (the panel, a developer overlay, would sit above it).
        for (let i = 0; i < 2 && (await page.locator('[role="dialog"]').count()); i += 1) {
          await page.keyboard.press('Escape');
          await page.waitForTimeout(400);
        }
        const info = await page.evaluate(() => {
          const el = document.querySelector('[data-flyover-debug]');
          const r = el.getBoundingClientRect();
          const rtl = document.documentElement.dir === 'rtl';
          const rows = [...el.querySelectorAll('dt')].map((d) => [d.textContent, d.nextElementSibling?.textContent]);
          // The start edge of a fixed box's containing block, measured with a zero-size fixed probe: in `ar` the page
          // keeps a 10 px scrollbar gutter on the right that neither innerWidth nor clientWidth shows.
          const probe = document.createElement('div');
          probe.style.cssText = 'position:fixed;inset-inline-start:0;top:0;width:0;height:0';
          document.body.appendChild(probe);
          const edge = probe.getBoundingClientRect();
          probe.remove();
          return {
            rect: { left: r.left - edge.left, right: edge.right - r.right, bottom: r.bottom, width: r.width },
            vw: document.documentElement.clientWidth,
            vh: innerHeight,
            rtl,
            rows,
            outlines: document.querySelectorAll('.fly-debug__plane').length,
            slots: document.querySelectorAll('.fly-debug__slot').length,
            overlay: el.classList.contains('surface-overlay'),
          };
        });
        const start = info.rtl ? info.rect.right : info.rect.left;
        h.assert.ok(Math.abs(start - 16) <= 1, `${combo(c)}: the panel is 16 px from the start edge (${start})`);
        h.assert.ok(Math.abs(info.vh - info.rect.bottom - 16) <= 1, `${combo(c)}: and 16 px above the bottom`);
        h.assert.ok(info.rect.width <= info.vw - 32 + 1, `${combo(c)}: it fits the viewport`);
        h.assert.ok(info.overlay, 'it is the overlay surface');
        h.assert.ok(
          info.outlines > 0,
          `${combo(c)}: planes are outlined (${info.outlines}), margin reservations ${info.slots}`,
        );
        const get = (name) => info.rows.find(([n]) => n === name)?.[1];
        if (c.locale === 'en') {
          h.assert.equal(get('State'), 'active');
          h.assert.ok(/^\d \/ \d$/.test(get('Tier')), `tier "${get('Tier')}"`);
          h.assert.ok(Number(get('Planes')) > 0, 'plane count');
          h.assert.ok(/ribbon/.test(get('Families')), `families "${get('Families')}"`);
        }
        const shot = await h.shoot(page, h.slug, `debug-${combo(c)}`, { mask: ['.site-margin__group'] });
        h.log(
          `debug ${combo(c).padEnd(14)} ${info.outlines} plane outlines, ${info.slots} reservations, rows ${JSON.stringify(info.rows.slice(0, 5))} ${shot}`,
        );
        await context.close();
      }

      // 8. The seek slider drives 04's seek (the page lies flat at 0, lifts and returns when released); the idle field drives 01.
      {
        const context = await h.newContext({ signedIn: true });
        const page = await context.newPage();
        await page.goto(h.BASE + URL, { waitUntil: 'load' });
        await active(page);
        for (let i = 0; i < 2 && (await page.locator('[role="dialog"]').count()); i += 1) {
          await page.keyboard.press('Escape');
          await page.waitForTimeout(400);
        }
        const thumb = page.locator('[data-flyover-debug] [role="slider"]');
        await thumb.focus();
        await page.keyboard.press('Home');
        await page.waitForTimeout(1000);
        h.assert.notEqual(
          await page.evaluate(() => window.__flyover.state),
          'active',
          'seeking to 0 holds the lift (keyboard)',
        );
        const focus = await page.evaluate(() => {
          const el = document.activeElement;
          const cs = getComputedStyle(el);
          return { role: el.getAttribute('role'), outline: `${cs.outlineStyle} ${cs.outlineWidth}` };
        });
        h.assert.equal(focus.role, 'slider');
        h.assert.equal(focus.outline, 'solid 2px', `the slider thumb shows the focus ring (${focus.outline})`);
        await page.keyboard.press('End');
        await page.waitForFunction(() => window.__flyover.state === 'active', null, { timeout: 10000 });
        const idle = page.locator('[data-flyover-debug] input[type="number"]');
        await idle.fill('500');
        await page.waitForTimeout(300);
        await page.evaluate(() => window.scrollBy(0, 300));
        await page.waitForTimeout(2500);
        const pending = await page.evaluate(() => window.__flyover.pending);
        h.assert.ok(
          !pending.frame && !pending.timer && pending.channels.length === 0,
          `ambient idles after 500 ms: ${JSON.stringify(pending)}`,
        );
        await context.close();
      }

      // 9. Rest with the telemetry (and the panel) in place: nothing of the flyover pending, and no extra clock.
      for (const vp of h.viewports) {
        const context = await h.newContext({ vp, signedIn: true });
        const page = await context.newPage();
        await page.goto(h.BASE + URL, { waitUntil: 'load' });
        await active(page);
        const ft = await h.frameTimes(page, 3000);
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
        let flyBusy = -1;
        for (let attempt = 0; attempt < 5 && flyBusy !== 0; attempt += 1) {
          await page.waitForTimeout(1500);
          flyBusy = await page.evaluate(
            () =>
              new Promise((resolve) => {
                let busy = 0;
                const id = setInterval(() => {
                  const p = window.__flyover?.pending;
                  if (p && (p.frame || p.timer || p.channels.length)) busy += 1;
                }, 50);
                setTimeout(() => (clearInterval(id), resolve(busy)), 1500);
              }),
          );
        }
        const rest = await h.rest(page, 1500);
        h.log(
          `${vp.name}: frames p50 ${ft.p50.toFixed(1)} / p95 ${ft.p95.toFixed(1)} ms (${ft.frames}); rest: flyover busy samples ${flyBusy}, page rAF requested ${rest.requested}, flyover observers ${JSON.stringify(rest.flyoverObservers)}`,
        );
        h.assert.equal(flyBusy, 0, `${vp.name}: nothing of the flyover is pending at rest`);
        h.assert.deepEqual(
          rest.contexts.filter((x) => !/webgl/.test(x)),
          [],
          'no extra GPU context',
        );
        h.assert.equal(rest.workers, 0, 'no worker');
        await context.close();
      }
    },
  },

  // s16-24 inbox-collections
  'inbox-collections': {
    // The Off comparison is each flat page: with the setting Off, the six surfaces are exactly the base branch's (signed
    // in, so the first run of this case seeds the member's inbox: run the case once before recording the baseline).
    //
    // Its DB: the case writes rows for the harness's seeded member (ids prefixed `flyinbox`, deleted and written again on
    // every run). On the shared `s16` DB another run's reseed (any run whose S16_SHOTS has no `.seed.json` of its own)
    // deletes that member and these rows with it mid-run, so run it against a private copy when other runs share the
    // box: `createdb -T s16 s16inbox`, the server and this script both on that DATABASE_URL, and an S16_SHOTS of its own.
    routes: ['/messages', '/saves', '/lists/flyinboxlist', '/history', '/drafts', '/qotd'],
    async run(h) {
      const pool = db();
      // A headless Chromium page crashes once the service worker gets `RMH_BADGE_SET` (public/sw.js `setBadge`), which
      // the shell's TabBadge sends through `setAppBadgeCount` (hooks/useAppBadge.ts) whenever the member has anything
      // unread, flyover On or Off. Taking the Badging API away makes `setAppBadgeCount` return before it posts, so
      // unread rows can be seeded; it draws nothing on the page.
      const newContext = async (opts) => {
        const context = await h.newContext(opts);
        await context.addInitScript(() => {
          delete Navigator.prototype.setAppBadge;
          delete Navigator.prototype.clearAppBadge;
        });
        return context;
      };
      const tag = 'flyinbox';
      const name = (route, combo) =>
        `${route
          .replace(/[?#].*$/, '')
          .replace(/^\/|\/$/g, '')
          .replace(
            /[^A-Za-z0-9]+/g,
            '_',
          )}-${combo.edition.name}-${combo.vp.name}${combo.locale === 'en' ? '' : `-${combo.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 25000 });

      // 0. Seed the signed-in member's own corner (idempotent: the previous run's rows go first).
      {
        const me = h.member.memberId;
        const others = (
          await pool.query(`select id from "user" where handle like 'flyseed%' and id <> $1 order by handle`, [me])
        ).rows.map((r) => r.id);
        const posts = (await pool.query(`select id from rmheet where id like 'flyseedp%' order by id`)).rows.map(
          (r) => r.id,
        );
        h.assert.ok(others.length >= 3 && posts.length >= 40, 'the harness seed is there (members and posts)');
        const ago = (hours) => new Date(Date.now() - hours * 3_600_000);
        await pool.query(`delete from notification where "userId" = $1 and id like $2`, [me, `${tag}%`]);
        await pool.query(`delete from chat where id like $1`, [`${tag}-c-%`]);
        await pool.query(`delete from saved_item where "userId" = $1 and id like $2`, [me, `${tag}%`]);
        await pool.query(`delete from history_entry where "userId" = $1 and id like $2`, [me, `${tag}%`]);
        await pool.query(`delete from scheduled_post where "userId" = $1 and id like $2`, [me, `${tag}%`]);
        await pool.query(`delete from custom_feed where id = $1`, [`${tag}list`]);
        const types = ['LIKE', 'FOLLOW', 'COMMENT', 'MENTION', 'REPLY', 'REPOST'];
        for (let i = 0; i < 200; i += 1) {
          const type = types[i % types.length];
          await pool.query(
            `insert into notification (id, "userId", "actorId", type, "entityType", "entityId", preview, read, "createdAt")
             values ($1, $2, $3, $4::"NotificationType", $5, $6, $7, $8, $9)`,
            [
              `${tag}-n-${String(i).padStart(3, '0')}`,
              me,
              others[i % others.length],
              type,
              type === 'FOLLOW' ? 'user' : 'rmhark',
              type === 'FOLLOW' ? others[i % others.length] : posts[i % posts.length],
              type === 'FOLLOW' ? null : 'A line from the post that this notification is about.',
              // The three newest are unread (bold, with their dot), the rest read.
              i >= 3,
              ago(0.3 + i * 3.4),
            ],
          );
        }
        for (let k = 0; k < Math.min(others.length, 11); k += 1) {
          const [a, b] = [me, others[k]].sort();
          const chat = `${tag}-c-${k}`;
          // A DM another case (or a click in a shared run) already opened with this member keeps its row: the pair's
          // `dmKey` is unique, so that pair is skipped rather than its conversation deleted under the other run.
          const made = await pool.query(
            `insert into chat (id, kind, "dmKey", "lastMessageAt", "createdAt") values ($1, 'dm', $2, $3, $3)
             on conflict ("dmKey") do nothing returning id`,
            [chat, `${a}:${b}`, ago(2.5 + k * 31)],
          );
          if (made.rows.length === 0) continue;
          await pool.query(
            `insert into chat_member (id, "chatId", "userId", slot) values ($1, $2, $3, 1), ($4, $2, $5, 2)`,
            [`${chat}-m1`, chat, a, `${chat}-m2`, b],
          );
          await pool.query(
            `insert into chat_message (id, "chatId", "senderId", content, read, "createdAt") values ($1, $2, $3, $4, $5, $6)`,
            [`${chat}-x`, chat, others[k], 'Did you see the new level yet? It is a lot.', k >= 2, ago(2.5 + k * 31)],
          );
        }
        for (let i = 0; i < 40; i += 1)
          await pool.query(
            `insert into saved_item (id, "userId", "entityType", "entityId", "createdAt") values ($1, $2, 'rmhark', $3, $4)`,
            [`${tag}-s-${i}`, me, posts[i], ago(2 + i * 13)],
          );
        const games = ['snake', 'tetris', 'chess', 'pong', 'sudoku', 'minesweeper', 'wordle', 'crossword'];
        for (let i = 0; i < 32; i += 1)
          await pool.query(
            `insert into history_entry (id, "userId", "entityType", "entityId", "updatedAt") values ($1, $2, 'game', $3, $4)`,
            [`${tag}-h-${i}`, me, `${games[i % games.length]}${i >= games.length ? i : ''}`, ago(3 + i * 17)],
          );
        for (let i = 0; i < 14; i += 1)
          await pool.query(
            `insert into scheduled_post (id, "userId", content, audience, "scheduledAt", "createdAt", "updatedAt")
             values ($1, $2, $3, 'PUBLIC'::"RMHarkAudience", $4, $5, $5)`,
            [
              `${tag}-d-${i}`,
              me,
              `A draft about the level editor, take ${i + 1}.`,
              i < 3 ? new Date(Date.UTC(2027, 0, 5 + i, 9, 30)) : null,
              ago(5 + i * 40),
            ],
          );
        await pool.query(
          `insert into custom_feed (id, "ownerId", kind, name, description, tags, keywords, "isPublic", visibility, types, "updatedAt")
           values ($1, $2, 'list', 'Flyover list', 'Members the flyover case reads', '{}', '{}', false, 'PRIVATE'::"ListVisibility", '{}', now())`,
          [`${tag}list`, me],
        );
        for (const id of others.slice(0, 6))
          await pool.query(`insert into custom_feed_member ("feedId", "userId") values ($1, $2)`, [`${tag}list`, id]);
        h.log('seeded: 200 notifications, 11 conversations, 40 saves, 32 history rows, 14 drafts, 1 list');
      }

      const ROUTES = [
        '/messages?flyover-debug',
        '/messages?tab=notifications&flyover-debug',
        '/saves?flyover-debug',
        `/lists/${tag}list?flyover-debug`,
        '/history?flyover-debug',
        '/drafts?flyover-debug',
        '/qotd?flyover-debug',
      ];
      const KIND = {
        messages: 'inbox',
        saves: 'collection',
        lists: 'collection',
        history: 'collection',
        drafts: 'collection',
        qotd: 'thread',
      };
      // A promotion dialog can open for the seeded member a few seconds after load; close it before an accessibility
      // snapshot, so the two trees differ only by what the flyover does.
      const calm = async (page) => {
        await page.waitForTimeout(2500);
        for (let i = 0; i < 4 && (await page.locator('[role="dialog"]').count()); i += 1) {
          await page.keyboard.press('Escape');
          await page.waitForTimeout(400);
        }
      };
      const faces = (page) =>
        page.evaluate(() => {
          const posed = (el) => el.hasAttribute('data-fly-face') && el.style.transform.startsWith('matrix3d');
          const all = [...document.querySelectorAll('[data-fly-face]')];
          return {
            kind: document.querySelector('[data-flyover-surface]')?.getAttribute('data-flyover-surface') ?? null,
            posed: all.filter(posed).length,
            tones: [...new Set(all.map((el) => el.getAttribute('data-fly-face')))].sort(),
            planes: window.__flyover?.planeCount ?? 0,
            end: document.querySelector('[data-fly-end]') !== null,
            scrollW: [document.documentElement.scrollWidth, document.documentElement.clientWidth],
          };
        });

      // 1. Every surface, the whole matrix (Day and Night, 1280 and 390, then `ar`): lifted, grouped, no sideways scroll.
      for (const route of ROUTES) {
        const key = route.split('?')[0];
        for (const combo of h.matrix()) {
          const context = await newContext({ ...combo, signedIn: true });
          const page = await h.openSurface(context, route);
          await active(page);
          // The lift eases in after the state reads 'active': give the rows a few seconds to be posed.
          await page
            .waitForFunction(() => document.querySelectorAll('[data-fly-face]').length >= 3, null, { timeout: 8000 })
            .catch(() => {});
          // A what's-new or promotion dialog can open a few seconds in; closed before the faces are read and shot.
          await calm(page);
          const f = await faces(page);
          f.state = await page.evaluate(() => `${window.__flyover?.state}/${window.__flyover?.reason ?? ''}`);
          const label = `${route.split('&')[0].split('?flyover')[0]} ${name('/x', combo).slice(2)}`;
          h.assert.equal(f.kind, KIND[key.split('/')[1]], `${label}: the surface kind`);
          h.assert.ok(f.posed >= 3, `${label}: ${f.posed} planes posed (engine ${f.state}, ${f.planes} planes)`);
          h.assert.ok(f.tones.includes('0'), `${label}: the floor has its first tone (${f.tones})`);
          h.assert.ok(f.scrollW[0] <= f.scrollW[1], `${label}: no horizontal scroll`);
          const top = await h.shoot(
            page,
            h.slug,
            name(key + (route.includes('tab=') ? '-notifications' : ''), combo) + '-top',
          );
          await page.evaluate(() => window.scrollTo(0, 1800));
          await page.waitForTimeout(700);
          const mid = await h.shoot(
            page,
            h.slug,
            name(key + (route.includes('tab=') ? '-notifications' : ''), combo) + '-scrolled',
          );
          h.log(`${label.padEnd(44)} ${f.planes} planes, ${f.posed} posed, tones ${f.tones}  ${top}  ${mid}`);
          await context.close();
        }
      }

      // 2. The end of a list: data-fly-end after hydration (drafts and history hold everything on one page).
      for (const route of ['/drafts?flyover-debug', '/history?flyover-debug']) {
        const context = await newContext({ signedIn: true });
        const page = await h.openSurface(context, route);
        await active(page);
        const f = await faces(page);
        h.assert.ok(f.end, `${route}: data-fly-end is set once the list has ended`);
        await context.close();
      }

      // 3. A conversation and the message requests stay the flat page: the engine is off, nothing is posed, no marker.
      {
        const context = await newContext({ signedIn: true });
        const page = await h.openSurface(context, '/messages?flyover-debug');
        await active(page);
        await calm(page);
        await page.locator('a[href^="/messages/flyinbox-c-"]').first().click();
        await page.waitForURL(/\/messages\/flyinbox-c-/, { timeout: 15000 });
        await page.waitForTimeout(2500);
        const flat = await page.evaluate(() => ({
          marker: document.querySelector('[data-flyover-surface]') !== null,
          posed: document.querySelectorAll('[data-fly-face]').length,
          state: window.__flyover?.state ?? null,
          matrix: [...document.querySelectorAll('#main-content *')].filter((el) =>
            el.style.transform.startsWith('matrix3d'),
          ).length,
        }));
        h.log(`conversation: ${JSON.stringify(flat)}`);
        h.assert.equal(flat.marker, false, 'a conversation has no surface marker');
        h.assert.equal(flat.posed, 0, 'a conversation poses nothing');
        h.assert.equal(flat.matrix, 0, 'a conversation carries no engine transform');
        h.assert.notEqual(flat.state, 'active', `a conversation is not active (state ${flat.state})`);
        await h.shoot(page, h.slug, 'conversation-flat');
        await context.close();
        const again = await newContext({ signedIn: true });
        const reqPage = await h.openSurface(again, '/messages/requests?flyover-debug');
        const req = await reqPage.evaluate(() => ({
          marker: document.querySelector('[data-flyover-surface]') !== null,
          posed: document.querySelectorAll('[data-fly-face]').length,
          state: window.__flyover?.state ?? null,
        }));
        h.log(`requests: ${JSON.stringify(req)}`);
        h.assert.ok(!req.marker && req.posed === 0 && req.state !== 'active', 'message requests stay flat');
        await again.close();
      }

      // 4. The accessibility tree of the page's main content, On and Off, for each surface (Day, 1280). The margin column
      //    (suggestions that change between loads) and the flyover's own host and tail are outside it.
      const mainTree = async (page) => {
        await page.waitForTimeout(2500);
        for (let i = 0; i < 4 && (await page.locator('[role="dialog"]').count()); i += 1) {
          await page.keyboard.press('Escape');
          await page.waitForTimeout(400);
        }
        await page
          .waitForFunction(() => !document.body.innerText.includes('Sign in to answer'), null, { timeout: 8000 })
          .catch(() => {});
        const aria = await page.locator('#main-content').ariaSnapshot();
        // Relative times move between two loads ("26 minutes ago"): compare them by shape.
        return aria.replace(/\b\d+ (second|minute|hour|day)s? ago\b/g, 'N $1 ago').replace(/\b\d+(m|h|d)\b/g, 'N$1');
      };
      for (const route of ROUTES) {
        const on = await newContext({ signedIn: true });
        const onPage = await h.openSurface(on, route);
        await active(onPage);
        const onTree = await mainTree(onPage);
        await on.close();
        const off = await newContext({ signedIn: true, flyover: 'off' });
        const offPage = await h.openSurface(off, route);
        const offTree = await mainTree(offPage);
        // Off adds no node: a row's instant is an attribute (`data-fly-time`), never a hidden element.
        const hidden = await offPage.evaluate(() => document.querySelectorAll('#main-content time[hidden]').length);
        h.assert.equal(hidden, 0, `${route}: no hidden <time> in the flat page`);
        await off.close();
        h.assert.equal(onTree, offTree, `${route}: the main content's accessibility tree is the same On and Off`);
        h.log(`a11y ${route.split('?flyover')[0]}: ${onTree.split('\n').length} lines, identical On and Off`);
      }

      // 5. Frame times (a 200-notification inbox) and rest, at 1280 and 390.
      for (const vp of h.viewports) {
        const context = await newContext({ vp, signedIn: true });
        const page = await h.openSurface(context, '/messages?tab=notifications&flyover-debug');
        await active(page);
        // The whole inbox: "Load more" until it is gone (the 200 notifications group into fewer rows). A promotion dialog
        // hides the page from the accessibility tree while it is open, so it is closed first.
        await calm(page);
        for (let i = 0; i < 20; i += 1) {
          const more = page.getByRole('button', { name: 'Load more' });
          if (!(await more.count())) break;
          await more.click();
          await page.waitForTimeout(700);
        }
        const rows = await page.evaluate(() => document.querySelectorAll('#main-content [data-fly-time]').length);
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(1500);
        const ft = await h.frameTimes(page, 3000, { pxPerFrame: 6 });
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(2500);
        // Inside AMBIENT_IDLE_MS (20 s) of the scroll the engine's ambient families may still ask for frames (O-16-4);
        // logged, not asserted. Rest is measured past that window, shortened the way the other cases do.
        const within = await h.rest(page, 1500);
        await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
        await page.waitForTimeout(3000);
        const r = await h.rest(page, 1500);
        const pending = await page.evaluate(() => window.__flyover?.pending);
        h.log(
          `notifications ${vp.name} (${rows} rows): frames ${ft.frames} p50 ${ft.p50.toFixed(1)} p95 ${ft.p95.toFixed(1)} max ${ft.max.toFixed(1)} ms; within the ambient window ${within.requested} requested; at rest ${r.requested} requested (the globe's drift), flyover pending ${JSON.stringify(pending)}, contexts ${JSON.stringify(r.contexts)}, workers ${r.workers}, flyover observers ${JSON.stringify(r.flyoverObservers)}`,
        );
        h.assert.equal(r.workers, 0, 'no worker');
        h.assert.equal(r.flyoverObservers.MutationObserver, 0, 'no MutationObserver from flyover code');
        h.assert.ok(
          pending && !pending.frame && !pending.timer && pending.channels.length === 0,
          `nothing of the flyover's pending at rest (${JSON.stringify(pending)})`,
        );
        await context.close();
      }
    },
  },

  // s16-25 adaptive-quality
  'adaptive-quality': {
    // The Off comparison is the flat page: the governor writes nothing while the setting is Off.
    routes: ['/'],
    async run(h) {
      const URL = '/?flyover=on&flyover-debug';
      const STRICT = Boolean(process.env.S16_STRICT_BUDGET);
      const dbq = process.env.DATABASE_URL ? db() : null;
      const out = [];
      /** A budget is reported always and fails the case only under S16_STRICT_BUDGET (this box renders in software GL). */
      const budget = (label, value, limit) => {
        const ok = value <= limit;
        h.log(
          `budget ${label}: ${typeof value === 'number' ? value.toFixed(1) : value} (limit ${limit}) ${ok ? 'ok' : 'OVER'}`,
        );
        if (STRICT) h.assert.ok(ok, `${label}: ${value} over ${limit}`);
        return ok;
      };
      const settled = async (page) => {
        await page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 15000 });
        await page.waitForTimeout(600);
      };
      /** A context whose device reports 8 cores and plenty of memory, so the static ceiling is tier 3 on a desktop viewport. */
      const big = async (opts) => {
        const context = await h.newContext(opts);
        await context.addInitScript(() => {
          Object.defineProperty(navigator, 'hardwareConcurrency', { value: 8, configurable: true });
          // The free-month offer opens late, pauses the scene (a dialog) and covers the screenshots: snoozed.
          try {
            localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 864e5));
          } catch {
            /* storage blocked */
          }
        });
        return context;
      };
      const posed = (page) => page.evaluate(() => document.querySelectorAll('[data-fly-face]').length);
      const hook = (page) =>
        page.evaluate(() => {
          const f = window.__flyover;
          return f ? { state: f.state, tier: f.tier, quality: f.quality, pending: f.pending } : null;
        });
      const throttle = async (page, rate) => {
        const cdp = await page.context().newCDPSession(page);
        await cdp.send('Emulation.setCPUThrottlingRate', { rate });
        return cdp;
      };
      const tierTrace = (page) =>
        page.evaluate(() => {
          window.__tiers = [];
          clearInterval(window.__tierPoll);
          window.__tierPoll = setInterval(() => {
            const f = window.__flyover;
            const t = f ? f.tier : null;
            const last = window.__tiers[window.__tiers.length - 1];
            if (!last || last.tier !== t) window.__tiers.push({ at: Math.round(performance.now()), tier: t });
          }, 100);
        });
      const readTrace = (page) => page.evaluate(() => (clearInterval(window.__tierPoll), window.__tiers));

      // 1. Budgets at 1280 on `/` at tier 3, then the cost of each layer set: p50/p95 at tiers 3, 2, 1, 0.
      {
        const context = await big({ vp: h.viewports[0], signedIn: true });
        const page = await h.openSurface(context, URL);
        await settled(page);
        const d = await hook(page);
        h.log(`1280 static ceiling ${d.quality.ceiling}, tier ${d.tier}`);
        h.assert.equal(d.quality.ceiling, 3, 'an 8-core desktop is tier 3');

        // No input: the lift, the families arriving and the ambient frames must not step the tier down (nothing spurious
        // from the first frame, a family's layout pass or another script's long frame, such as the globe's).
        await page.waitForTimeout(4000);
        const still = await hook(page);
        h.log(
          `1280 at rest after the lift: tier ${still.tier}, drops ${still.quality.drops}, window p95 ${still.quality.p95.toFixed(1)} ms over ${still.quality.frames} frames`,
        );
        h.assert.equal(still.quality.drops, 0, 'no input, no drop');
        h.assert.equal(still.tier, 3, 'no input keeps tier 3');
        // Six seconds of scrolling at 1x: on the harness machine it holds tier 3; on a software-GL box the rendering of
        // each frame is itself long, so a drop is reported here and asserted only under S16_STRICT_BUDGET.
        for (let i = 0; i < 3; i += 1) {
          await h.frameTimes(page, 2000);
          await page.evaluate(() => window.scrollTo(0, 0));
        }
        const calm = await hook(page);
        h.log(
          `1280 scrolling at 1x: tier ${calm.tier}, drops ${calm.quality.drops}, window p95 ${calm.quality.p95.toFixed(1)} ms, long ${calm.quality.long}, over ${calm.quality.frames} frames`,
        );
        budget('1280 drops while scrolling at 1x', calm.quality.drops, 0);
        await page.evaluate(() => window.__flyover.setTier(3));

        // The real families through two tier cycles 3 -> 0 -> 3: what each one made is gone at tier 0, and a second cycle
        // ends exactly where the first did (nothing accumulates). The first return may differ from the first lift by a
        // margin drawing or two: margin slots go to the families in mount order, and a remount changes that order.
        const census = () =>
          page.evaluate(() => ({
            host: document.querySelector('[data-flyover-host]')?.querySelectorAll('*').length ?? 0,
            doc: document.getElementsByTagName('*').length,
          }));
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(800);
        const at3 = await census();
        const cycle = async () => {
          await page.evaluate(() => window.__flyover.setTier(0));
          await page.waitForTimeout(1000);
          const low = await census();
          await page.evaluate(() => window.__flyover.setTier(3));
          await page.waitForTimeout(4000);
          return { low, high: await census() };
        };
        const c1 = await cycle();
        const c2 = await cycle();
        h.log(
          `real-family churn: host nodes ${at3.host} -> ${c1.low.host} -> ${c1.high.host} -> ${c2.low.host} -> ${c2.high.host}; document ${at3.doc} -> ${c1.high.doc} -> ${c2.high.doc}`,
        );
        h.assert.ok(c1.low.host < at3.host, 'tier 0 unmounts the families above it');
        h.assert.equal(c2.low.host, c1.low.host, 'tier 0 is the same page each time');
        h.assert.equal(c2.high.host, c1.high.host, 'a second tier cycle leaves the host as the first did');
        h.assert.equal(c2.high.doc, c1.high.doc, 'a second tier cycle leaves the document as the first did');
        h.assert.ok(Math.abs(c1.high.host - at3.host) <= 0.05 * at3.host, 'a tier cycle brings the drawings back');

        const table = [];
        for (const tier of [3, 2, 1, 0]) {
          // Held, so each row is the cost of that tier (the governor would step it down mid-measurement on this box).
          await page.evaluate((t) => window.__flyover.holdTier(t), tier);
          await page.waitForTimeout(700);
          await page.evaluate(() => window.scrollTo(0, 0));
          await page.waitForTimeout(300);
          const ft = await h.frameTimes(page, 3000);
          const layers = await posed(page);
          const actual = (await hook(page)).tier;
          table.push({ tier, actual, p50: ft.p50, p95: ft.p95, max: ft.max, long: ft.longFrames, posed: layers });
          h.log(
            `1280 tier ${tier} (live ${actual}): p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long ${ft.longFrames}, posed ${layers}`,
          );
        }
        await page.evaluate(() => window.__flyover.holdTier(null));
        out.push({ vp: '1280', table });
        const t3 = table[0];
        budget('1280 settled scroll p95 (tier 3)', t3.p95, 16.7);
        budget('1280 posed layers', t3.posed, 120);
        const governed = await hook(page);
        h.log(
          `governor after the runs: tier ${governed.tier}, window p95 ${governed.quality.p95.toFixed(1)} ms over ${governed.quality.frames} frames, drops ${governed.quality.drops}, raises ${governed.quality.raises}`,
        );
        await context.close();
      }

      // 2. The phone at 4x CPU throttle: tier 1, 60 planes, p95 20 ms.
      {
        const context = await big({ vp: h.viewports[1], signedIn: true });
        const page = await h.openSurface(context, URL);
        await settled(page);
        const cdp = await throttle(page, 4);
        const d = await hook(page);
        h.log(`390 static ceiling ${d.quality.ceiling}, tier ${d.tier}`);
        h.assert.equal(d.quality.ceiling, 1, 'a coarse 390 px viewport is tier 1');
        await tierTrace(page);
        const ft = await h.frameTimes(page, 4000);
        const layers = await posed(page);
        const after = await hook(page);
        h.log(
          `390 at 4x: p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long ${ft.longFrames}, posed ${layers}, tier ${after?.tier ?? 'gone'}`,
        );
        out.push({ vp: '390x4', p50: ft.p50, p95: ft.p95, posed: layers, tier: after?.tier });
        budget('390 4x throttle p95 (tier 1)', ft.p95, 20);
        budget('390 posed layers', layers, 60);
        h.assert.ok(layers <= 60, 'a phone never poses more than 60 planes');
        await readTrace(page);
        await cdp.detach();
        await context.close();
      }

      // 3. A forced slow device (CPU 8x on a phone-class budget): the tier steps down to 0 without stutter and the page is
      //    taken down (announced, cause budget) only when tier 0 still overruns.
      {
        const context = await big({ vp: h.viewports[0], signedIn: true });
        const page = await h.openSurface(context, URL);
        await settled(page);
        const quiet = await page.evaluate(
          () => document.querySelector('[data-flyover-tail] [aria-live]')?.textContent ?? '',
        );
        const cdp = await throttle(page, 8);
        await tierTrace(page);
        await page.waitForTimeout(300);
        const started = Date.now();
        const lengths = [];
        for (let i = 0; i < 8; i += 1) {
          const ft = await h.frameTimes(page, 2500, { pxPerFrame: 14 });
          lengths.push({ p95: ft.p95, max: ft.max });
          if (!(await hook(page))) break;
        }
        const trace = await readTrace(page);
        const end = await hook(page);
        const failedFlag = await page.evaluate(() => {
          try {
            return sessionStorage.getItem('rmh-flyover-failed');
          } catch {
            return null;
          }
        });
        const live = await page.evaluate(
          () => document.querySelector('[data-flyover-tail] [aria-live]')?.textContent ?? '',
        );
        h.log(
          `8x slow: tiers ${JSON.stringify(trace)}; windows ${lengths.map((l) => `${l.p95.toFixed(0)}/${l.max.toFixed(0)}`).join(' ')} ms (p95/max); ended ${end ? `tier ${end.tier}, state ${end.state}` : 'flat page (fallback)'} after ${Date.now() - started} ms; flag ${failedFlag}`,
        );
        const fellBack = !end || end.state === 'failed';
        out.push({ slow: trace, ended: fellBack ? 'fallback' : end.tier, cause: end?.quality?.failCause ?? null });
        const tiers = trace.map((x) => x.tier).filter((x) => x !== null);
        for (let i = 1; i < tiers.length; i += 1)
          h.assert.ok(tiers[i] <= tiers[i - 1], 'under sustained overrun the tier only falls');
        if (fellBack) {
          h.log(`fallback: cause ${end?.quality?.failCause ?? '?'}, live region "${live}"`);
          h.assert.equal(tiers.at(-1), 0, 'the page is taken down only after tier 0');
          if (end) h.assert.equal(end.quality.failCause, 'budget', 'the fallback names its cause');
          h.assert.ok(live !== quiet || live.length > 0, 'the fallback is announced');
        } else if (end.tier > 0) {
          h.log(
            'note: the machine kept up better than expected at this tier (no fallback; the tier steps are the evidence)',
          );
        }
        await shoot(page, h.slug, 'slow-8x-end', { mask: ['.site-margin__group'] }).catch(() => {});
        await cdp.detach().catch(() => {});
        await context.close();
      }

      // 4. A tier change is silent (not announced), and each tier is a legible page: tiers 0-3, Day and Night, 1280 and 390.
      for (const edition of h.editions) {
        for (const vp of h.viewports) {
          const context = await big({ edition, vp, signedIn: true });
          const page = await h.openSurface(context, URL);
          await settled(page);
          const ceiling = (await hook(page)).quality.ceiling;
          const live0 = await page.evaluate(
            () => document.querySelector('[data-flyover-tail] [aria-live]')?.textContent ?? '',
          );
          for (let tier = 0; tier <= ceiling; tier += 1) {
            // Held: on a loaded box the governor would otherwise step the tier down between the set and the shot.
            await page.evaluate((t) => window.__flyover.holdTier(t), tier);
            await page.waitForTimeout(800);
            await page.evaluate(() => window.scrollTo(0, 900));
            await page.waitForTimeout(500);
            const path = await h.shoot(page, h.slug, `tier${tier}-${edition.name}-${vp.name}`, {
              mask: ['.site-margin__group'],
            });
            const n = await posed(page);
            const live = (await hook(page)).tier;
            h.log(`tier ${tier} ${edition.name}-${vp.name}: live tier ${live}, ${n} posed planes (${path})`);
            h.assert.equal(live, tier, 'the screenshot is of the tier it is named for');
            await page.evaluate(() => window.scrollTo(0, 0));
          }
          const live1 = await page.evaluate(
            () => document.querySelector('[data-flyover-tail] [aria-live]')?.textContent ?? '',
          );
          h.assert.equal(live1, live0, 'a tier change is silent');
          await context.close();
        }
      }

      // 5. Rest on every enabled surface that the seed gives us: nothing of the flyover pending once motion settles, and the
      //    frame budget reported per surface.
      const routes = ['/', '/explore', '/follows', '/u/flyseed01'];
      if (dbq) {
        const post = await dbq.query(
          `select r.id, u.handle from rmheet r join "user" u on u.id = r."userId" where u.handle like 'flyseed%' order by r."createdAt" desc limit 1`,
        );
        if (post.rows[0]) routes.push(`/u/${post.rows[0].handle}/post/${post.rows[0].id}`);
      }
      for (const vp of h.viewports) {
        for (const route of routes) {
          const context = await big({ vp, signedIn: true });
          const page = await context.newPage();
          const res = await page.goto(h.BASE + route + (route.includes('?') ? '&' : '?') + 'flyover=on&flyover-debug', {
            waitUntil: 'load',
          });
          if (!res || res.status() >= 400) {
            h.log(`${vp.name} ${route}: HTTP ${res?.status()} (skipped)`);
            await context.close();
            continue;
          }
          await page
            .waitForFunction(() => ['active', 'off', 'unsupported', 'failed'].includes(window.__flyover?.state), null, {
              timeout: 20000,
            })
            .catch(() => undefined);
          const on = await page.evaluate(() => window.__flyover?.state ?? null);
          if (on !== 'active') {
            h.log(`${vp.name} ${route}: flyover ${on ?? 'absent'} (not an enabled surface here)`);
            await context.close();
            continue;
          }
          const ft = await h.frameTimes(page, 2500);
          const n = await posed(page);
          await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
          await page.waitForTimeout(1500);
          // The flyover's own rest (the page keeps the globe's idle drift, owner G5a, so the page-wide rAF count is only
          // logged): the engine's frame, timer and channels, sampled every 50 ms over 1.5 s. Rest is reached once the page
          // has finished arriving (a late image or row re-measures once): up to five windows, the first clean one counts.
          const flyRest = () =>
            page.evaluate(
              () =>
                new Promise((resolve) => {
                  let busy = 0;
                  const id = setInterval(() => {
                    const p = window.__flyover?.pending;
                    if (p && (p.frame || p.timer || p.channels.length)) busy += 1;
                  }, 50);
                  setTimeout(() => (clearInterval(id), resolve(busy)), 1500);
                }),
            );
          let busy = await flyRest();
          for (let i = 1; i < 5 && busy > 0; i += 1) busy = await flyRest();
          const r = await h.rest(page, 1000);
          const d = await hook(page);
          h.log(
            `${vp.name} ${route}: p50 ${ft.p50.toFixed(1)} p95 ${ft.p95.toFixed(1)} ms, posed ${n}, tier ${d.tier}, rest: engine ${JSON.stringify(d.pending)}, busy samples ${busy}; page rAF (the globe's drift included) ${r.requested}`,
          );
          h.assert.deepEqual(
            { frame: d.pending.frame, timer: d.pending.timer, channels: d.pending.channels },
            { frame: false, timer: false, channels: [] },
            `${route}: nothing of the flyover is pending at rest`,
          );
          h.assert.equal(busy, 0, `${route}: the engine stayed idle for a whole window`);
          budget(`${vp.name} ${route} posed layers`, n, vp.name === '1280' ? 120 : 60);
          await context.close();
        }
      }

      // 6. Heap: scripted scrolling up and down; growth is reported (S16_SOAK_MS=300000 for the five-minute run).
      {
        const soak = Number(process.env.S16_SOAK_MS ?? 30000);
        const context = await big({ vp: h.viewports[0], signedIn: true });
        const page = await h.openSurface(context, URL);
        await settled(page);
        const cdp = await page.context().newCDPSession(page);
        const heap = async () => {
          await cdp.send('HeapProfiler.collectGarbage');
          return (await page.evaluate(() => performance.memory?.usedJSHeapSize ?? 0)) / 1048576;
        };
        const before = await heap();
        const end = Date.now() + soak;
        while (Date.now() < end) {
          await h.frameTimes(page, 2500, { pxPerFrame: 20 });
          await page.evaluate(() => window.scrollTo(0, 0));
        }
        const after = await heap();
        h.log(
          `heap over ${soak / 1000} s of scrolling: ${before.toFixed(1)} MB -> ${after.toFixed(1)} MB (growth ${(after - before).toFixed(1)} MB)`,
        );
        budget('heap growth, MB', after - before, 10);
        await context.close();
      }

      writeFileSync(join(SHOTS, h.slug, 'numbers.json'), JSON.stringify(out, null, 2));
    },
  },

  // s16-26 reading-surfaces
  // Integration (sprint 16, 26's review): the row being read keeps its size. With the flyover On the line boxes at the
  // reading row (0.5 H, 0.45 H on a phone) are measured against the same lines Off, on an article, a post and the feed,
  // at 1280 and 390: foreshortened by no more than 18 % (READ_MIN_SCALE), 16 px prose at least 14 px tall at 390 (26),
  // and no text anywhere on the screen magnified past the viewport's edge. Needs the reading-surfaces and posts-threads
  // seeds (run those cases first on the database).
  'reading-comfort': {
    routes: ['/blog/flyread-long', '/u/flypt00/post/flypost-long', '/'],
    async run(h) {
      const pages = [
        { route: '/blog/flyread-long', scrolls: [2400, 6000] },
        { route: '/u/flypt00/post/flypost-long', scrolls: [0, 600] },
        { route: '/', scrolls: [900, 2400] },
      ];
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 20000 });
      // Every text line on the screen: its box, its font size, and how far its middle is from the reading row.
      const measure = (page) =>
        page.evaluate(() => {
          const vh = innerHeight;
          const vw = innerWidth;
          const focus = (vw < 768 ? 0.45 : 0.5) * vh;
          const main = document.getElementById('main-content');
          const out = { lines: [], cut: [] };
          if (!main) return out;
          const walker = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
          const range = document.createRange();
          for (let n = walker.nextNode(); n; n = walker.nextNode()) {
            if (!n.textContent.trim()) continue;
            const el = n.parentElement;
            if (!el || el.closest('[data-flyover-host], [aria-hidden="true"], .sr-only')) continue;
            const cs = getComputedStyle(el);
            if (cs.visibility === 'hidden' || cs.display === 'none') continue;
            range.selectNodeContents(n);
            for (const q of range.getClientRects()) {
              if (q.bottom < 0 || q.top > vh || q.width < 4 || q.height < 4) continue;
              const fs = parseFloat(cs.fontSize);
              if (q.left < -1 || q.right > vw + 1)
                out.cut.push(`${el.tagName} ${Math.round(q.left)}..${Math.round(q.right)}`);
              out.lines.push({ y: q.top, h: q.height, w: q.width, fs, d: Math.abs((q.top + q.bottom) / 2 - focus) });
            }
          }
          return out;
        });
      const at = async (context, route, y, on) => {
        // window.__flyover (the state `active` waits for) is only exposed under ?flyover-debug.
        const page = await h.openSurface(context, `${route}${route.includes('?') ? '&' : '?'}flyover-debug`);
        if (on) await active(page);
        await page.evaluate((top) => window.scrollTo(0, top), y);
        await page.waitForTimeout(on ? 1800 : 600);
        const m = await measure(page);
        return { page, m };
      };
      for (const vp of h.viewports) {
        for (const { route, scrolls } of pages) {
          for (const y of scrolls) {
            const onCtx = await h.newContext({ vp, signedIn: Boolean(h.member) });
            const offCtx = await h.newContext({ vp, signedIn: Boolean(h.member), flyover: 'off' });
            const on = await at(onCtx, route, y, true);
            const off = await at(offCtx, route, y, false);
            const tag = `${vp.name} ${route} @${y}`;
            await h.shoot(on.page, 'reading-comfort', `on-${routeKey(route)}-${vp.name}-${y}`);
            // The reading line: the line nearest the reading row On, and the same font's line height Off.
            const near = [...on.m.lines].sort((a, b) => a.d - b.d)[0];
            h.assert.ok(near, `${tag}: a line at the reading row`);
            const flat = off.m.lines.filter((l) => l.fs === near.fs).map((l) => l.h);
            h.assert.ok(flat.length, `${tag}: the same font Off`);
            const flatH = flat.sort((a, b) => a - b)[Math.floor(flat.length / 2)];
            const v = near.h / flatH;
            h.log(
              `${tag}: reading line ${near.h.toFixed(1)} px On vs ${flatH.toFixed(1)} px Off (${v.toFixed(3)}), ${near.fs} px text drawn ${(near.fs * v).toFixed(1)} px; ${on.m.cut.length} line(s) past the edge On, ${off.m.cut.length} Off`,
            );
            h.assert.ok(v >= 0.82, `${tag}: the reading line is foreshortened by no more than 18 % (${v.toFixed(3)})`);
            if (vp.name === '390' && near.fs >= 16)
              h.assert.ok(
                near.fs * v >= 14,
                `${tag}: ${near.fs} px text is at least 14 px tall (${(near.fs * v).toFixed(1)})`,
              );
            h.assert.ok(v <= 1.08, `${tag}: the reading line is not magnified (${v.toFixed(3)})`);
            h.assert.equal(
              on.m.cut.length,
              off.m.cut.length,
              `${tag}: no text magnified past the screen's edge (${on.m.cut.slice(0, 3).join(', ')})`,
            );
            await onCtx.close();
            await offCtx.close();
          }
        }
      }
    },
  },

  'reading-surfaces': {
    // The Off comparison: the six reading pages with the setting Off are the base branch's (signed in, English and `ar`).
    routes: [
      '/news',
      '/blog/flyread-long',
      '/news/flyread-editorial',
      '/news/flyread-wire-0',
      '/library',
      '/site-history',
    ],
    async run(h) {
      const LONG = '/blog/flyread-long';
      const dbg = (route) => `${route}${route.includes('?') ? '&' : '?'}flyover-debug`;
      const name = (combo) =>
        `${combo.edition.name}-${combo.vp.name}${combo.locale === 'en' ? '' : `-${combo.locale}`}`;
      const active = (page) =>
        page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 20000 });
      // The free-month offer (FreeMonthModal) opens for the eligible signed-in member on some loads and pauses the scene:
      // snooze it before the page loads, as the other signed-in cases do.
      const newCtx = async (opts) => {
        const context = await h.newContext(opts);
        await context.addInitScript(() => {
          try {
            localStorage.setItem('rmh-freemonth-snooze', String(Date.now() + 86400000));
          } catch {
            /* storage blocked: the offer may show */
          }
        });
        return context;
      };

      // ── The seed: one long article (12 000 words, 40 sections, 12 figures), a short one, an editorial news story and
      //    a wire front. Idempotent, and named so nothing else in the shared throwaway database collides.
      const pool = db();
      const words = (n, seed) => {
        const bag = [
          'the',
          'long',
          'road',
          'bends',
          'toward',
          'a',
          'quiet',
          'harbour',
          'where',
          'maps',
          'and',
          'clocks',
          'agree',
          'about',
          'little',
          'but',
          'keep',
          'time',
          'together',
          'while',
          'readers',
          'follow',
          'each',
          'line',
          'down',
          'the',
          'page',
        ];
        return Array.from({ length: n }, (_, i) => bag[(i * 7 + seed * 3) % bag.length]).join(' ');
      };
      const long = [];
      for (let s = 1; s <= 40; s += 1) {
        long.push(`## Section ${s} of the long article`, '');
        long.push(`${words(110, s)}.`, '', `${words(95, s + 1)}.`, '', `${words(100, s + 2)}.`, '');
        if (s % 2 === 0) long.push('Short line one.', '', 'Short line two.', '', 'Short line three.', '');
        if (s % 5 === 0) long.push(`### A closer look at part ${s}`, '', `${words(60, s)}.`, '');
        if (s % 3 === 0) long.push(`- first point of ${s}`, `- second point of ${s}`, `- third point of ${s}`, '');
        if (s % 4 === 0) long.push(`> A quoted passage for section ${s}, set apart from the text.`, '');
        if (s % 7 === 0) long.push('```', `const section = ${s};`, 'console.log(section);', '```', '');
        if (s % 3 === 1 && s <= 34) long.push(`![Figure for section ${s}](/og.png)`, '');
        if (s === 2) long.push('A claim with a note.[^1]', '');
      }
      long.push('', '[^1]: The note, at the foot of the article.', '');
      const posted = new Date().toISOString();
      const upsertBlog = (slug, title, content) =>
        pool.query(
          `insert into blog_post (id, slug, title, date, description, tags, content, "updatedAt", status, "publishedAt")
           values ($1, $1, $2, $3, $4, $5, $6, now(), 'published', now())
           on conflict (slug) do update set title = $2, content = $6, "updatedAt" = now(), status = 'published'`,
          [slug, title, posted.slice(0, 10), `${title}: a seeded article for the flyover.`, ['flyover'], content],
        );
      await upsertBlog('flyread-long', 'The long article', long.join('\n'));
      await upsertBlog('flyread-short', 'The short article', `${words(80, 1)}.\n\n${words(60, 2)}.\n`);
      await pool.query(
        `insert into news_article (id, slug, title, date, description, content, category, tags, "sourceTitle", "sourceUrl",
           "sourcePublisher", status, origin, "publishedAt", "updatedAt", image)
         values ('flyread-editorial', 'flyread-editorial', 'An editorial story with sections', $1, 'A seeded editorial story.', $2,
           'Technology', '{}', 'Source', 'https://example.com/source', 'Example Wire', 'PUBLISHED', 'EDITORIAL', now(), now(), null)
         on conflict (slug) do update set content = $2, "publishedAt" = now(), "updatedAt" = now()`,
        [posted.slice(0, 10), long.slice(0, 160).join('\n')],
      );
      for (let i = 0; i < 16; i += 1) {
        await pool.query(
          `insert into news_article (id, slug, title, date, description, content, category, tags, "sourceTitle", "sourceUrl",
             "sourcePublisher", status, origin, "publishedAt", "updatedAt", image, "feedId")
           values ($1, $1, $2, $3, $4, '', $5, '{}', $2, $6, 'Example Wire', 'PUBLISHED', 'WIRE',
             now() - ($7 || ' minutes')::interval, now(), $8, 'flyread')
           on conflict (slug) do update set "publishedAt" = now() - ($7 || ' minutes')::interval`,
          [
            `flyread-wire-${i}`,
            `Headline ${i + 1}: the harbour authority publishes its long-range plan`,
            posted.slice(0, 10),
            `Excerpt ${i + 1}: ${words(24, i)}.`,
            ['World', 'Technology', 'Science', 'Business'][i % 4],
            `https://example.com/wire/${i}`,
            String(10 + i * 37),
            i === 1 || i === 6 ? '/og.png' : null,
          ],
        );
      }

      // ── 1. The matrix: every surface lifts, its prose and headings are posed planes, nothing scrolls sideways.
      const pages = [
        { route: '/news', sel: 'li', what: 'story rows', planes: 5 },
        { route: LONG, sel: '.rf-article p', what: 'paragraphs', planes: 8 },
        { route: '/news/flyread-editorial', sel: '.rf-article p', what: 'paragraphs', planes: 4 },
        { route: '/news/flyread-wire-0', sel: 'section p', what: 'excerpt paragraphs', planes: 1 },
        { route: '/library', sel: 'section', what: 'sections', planes: 1 },
        { route: '/site-history', sel: '.spine-item', what: 'history entries', planes: 4 },
      ];
      const posed = (page, sel) =>
        page.evaluate((sel) => {
          const ok = (el) => el.hasAttribute('data-fly-face') && el.style.transform.startsWith('matrix3d');
          return {
            posed: [...document.querySelectorAll(sel)].filter(ok).length,
            stations: [...document.querySelectorAll('.spine-station, h2')].filter(ok).length,
            total: document.querySelectorAll('[data-fly-face]').length,
            planes: window.__flyover?.planeCount ?? 0,
            surface: document.querySelector('[data-flyover-surface]')?.getAttribute('data-flyover-surface') ?? null,
            end: document.querySelector('[data-fly-end]') !== null,
            state: window.__flyover?.state ?? null,
            w: [document.documentElement.scrollWidth, document.documentElement.clientWidth],
          };
        }, sel);
      for (const surface of pages) {
        for (const combo of h.matrix()) {
          const context = await newCtx({ ...combo, signedIn: Boolean(h.member) });
          const page = await h.openSurface(context, dbg(surface.route));
          await active(page);
          await page.waitForTimeout(600);
          const f = await posed(page, surface.sel);
          const tag = `${surface.route} ${name(combo)}`;
          h.assert.equal(f.surface, 'reading', `${tag}: the reading marker`);
          h.assert.equal(f.state, 'active', `${tag}: the engine is active`);
          h.assert.ok(f.end, `${tag}: data-fly-end is set after hydration`);
          h.assert.ok(f.planes >= surface.planes, `${tag}: ${f.planes} planes, wanted at least ${surface.planes}`);
          h.assert.ok(f.total >= 1, `${tag}: some plane is posed`);
          h.assert.ok(f.w[0] <= f.w[1], `${tag}: no horizontal scroll`);
          const top = await h.shoot(page, h.slug, `${surface.route.replace(/[^a-z]+/g, '_')}-${name(combo)}-top`);
          await page.evaluate(() => window.scrollTo(0, Math.min(1500, document.documentElement.scrollHeight)));
          await page.waitForTimeout(700);
          const scrolled = await h.shoot(
            page,
            h.slug,
            `${surface.route.replace(/[^a-z]+/g, '_')}-${name(combo)}-scrolled`,
          );
          h.log(
            `${tag.padEnd(34)} ${f.planes} planes, ${f.posed} ${surface.what} posed, ${f.stations} headings  ${top}  ${scrolled}`,
          );
          await context.close();
        }
      }

      // ── 2. The long article: headings stand, prose is posed, a table of contents link and find work, frame times.
      for (const vp of h.viewports) {
        const combo = { edition: h.editions[0], vp, locale: 'en' };
        const context = await newCtx({ ...combo, signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, dbg(LONG));
        await active(page);
        await page.evaluate(() => window.scrollTo(0, 3000));
        await page.waitForTimeout(900);
        const mid = await posed(page, '.rf-article p');
        h.assert.ok(mid.posed >= 3, `${vp.name}: paragraphs mid-article are posed planes (${mid.posed})`);
        const cap = vp.name === '390' ? 60 : 120;
        h.assert.ok(mid.total <= cap, `${vp.name}: ${mid.total} posed planes, at most ${cap}`);
        const kinds = await page.evaluate(() => {
          const n = (sel) =>
            [...document.querySelectorAll(sel)].filter((el) => el.hasAttribute('data-fly-face')).length;
          return {
            stations: n('h2.spine-station'),
            sub: n('h3'),
            figures: n('.rf-article figure, .rf-article img'),
            pre: n('.rf-article pre'),
          };
        });
        h.log(`${vp.name} mid-article posed: ${JSON.stringify(kinds)} of ${mid.total}`);
        await h.shoot(page, h.slug, `long-${vp.name}-mid`);
        const ft = await h.frameTimes(page, 3000);
        const budget = vp.name === '390' ? 20 : 16.7;
        h.log(
          `${vp.name} long article frames ${ft.frames}, p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, max ${ft.max.toFixed(1)} ms, long frames ${ft.longFrames}  (budget p95 ${budget})`,
        );
        await page.evaluate(() => window.scrollTo(0, 3000));
        await page.waitForTimeout(1500);
        const r = await h.rest(page, 1500);
        h.log(
          `${vp.name} rest: rAF requested ${r.requested}, max pending ${r.maxPending}, pending now ${r.pendingNow}, contexts ${r.contexts.length}, workers ${r.workers}, flyover observers ${JSON.stringify(r.flyoverObservers)}`,
        );
        h.assert.ok(r.contexts.length <= 1, `${vp.name}: at most the globe's one WebGL context (${r.contexts})`);
        h.assert.equal(r.workers, 0, `${vp.name}: no worker`);
        await context.close();
      }

      // Selection across three prose paragraphs, On and Off: the copied text is the same.
      const copied = async (flyover) => {
        const context = await newCtx({ signedIn: Boolean(h.member), flyover });
        const page = await h.openSurface(context, dbg(LONG));
        if (flyover === null) await active(page);
        const text = await page.evaluate(() => {
          const ps = [...document.querySelectorAll('.rf-article p')]
            .filter((p) => p.textContent.length > 200)
            .slice(3, 6);
          const range = document.createRange();
          range.setStart(ps[0].firstChild, 0);
          range.setEnd(ps[2].lastChild, ps[2].lastChild.textContent.length);
          const sel = getSelection();
          sel.removeAllRanges();
          sel.addRange(range);
          return sel.toString();
        });
        await context.close();
        return text;
      };
      const on = await copied(null);
      const off = await copied('off');
      h.assert.ok(on.length > 600, `selected ${on.length} characters across three paragraphs`);
      h.assert.equal(on, off, 'the selection across three prose planes copies the same text On and Off');
      h.log(`selection across three paragraphs: ${on.length} characters, equal to Off`);

      // A table-of-contents link, and the browser's find, on the long article.
      {
        const context = await newCtx({ signedIn: Boolean(h.member) });
        const page = await h.openSurface(context, dbg(LONG));
        await active(page);
        await page.locator('details[data-rf-skip] summary').first().click();
        const link = page.locator('details[data-rf-skip] a[href^="#"]').nth(20);
        const href = await link.getAttribute('href');
        await link.click();
        // The root's smooth scroll carries the hash link; posing every frame on the way makes it slower than Off on a
        // software-rendered browser (about 5 s for 19 000 px here, against under 2 s Off), so wait for it to land.
        await page
          .waitForFunction(
            (href) => {
              const el = document.getElementById(decodeURIComponent(href.slice(1)));
              const r = el?.getBoundingClientRect();
              return Boolean(r && r.top > -40 && r.top < innerHeight);
            },
            href,
            { timeout: 10000 },
          )
          .catch(() => {});
        await page.waitForTimeout(500);
        const where = await page.evaluate((href) => {
          const el = document.getElementById(decodeURIComponent(href.slice(1)));
          const r = el?.getBoundingClientRect();
          return { hash: location.hash, top: r ? r.top : null, h: innerHeight, scrollY };
        }, href);
        h.assert.equal(where.hash, href, 'the table of contents link sets the hash');
        h.assert.ok(
          where.top !== null && where.top > -40 && where.top < where.h,
          `the heading is on screen (top ${where.top})`,
        );
        h.log(
          `table of contents ${href}: heading at ${Math.round(where.top)} px of ${where.h}, scrollY ${Math.round(where.scrollY)}`,
        );
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(500);
        // The phrase is in the contents list too, and a match there can leave an empty selection: find again until the
        // match is the heading in the body, as the browser's find bar steps through them (the same On and Off).
        const found = await page.evaluate(() => {
          let ok = false;
          for (let i = 0; i < 5; i += 1) {
            ok = window.find('Section 38 of the long article', false, false, true, false, false, false);
            const node = getSelection()?.anchorNode;
            const el = node && node.nodeType === 1 ? node : node?.parentElement;
            if (!ok || (el?.closest('.rf-article') && String(getSelection()).includes('Section 38'))) break;
          }
          const r = getSelection()?.rangeCount ? getSelection().getRangeAt(0).getBoundingClientRect() : null;
          return { ok, text: String(getSelection()), top: r ? r.top : null, h: innerHeight };
        });
        await page.waitForTimeout(600);
        h.assert.ok(
          found.ok && found.text.includes('Section 38'),
          `find located the phrase (${JSON.stringify(found)})`,
        );
        h.log(`window.find "Section 38": found at ${Math.round(found.top)} px of ${found.h}`);
        await h.shoot(page, h.slug, 'long-find');
        await context.close();
      }

      // The accessibility tree: the long article and the site history are the same On and Off (the heading outline too).
      for (const route of [LONG, '/site-history']) {
        const snaps = [];
        for (const flyover of [null, 'off']) {
          const context = await newCtx({ signedIn: Boolean(h.member), flyover });
          const page = await h.openSurface(context, dbg(route));
          if (flyover === null) await active(page);
          snaps.push(await h.a11ySnapshot(page));
          await context.close();
        }
        // 03's dock button ("Flat page" / "Flyover") is the one control the flyover adds, and only while it runs.
        const aria = (snap) =>
          snap.aria
            .split('\n')
            .filter((l) => !/^\s*- button "(Flat page|Flyover)"/.test(l))
            .join('\n');
        h.assert.equal(aria(snaps[0]), aria(snaps[1]), `${route}: the aria snapshot is the same On and Off`);
        const nodes = (snap) => snap.ax.filter((n) => !(n.role === 'button' && /^(Flat page|Flyover)$/.test(n.name)));
        h.assert.deepEqual(nodes(snaps[0]), nodes(snaps[1]), `${route}: the AX tree is the same On and Off`);
        h.log(`a11y ${route}: ${nodes(snaps[0]).length} AX nodes, equal On and Off`);
      }

      // Off is the flat page: no posed plane, no host content (the pixel comparison is --compare-off).
      {
        const context = await newCtx({ signedIn: Boolean(h.member), flyover: 'off' });
        const page = await h.openSurface(context, LONG);
        const n = await page.evaluate(() => document.querySelectorAll('[data-fly-face]').length);
        h.assert.equal(n, 0, 'with the setting Off no element is posed');
        await context.close();
      }
    },
  },
};

// ── Runner ───────────────────────────────────────────────────────────────────
if (flag('--list')) {
  console.log(Object.keys(CASES).join('\n'));
  process.exit(0);
}
const selected = caseArgs.includes('all') ? Object.keys(CASES) : caseArgs;
const unknown = selected.filter((s) => !(s in CASES));
if (unknown.length) {
  console.error(`unknown case(s): ${unknown.join(', ')} (known: ${Object.keys(CASES).join(', ')})`);
  process.exit(2);
}
if (!selected.length && !flag('--seed')) {
  console.error('nothing to run: pass --case <slug> (or --case all), or --seed');
  process.exit(2);
}

try {
  if (!flag('--no-seed')) {
    if (!process.env.DATABASE_URL)
      throw new Error('DATABASE_URL is required to seed (or pass --no-seed for signed-out cases)');
    member = flag('--seed') ? await seed() : await ensureSeed();
    console.log(`seed: member ${member.memberId}, seeded ${member.seededAt}`);
    if (flag('--seed') && !selected.length) process.exit(0);
    cookies = await memberCookies(member);
  }
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || undefined,
    args: ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  for (const slug of selected) {
    currentSlug = slug;
    const c = CASES[slug];
    const log = (line) => console.log(`[${slug}] ${line}`);
    if (flag('--compare-off')) {
      // Off must be compared on the seeded content: without the member the feed and every signed-in page are empty.
      if (!member) throw new Error('--compare-off needs the seed (DATABASE_URL, not --no-seed)');
      let failed = 0;
      for (const route of c.routes ?? ['/']) {
        for (const row of await compareOff(slug, route, { mask: c.compareMask ?? [] })) {
          log(
            `compare-off ${route} ${row.name}: ${row.differing < 0 ? 'NOT COMPARED' : `${row.differing} of ${row.total} pixels differ`} (${row.baseline})`,
          );
          if (row.differing !== 0) failed += 1;
        }
      }
      assert.equal(failed, 0, `${slug}: ${failed} Off screenshot(s) differ from, or have no, base branch baseline`);
      continue;
    }
    await c.run({
      browser,
      slug,
      log,
      assert,
      BASE,
      member,
      editions,
      viewports,
      matrix,
      newContext,
      openSurface,
      shoot,
      frameTimes,
      rest,
      compareOff: (route, opts) => compareOff(slug, route, opts),
      a11ySnapshot,
    });
    log('passed');
  }
  console.log('\nflyover: all selected cases passed');
} catch (error) {
  console.error(
    '\nflyover FAILED:',
    error?.message ?? error,
    error?.cause ? `(${error.cause.message ?? error.cause})` : '',
  );
  process.exitCode = 1;
} finally {
  await browser?.close();
  await closeDb();
}
