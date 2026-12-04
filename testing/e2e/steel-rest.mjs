// ─────────────────────────────────────────────────────────────────────────────
// Steel section 17 browser check: the site tier is at rest, and the phone globe opens and closes.
//
//   pnpm build && PORT=7005 node .output/server/index.mjs
//   BASE_URL=http://localhost:7005 node testing/e2e/steel-rest.mjs
//   CHROMIUM_PATH=/path/to/chrome …           # optional: a specific browser
//
// For `/`, `/terms` and `/settings`, with the window sampled over 1.5 s once the page has settled:
//   B3, R5   no requestAnimationFrame callback is pending and none is requested
//   B3, V1   at most one WebGL context is created (HTMLCanvasElement and OffscreenCanvas getContext are wrapped before
//            any page script runs), and no Worker is constructed
// Then at 390 x 844, on `/`:
//   G7       the docked globe is a button with aria-expanded=false that controls a nav
//   G2       a tap opens it: aria-expanded flips, data-open is set, the pins are visible and inside the viewport
//   G4, G7   Escape closes it, and focus returns to the button
//   V9       once the 360 ms move is over, frames stop again (nothing pending, nothing requested)
//
// Every check above runs with the flyover OFF (`localStorage['rmh-flyover'] = 'off'` before load): the original
// experience is held exactly as it was. Sprint 16 adds a flyover pass (docs/autonomous/sprint-16/plan.md §Gates), on
// `/?flyover=on&flyover-debug` at 1280 x 900 with motion allowed:
//   O-16-4   at most one WebGL context (the globe's), no Worker, no MutationObserver from flyover code, exactly one
//            ResizeObserver (observing the surface root and `main`) and one IntersectionObserver from flyover code
//   P-4      no flyover frame pending or requested within 1.2 s of `__flyover.setAmbientIdleMs(500)` with no input, of
//            `visibilitychange` to hidden, of opening the globe, and of turning the flyover off. Frames are told apart
//            by the chunk in the call stack: the page itself still has the globe's idle drift (bounded by its own block
//            below), so the pass counts the frames requested BY FLYOVER CODE
// Exits 1 on the first failure.
// ─────────────────────────────────────────────────────────────────────────────
import assert from 'node:assert/strict';
import { chromium } from 'playwright';

const BASE = (process.env.BASE_URL ?? 'http://localhost:7005').replace(/\/$/, '');
const ROUTES = ['/', '/terms', '/settings'];
const WINDOW_MS = 1500;

/** Runs before any page script: the flyover is OFF, so the original experience is what is measured. */
function flyoverOff() {
  try {
    localStorage.setItem('rmh-flyover', 'off');
  } catch {
    /* storage blocked: the page still renders */
  }
}

/** Runs before any page script: counts what B3 forbids. */
function instrument() {
  const stats = {
    pending: new Set(),
    requested: 0,
    // The same two counts for frames requested by flyover code (the lazy boot chunk's scheduler, the only caller).
    flyoverRequested: 0,
    flyoverPending: new Set(),
    contexts: [],
    workers: 0,
    observers: { ResizeObserver: 0, MutationObserver: 0, IntersectionObserver: 0 },
    flyoverObservers: { ResizeObserver: 0, MutationObserver: 0, IntersectionObserver: 0 },
  };
  Object.defineProperty(window, '__rest', { value: stats });

  const raf = window.requestAnimationFrame.bind(window);
  const caf = window.cancelAnimationFrame.bind(window);
  const fromFlyover = () => /\/assets\/(?:boot|flyover)[-.]/.test(new Error().stack ?? '');
  window.requestAnimationFrame = (cb) => {
    stats.requested += 1;
    const mine = fromFlyover();
    if (mine) stats.flyoverRequested += 1;
    const id = raf((t) => {
      stats.pending.delete(id);
      stats.flyoverPending.delete(id);
      cb(t);
    });
    stats.pending.add(id);
    if (mine) stats.flyoverPending.add(id);
    return id;
  };
  window.cancelAnimationFrame = (id) => {
    stats.pending.delete(id);
    stats.flyoverPending.delete(id);
    caf(id);
  };

  const GL = /^(experimental-)?webgl2?$/;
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

  // B3: the observers. Flyover code is the lazy boot chunk and the engine's modules; their source URLs name "flyover"
  // or "boot" (the same test testing/e2e/flyover.mjs uses).
  for (const name of ['ResizeObserver', 'MutationObserver', 'IntersectionObserver']) {
    const Native = window[name];
    if (!Native) continue;
    window[name] = class extends Native {
      constructor(...args) {
        super(...args);
        stats.observers[name] += 1;
        if (/flyover|boot/i.test(new Error().stack ?? '')) stats.flyoverObservers[name] += 1;
      }
    };
  }
}

/**
 * Wait (up to 12 s) until the page's own frame rate has been the globe's drift for 2.4 s in a row: a scroll or the
 * flyover's kick spins it for about three seconds, and the kicked spin can begin a beat after the lift ends, so one
 * quiet window before it is not rest. A loop that never stops still fails: the sample after this asserts the rate.
 */
async function settleGlobe(page) {
  const read = () => page.evaluate(() => window.__rest.requested - window.__rest.flyoverRequested);
  // The kick follows the lift's end, and a lift of 800 ms takes seconds to draw on a box that paints a dozen frames a
  // second (software GL): the quiet before it is not rest. Look for the kick first (up to 6 s), then for the quiet.
  for (let i = 0, kicked = false; i < 15 && !kicked; i += 1) {
    const a = await read();
    await page.waitForTimeout(400);
    kicked = ((await read()) - a) / 0.4 > 36;
  }
  let quiet = 0;
  for (let i = 0; i < 30 && quiet < 6; i += 1) {
    const a = await read();
    await page.waitForTimeout(400);
    quiet = ((await read()) - a) / 0.4 <= 36 ? quiet + 1 : 0;
  }
}

/** Sample the page for `ms`: requests made, and the most callbacks ever pending at once. */
async function sampleRest(page, ms) {
  return page.evaluate(
    (ms) =>
      new Promise((resolve) => {
        const s = window.__rest;
        const startRequested = s.requested;
        const startFlyover = s.flyoverRequested;
        let maxPending = s.pending.size;
        let maxFlyoverPending = s.flyoverPending.size;
        const timer = setInterval(() => {
          maxPending = Math.max(maxPending, s.pending.size);
          maxFlyoverPending = Math.max(maxFlyoverPending, s.flyoverPending.size);
        }, 25);
        setTimeout(() => {
          clearInterval(timer);
          resolve({
            requested: s.requested - startRequested,
            maxPending,
            pendingNow: s.pending.size,
            flyoverRequested: s.flyoverRequested - startFlyover,
            flyoverMaxPending: maxFlyoverPending,
          });
        }, ms);
      }),
    ms,
  );
}

const report = [];
const log = (line) => {
  report.push(line);
  console.log(line);
};

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || undefined,
  args: ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
});

try {
  // ── At rest, on three pages ────────────────────────────────────────────────
  for (const route of ROUTES) {
    // ONE thing on a Steel page moves with nobody touching it: the globe's idle drift (lib/globe, the liquid globe's
    // rotation logic, kept at the owner's request). It is a 15 Hz tick, and it stops under reduced motion, which is
    // how this script measures everything ELSE at rest. The drift itself is bounded in its own block below.
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, reducedMotion: 'reduce' });
    await context.addInitScript(flyoverOff);
    await context.addInitScript(instrument);
    const page = await context.newPage();
    await page.goto(BASE + route, { waitUntil: 'load' });
    // The chrome renderer loads at idle (up to 2 s), then paints its environment in idle slices. Wait for all of it.
    await page.waitForTimeout(4000);
    const rest = await sampleRest(page, WINDOW_MS);
    const stats = await page.evaluate(() => ({
      contexts: [...window.__rest.contexts],
      workers: window.__rest.workers,
    }));
    log(
      `${route.padEnd(10)} rAF requested ${rest.requested}, max pending ${rest.maxPending}, ` +
        `webgl contexts ${stats.contexts.length}, workers ${stats.workers}`,
    );
    assert.equal(rest.requested, 0, `${route}: ${rest.requested} requestAnimationFrame calls at rest`);
    assert.equal(rest.maxPending, 0, `${route}: a requestAnimationFrame callback was pending at rest`);
    assert.ok(stats.contexts.length <= 1, `${route}: ${stats.contexts.length} WebGL contexts (${stats.contexts})`);
    assert.equal(stats.workers, 0, `${route}: ${stats.workers} Worker(s) constructed`);
    await context.close();
  }

  // ── The drift is a low tick, not a frame loop ──────────────────────────────
  {
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    await context.addInitScript(flyoverOff);
    await context.addInitScript(instrument);
    const page = await context.newPage();
    await page.goto(BASE + '/', { waitUntil: 'load' });
    await page.waitForTimeout(5000);
    const drift = await sampleRest(page, WINDOW_MS);
    const perSecond = drift.requested / (WINDOW_MS / 1000);
    log(`drift      ${perSecond.toFixed(1)} requestAnimationFrame calls a second with motion allowed`);
    // 15 ticks a second, each one frame of physics and one redraw of the ball.
    assert.ok(perSecond <= 36, `the idle drift asked for ${perSecond.toFixed(1)} frames a second (limit 36)`);
    await context.close();
  }

  // ── The flyover pass (Sprint 16, O-16-4, P-3, P-4) ─────────────────────────────────────────────────────────
  // Motion allowed, the flyover forced on for this page view, the debug hook on. The engine is a lazy chunk that loads at
  // idle; wait for it to be active, then hold it to its rules.
  {
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    await context.addInitScript(instrument);
    const page = await context.newPage();
    await page.goto(BASE + '/?flyover=on&flyover-debug', { waitUntil: 'load' });
    await page.waitForFunction(() => window.__flyover?.state === 'active' || window.__flyover?.state === 'failed', null, {
      timeout: 15000,
    }).catch(() => undefined);
    const state = await page.evaluate(() => window.__flyover?.state ?? document.documentElement.getAttribute('data-flyover') ?? 'absent');
    if (state !== 'active') {
      // Until 03's eligibility lands, `resolveFlyover` is Wave 0's stub ("unsupported"): the engine is not active
      // anywhere, so there is nothing to hold. Any other state is a failure.
      assert.ok(
        ['absent', 'off', 'unsupported'].includes(state),
        `flyover: the engine did not become active (state ${state})`,
      );
      log(`flyover    SKIPPED: the engine is ${state} (eligibility is not implemented yet)`);
    } else {
      const stats = await page.evaluate(() => ({
        contexts: [...window.__rest.contexts],
        workers: window.__rest.workers,
        fly: { ...window.__rest.flyoverObservers },
      }));
      log(
        `flyover    active: webgl contexts ${stats.contexts.length}, workers ${stats.workers}, ` +
          `ResizeObserver ${stats.fly.ResizeObserver}, IntersectionObserver ${stats.fly.IntersectionObserver}, ` +
          `MutationObserver ${stats.fly.MutationObserver} (from flyover code)`,
      );
      assert.ok(stats.contexts.length <= 1, `flyover: ${stats.contexts.length} WebGL contexts (${stats.contexts})`);
      assert.equal(stats.workers, 0, 'flyover: no Worker');
      assert.equal(stats.fly.MutationObserver, 0, 'flyover: no MutationObserver constructed by flyover code');
      assert.equal(stats.fly.ResizeObserver, 1, 'flyover: exactly one ResizeObserver from flyover code');
      assert.equal(stats.fly.IntersectionObserver, 1, 'flyover: exactly one IntersectionObserver from flyover code');

      // 1. Idle: no input, the ambient timeout shortened to 500 ms. The lift's end kicks the globe (feature 09), which
      // coasts for about three seconds; the idle rate is the drift's once it has come to rest.
      await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
      await settleGlobe(page);
      await page.waitForTimeout(1200);
      const idle = await sampleRest(page, WINDOW_MS);
      log(
        `flyover    idle: flyover rAF requested ${idle.flyoverRequested}, max pending ${idle.flyoverMaxPending} ` +
          `(the page's own, the globe's idle drift: ${idle.requested})`,
      );
      assert.equal(idle.flyoverRequested, 0, `flyover idle: ${idle.flyoverRequested} requestAnimationFrame calls`);
      assert.equal(idle.flyoverMaxPending, 0, 'flyover idle: a flyover requestAnimationFrame callback was pending');
      assert.ok(idle.requested / (WINDOW_MS / 1000) <= 36, 'flyover idle: the page asked for more frames than the globe drift');

      // 2. A hidden tab.
      await page.evaluate(() => {
        Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
        document.dispatchEvent(new Event('visibilitychange'));
      });
      await page.waitForTimeout(1200);
      const hidden = await sampleRest(page, WINDOW_MS);
      const pausedState = await page.evaluate(() => window.__flyover.state);
      log(
        `flyover    hidden: state ${pausedState}, flyover rAF requested ${hidden.flyoverRequested}, max pending ${hidden.flyoverMaxPending}`,
      );
      assert.equal(pausedState, 'paused', 'flyover: a hidden tab pauses it');
      assert.equal(hidden.flyoverRequested, 0, `flyover hidden: ${hidden.flyoverRequested} requestAnimationFrame calls`);
      assert.equal(hidden.flyoverMaxPending, 0, 'flyover hidden: a flyover requestAnimationFrame callback was pending');
      await page.evaluate(() => {
        Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });
        document.dispatchEvent(new Event('visibilitychange'));
      });
      await page.waitForTimeout(600);

      // 3. The globe open (the globe raises `globe` on the bridge once 09 lands; the page is at rest either way).
      const globe = page.locator('button[data-globe-button]');
      if ((await globe.count()) === 1) {
        await globe.click();
        await page.waitForTimeout(1800);
        const open = await sampleRest(page, WINDOW_MS);
        const openState = await page.evaluate(() => window.__flyover.state);
        log(`flyover    globe open: state ${openState}, flyover rAF requested ${open.flyoverRequested}, max pending ${open.flyoverMaxPending}`);
        assert.equal(openState, 'paused', 'flyover: an open globe pauses it');
        assert.equal(open.flyoverRequested, 0, `flyover globe open: ${open.flyoverRequested} requestAnimationFrame calls`);
        assert.equal(open.flyoverMaxPending, 0, 'flyover globe open: a flyover requestAnimationFrame callback was pending');
        await page.keyboard.press('Escape');
        await page.waitForTimeout(700);
        assert.equal(await page.evaluate(() => window.__flyover.state), 'active', 'flyover: closing the globe resumes it');
      }

      // 4. Turned off: the page is the flat page again and nothing is pending.
      const wasActive = await page.evaluate(() => {
        window.__flyover?.turnOff();
        return true;
      });
      assert.ok(wasActive);
      await page.waitForTimeout(1200);
      const off = await sampleRest(page, WINDOW_MS);
      const left = await page.evaluate(() => ({
        active: document.documentElement.hasAttribute('data-flyover-active'),
        layers: document.querySelectorAll('[data-fly-layer]').length,
        faces: document.querySelectorAll('[data-fly-face]').length,
      }));
      log(
        `flyover    off: layers ${left.layers}, faces ${left.faces}, flyover rAF requested ${off.flyoverRequested}, max pending ${off.flyoverMaxPending}`,
      );
      assert.equal(left.active, false, 'flyover off: html[data-flyover-active] is gone');
      assert.equal(left.layers + left.faces, 0, 'flyover off: no layer or face is left');
      assert.equal(off.flyoverRequested, 0, `flyover off: ${off.flyoverRequested} requestAnimationFrame calls`);
      assert.equal(off.flyoverMaxPending, 0, 'flyover off: a flyover requestAnimationFrame callback was pending');
    }
    await context.close();
  }

  // ── The flyover on a phone (Sprint 16, feature 09; O-16-5) ─────────────────────────────────────────────────
  // Opening the docked globe stops every flyover frame within one frame; closing it resumes; the site keeps exactly one
  // WebGL context (the globe's) and no Worker throughout.
  {
    const context = await browser.newContext({
      viewport: { width: 390, height: 844 },
      deviceScaleFactor: 2,
      isMobile: true,
      hasTouch: true,
    });
    await context.addInitScript(instrument);
    const page = await context.newPage();
    await page.goto(BASE + '/?flyover=on&flyover-debug', { waitUntil: 'load' });
    await page.waitForFunction(() => window.__flyover?.state === 'active' || window.__flyover?.state === 'failed', null, {
      timeout: 15000,
    }).catch(() => undefined);
    const state = await page.evaluate(() => window.__flyover?.state ?? 'absent');
    if (state !== 'active') {
      assert.ok(['absent', 'off', 'unsupported'].includes(state), `flyover phone: the engine did not become active (state ${state})`);
      log(`flyover    phone SKIPPED: the engine is ${state}`);
    } else {
      for (let i = 0; i < 3; i += 1) {
        if (!(await page.locator('[role="dialog"]').count())) break;
        await page.keyboard.press('Escape');
        await page.waitForTimeout(350);
      }
      const globe = page.locator('button[data-globe-button]');
      assert.equal(await globe.count(), 1, 'flyover phone: one docked globe');
      // The globe is above the scene: the topmost element at its centre is the globe's own button (never the scene).
      const topmost = await page.evaluate(() => {
        const r = document.querySelector('button[data-globe-button]').getBoundingClientRect();
        const el = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
        return Boolean(el?.closest('.globe-nav'));
      });
      assert.ok(topmost, 'flyover phone: the globe is not covered');
      await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
      await settleGlobe(page);
      await globe.tap();
      await page.waitForTimeout(1800);
      const paused = await page.evaluate(() => window.__flyover.state);
      const stopped = await sampleRest(page, WINDOW_MS);
      log(`flyover    phone globe open: state ${paused}, flyover rAF requested ${stopped.flyoverRequested}, max pending ${stopped.flyoverMaxPending}`);
      assert.equal(paused, 'paused', 'flyover phone: an open globe pauses it');
      assert.equal(stopped.flyoverRequested, 0, `flyover phone globe open: ${stopped.flyoverRequested} requestAnimationFrame calls`);
      assert.equal(stopped.flyoverMaxPending, 0, 'flyover phone globe open: a flyover requestAnimationFrame callback was pending');
      await page.keyboard.press('Escape');
      await page.waitForTimeout(900);
      const resumed = await page.evaluate(() => window.__flyover.state);
      log(`flyover    phone globe closed: state ${resumed}`);
      assert.equal(resumed, 'active', 'flyover phone: closing the globe resumes it');
      const gl = await page.evaluate(() => ({ contexts: window.__rest.contexts.length, workers: window.__rest.workers }));
      assert.ok(gl.contexts <= 1, `flyover phone: ${gl.contexts} WebGL contexts`);
      assert.equal(gl.workers, 0, 'flyover phone: no Worker');
      log(`flyover    phone webgl contexts ${gl.contexts}, workers ${gl.workers}`);
    }
    await context.close();
  }

  // ── Flyover frame budgets and rest on every enabled surface (Sprint 16, feature 25; O-16-9) ────────────────────
  // A scripted scroll on `/`: p95 of the frame deltas <= 16.7 ms at 1280 x 800 (tier 3, a desktop that reports 8 cores) and
  // <= 20 ms at 390 x 844 under 4x CPU throttling (tier 1). The budgets are for the harness machine; a software-GL box
  // renders slower, so they are reported always and asserted only with STEEL_REST_STRICT_FRAMES=1. Rest is always asserted:
  // once motion settles (and the ambient idle timeout has passed) nothing of the flyover is pending on any surface that is
  // enabled without signing in.
  {
    const strict = Boolean(process.env.STEEL_REST_STRICT_FRAMES);
    const scrollFrames = (page, ms) =>
      page.evaluate(
        (ms) =>
          new Promise((resolve) => {
            const raf = window.__nativeRaf ?? window.requestAnimationFrame.bind(window);
            const deltas = [];
            const start = performance.now();
            let last = start;
            const step = (t) => {
              deltas.push(t - last);
              last = t;
              window.scrollBy(0, 8);
              if (t - start < ms) raf(step);
              else {
                const sorted = deltas.slice(1).sort((a, b) => a - b);
                resolve({ n: sorted.length, p50: sorted[Math.floor(sorted.length * 0.5)] ?? 0, p95: sorted[Math.floor(sorted.length * 0.95)] ?? 0 });
              }
            };
            raf(step);
          }),
        ms,
      );
    const cases = [
      { name: '1280', ctx: { viewport: { width: 1280, height: 800 } }, throttle: 1, limit: 16.7, tier: 3 },
      { name: '390', ctx: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true }, throttle: 4, limit: 20, tier: 1 },
    ];
    for (const c of cases) {
      const context = await browser.newContext(c.ctx);
      await context.addInitScript(instrument);
      await context.addInitScript(() => {
        // A desktop that reports what a mid laptop does, so the static ceiling is tier 3 at 1280.
        Object.defineProperty(navigator, 'hardwareConcurrency', { value: 8, configurable: true });
        try {
          localStorage.setItem('rmh-welcome-seen-v1', '1');
          localStorage.setItem('rmh-lang-picked-v1', '1');
        } catch {
          /* storage blocked */
        }
      });
      const page = await context.newPage();
      await page.goto(BASE + '/?flyover=on&flyover-debug', { waitUntil: 'load' });
      await page.waitForFunction(() => window.__flyover?.state === 'active' || window.__flyover?.state === 'failed', null, {
        timeout: 15000,
      }).catch(() => undefined);
      if ((await page.evaluate(() => window.__flyover?.state ?? 'absent')) !== 'active') {
        log(`budget     ${c.name} SKIPPED: the engine is not active`);
        await context.close();
        continue;
      }
      await page.waitForTimeout(800);
      const tier = await page.evaluate(() => window.__flyover.tier);
      const cdp = c.throttle > 1 ? await context.newCDPSession(page) : null;
      if (cdp) await cdp.send('Emulation.setCPUThrottlingRate', { rate: c.throttle });
      const ft = await scrollFrames(page, 3000);
      const posed = await page.evaluate(() => document.querySelectorAll('[data-fly-face]').length);
      log(
        `budget     ${c.name}${c.throttle > 1 ? ` at ${c.throttle}x CPU` : ''}: tier ${tier}, scroll p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms (limit ${c.limit}), posed ${posed} (limit ${c.name === '1280' ? 120 : 60})`,
      );
      if (strict) {
        assert.ok(ft.p95 <= c.limit, `flyover ${c.name}: scroll p95 ${ft.p95.toFixed(1)} ms over ${c.limit}`);
      }
      assert.ok(posed <= (c.name === '1280' ? 120 : 60), `flyover ${c.name}: ${posed} posed layers`);
      if (cdp) await cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 });
      await context.close();
    }

    // Rest on every surface enabled without signing in (the signed-in ones are covered by flyover.mjs --case adaptive-quality).
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    await context.addInitScript(instrument);
    for (const route of ['/', '/explore']) {
      const page = await context.newPage();
      const res = await page.goto(BASE + route + '?flyover=on&flyover-debug', { waitUntil: 'load' });
      await page.waitForFunction(() => window.__flyover?.state === 'active', null, { timeout: 8000 }).catch(() => undefined);
      if (!res || res.status() >= 400 || (await page.evaluate(() => window.__flyover?.state ?? 'absent')) !== 'active') {
        log(`rest       ${route} SKIPPED: not an active surface here`);
        await page.close();
        continue;
      }
      await page.evaluate(() => window.__flyover.setAmbientIdleMs(500));
      await page.evaluate(() => window.scrollBy(0, 400));
      await page.waitForTimeout(1800);
      // Rest is reached once the page has finished arriving (a late image or row re-measures once, as it should): up to
      // five windows, and the first clean one is the result. A loop that never stops fails all five.
      let idle = await sampleRest(page, 1200);
      let tries = 1;
      while (tries < 5 && (idle.flyoverRequested > 0 || idle.flyoverMaxPending > 0)) {
        idle = await sampleRest(page, 1200);
        tries += 1;
      }
      const pending = await page.evaluate(() => window.__flyover.pending);
      log(`rest       ${route}: flyover rAF requested ${idle.flyoverRequested}, max pending ${idle.flyoverMaxPending}, engine ${JSON.stringify(pending)} (window ${tries} of 5)`);
      assert.equal(idle.flyoverRequested, 0, `flyover rest on ${route}: ${idle.flyoverRequested} requestAnimationFrame calls`);
      assert.equal(idle.flyoverMaxPending, 0, `flyover rest on ${route}: a frame was pending`);
      assert.equal(pending.frame || pending.timer, false, `flyover rest on ${route}: the engine has a frame or timer pending`);
      await page.close();
    }
    await context.close();
  }

  // ── The phone globe ────────────────────────────────────────────────────────
  const phone = await browser.newContext({
    reducedMotion: 'reduce',
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 2,
    isMobile: true,
    hasTouch: true,
  });
  await phone.addInitScript(flyoverOff);
  await phone.addInitScript(instrument);
  const page = await phone.newPage();
  await page.goto(BASE + '/', { waitUntil: 'load' });
  await page.waitForTimeout(4000);
  // First-run dialogs (language, welcome) cover the page for a new visitor; close them, as a visitor would.
  for (let i = 0; i < 3; i += 1) {
    await page.keyboard.press('Escape');
    await page.waitForTimeout(350);
  }

  const globe = page.locator('button[data-globe-button]');
  assert.equal(await globe.count(), 1, 'one docked globe button');
  assert.equal(await globe.getAttribute('aria-expanded'), 'false', 'docked: aria-expanded is false');
  const controls = await globe.getAttribute('aria-controls');
  assert.ok(controls && (await page.locator(`nav[id="${controls}"]`).count()) === 1, 'aria-controls names the pins nav');
  const docked = await globe.boundingBox();
  assert.ok(docked && Math.abs(docked.width - 64) < 1, `docked globe is 64px (was ${docked?.width})`);
  assert.ok(
    Math.abs(844 - (docked.y + docked.height) - 18) < 1.5,
    `docked globe floats 18px above the bottom edge (was ${844 - (docked.y + docked.height)})`,
  );
  log(`globe      docked 64px, ${Math.round(844 - (docked.y + docked.height))}px above the bottom, aria-expanded=false`);

  await globe.tap();
  // The move is 360 ms; the globe then glides until the current section faces the viewer (a 0.62 s spring).
  await page.waitForTimeout(1600);
  assert.equal(await globe.getAttribute('aria-expanded'), 'true', 'a tap opens the globe');
  assert.ok(await page.locator('.globe-nav[data-open]').count(), 'data-open is set');
  const open = await globe.boundingBox();
  assert.ok(Math.abs(open.width - 288) < 2, `open globe is 288px (was ${open.width})`);
  assert.ok(Math.abs(open.y + open.height / 2 - 422) < 3, `open globe is centred vertically (centre ${open.y + open.height / 2})`);
  const pins = page.locator(`nav[id="${controls}"] a.globe-nav__pin`);
  const count = await pins.count();
  assert.ok(count >= 10, `every destination is a pin (found ${count})`);
  // The destinations are fixed on the sphere: the ones on the near face are in view, the rest come round as it turns.
  let facing = 0;
  for (let i = 0; i < count; i += 1) {
    const opacity = Number(await pins.nth(i).evaluate((el) => getComputedStyle(el).opacity));
    if (opacity > 0.9) facing += 1;
  }
  assert.ok(facing >= 2 && facing < count, `${facing} of ${count} pins face the viewer`);
  const centre = await page.locator('.globe-nav__pin[data-pin="current"] .globe-nav__pin-dot').boundingBox();
  assert.ok(Math.abs(centre.x + centre.width / 2 - 195) < 3 && Math.abs(centre.y + centre.height / 2 - 422) < 3, 'the current page faces the viewer at 195,422');
  log(`globe      tap: aria-expanded=true, 288px at the centre, the current page facing, ${facing} of ${count} pins on the near face`);

  await page.keyboard.press('Escape');
  await page.waitForTimeout(700);
  assert.equal(await globe.getAttribute('aria-expanded'), 'false', 'Escape closes the globe');
  assert.equal(await page.locator('.globe-nav[data-open]').count(), 0, 'data-open is gone');
  assert.ok(await globe.evaluate((el) => el === document.activeElement), 'focus returns to the button');
  log('globe      Escape: aria-expanded=false, focus back on the button');

  const after = await sampleRest(page, WINDOW_MS);
  log(`globe      after close: rAF requested ${after.requested}, max pending ${after.maxPending}`);
  assert.equal(after.requested, 0, `${after.requested} requestAnimationFrame calls after the globe closed`);
  assert.equal(after.maxPending, 0, 'frames stop again after the globe closes');
  const stats = await page.evaluate(() => ({ contexts: window.__rest.contexts.length, workers: window.__rest.workers }));
  assert.ok(stats.contexts <= 1, `${stats.contexts} WebGL contexts on the phone`);
  assert.equal(stats.workers, 0, 'no Worker on the phone');
  log(`globe      webgl contexts ${stats.contexts}, workers ${stats.workers}`);
  await phone.close();
  console.log('\nsteel-rest: all checks passed');
} catch (error) {
  console.error('\nsteel-rest FAILED:', error.message);
  process.exitCode = 1;
} finally {
  await browser.close();
}
