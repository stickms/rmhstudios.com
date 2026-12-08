// ─────────────────────────────────────────────────────────────────────────────
// The still path, in a browser: under the Globe motion setting Still the site tier asks for no frame at rest, and the
// phone globe opens and closes. (Until 2026-12-06 this was steel-rest.mjs, the Steel section 17 check.)
//
//   pnpm build && PORT=7005 node .output/server/index.mjs
//   BASE_URL=http://localhost:7005 node testing/e2e/site-rest.mjs
//   CHROMIUM_PATH=/path/to/chrome …           # optional: a specific browser
//
// For `/`, `/terms` and `/settings`, under the Globe motion setting Still (stored as a returning visitor's choice),
// with the window sampled over 1.5 s once the page has settled:
//   still    no requestAnimationFrame callback is pending and none is requested. This is what every motion owes a
//            reader who asked for stillness (design.md section 1, docs/design-sources.md SR3). It is not a rule that
//            nothing moves: Steel R5 said that, and the owner retired it on 2026-12-06.
//   report   WebGL contexts created and Workers constructed are printed, not asserted. Steel B3 capped them at one
//            and none; a design may use more and states their cost in its pull request (SR3).
// Then with motion allowed, on `/`:
//   drift    the globe's idle drift is a low tick (at most 36 frames a second), not a frame loop
// Then at 390 x 844, on `/`, under Still:
//   globe    the docked globe is a button with aria-expanded=false that controls a nav; a tap opens it (aria-expanded
//            flips, data-open is set, the pins are visible and inside the viewport); Escape closes it and focus returns
//            to the button; once the move is over, frames stop again (nothing pending, nothing requested)
// Then the scroll budget, on `/` (Meniscus: the stem's sticky pour, the bulb and the docked globe ride every scroll):
//   budget   a scripted scroll, always asserted: at most 2% of frames dropped (a delta over 25 ms, i.e. a missed 60 Hz
//            vsync and then some) and p95 <= 18 ms at 1280 x 800; at 390 x 844 under 4x CPU throttling, at most 5%
//            dropped and p95 <= 22 ms. p95 alone at 16.7 ms is the vsync quantum itself, which ordinary rAF jitter
//            crosses. SITE_REST_FRAME_SLACK=<factor> (say 2 on a software-GL box) loosens both limits; it never skips.
//
// Exits 1 on the first failure.
// ─────────────────────────────────────────────────────────────────────────────
import assert from 'node:assert/strict';
import { chromium } from 'playwright';

const BASE = (process.env.BASE_URL ?? 'http://localhost:7005').replace(/\/$/, '');
const ROUTES = ['/', '/terms', '/settings'];
const WINDOW_MS = 1500;

/**
 * Runs before any page script: a returning visitor's stored Globe motion choice, Still (lib/prepaint/theme.ts reads
 * it).
 */
function stillOn() {
  try {
    localStorage.setItem('rmh-jelly-motion', 'still');
  } catch {
    /* storage blocked */
  }
}

/** Runs before any page script: counts frames asked for, WebGL contexts, workers and observers. */
function instrument() {
  const stats = {
    pending: new Set(),
    requested: 0,
    contexts: [],
    workers: 0,
    observers: { ResizeObserver: 0, MutationObserver: 0, IntersectionObserver: 0 },
  };
  Object.defineProperty(window, '__rest', { value: stats });

  const raf = window.requestAnimationFrame.bind(window);
  const caf = window.cancelAnimationFrame.bind(window);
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

  // The observers.
  for (const name of ['ResizeObserver', 'MutationObserver', 'IntersectionObserver']) {
    const Native = window[name];
    if (!Native) continue;
    window[name] = class extends Native {
      constructor(...args) {
        super(...args);
        stats.observers[name] += 1;
      }
    };
  }
}

/** Sample the page for `ms`: requests made, and the most callbacks ever pending at once. */
async function sampleRest(page, ms) {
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
    // Still: whatever a page moves by itself (the globe's idle drift in lib/globe, a 15 Hz tick, is one such
    // thing) must stop here. The drift itself is bounded in its own block below.
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    await context.addInitScript(stillOn);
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
    assert.equal(rest.requested, 0, `${route}: ${rest.requested} requestAnimationFrame calls at rest under Still`);
    assert.equal(rest.maxPending, 0, `${route}: a requestAnimationFrame callback was pending at rest under Still`);
    await context.close();
  }

  // ── The drift is a low tick, not a frame loop ──────────────────────────────
  {
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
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

  // ── The scroll budget ──────────────────────────────────────────────────────
  // Restored 2026-12-08 (it went with the flyover pass): the shell's sticky stem, its bulb and the docked globe move
  // with every scroll, so a frame budget for scrolling the feed is held here.
  {
    const slack = Math.max(1, Number(process.env.SITE_REST_FRAME_SLACK) || 1);
    const scrollFrames = (page, ms) =>
      page.evaluate(
        (ms) =>
          new Promise((resolve) => {
            const deltas = [];
            const start = performance.now();
            let last = start;
            let dir = 8;
            const step = (t) => {
              deltas.push(t - last);
              last = t;
              const y = window.scrollY;
              window.scrollBy(0, dir);
              if (window.scrollY === y) dir = -dir;
              if (t - start < ms) requestAnimationFrame(step);
              else {
                const sorted = deltas.slice(1).sort((a, b) => a - b);
                const dropped = sorted.filter((d) => d > 25).length;
                resolve({
                  n: sorted.length,
                  p50: sorted[Math.floor(sorted.length * 0.5)] ?? 0,
                  p95: sorted[Math.floor(sorted.length * 0.95)] ?? 0,
                  dropped: sorted.length ? dropped / sorted.length : 0,
                });
              }
            };
            requestAnimationFrame(step);
          }),
        ms,
      );
    const cases = [
      { name: '1280', ctx: { viewport: { width: 1280, height: 800 } }, throttle: 1, p95: 18, drop: 0.02 },
      { name: '390', ctx: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true }, throttle: 4, p95: 22, drop: 0.05 },
    ];
    for (const c of cases) {
      const context = await browser.newContext(c.ctx);
      await context.addInitScript(() => {
        try {
          localStorage.setItem('rmh-welcome-seen-v1', '1');
          localStorage.setItem('rmh-lang-picked-v1', '1');
        } catch {
          /* storage blocked */
        }
      });
      const page = await context.newPage();
      await page.goto(BASE + '/', { waitUntil: 'load' });
      await page.waitForTimeout(2500);
      const cdp = await context.newCDPSession(page);
      if (c.throttle > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: c.throttle });
      const ft = await scrollFrames(page, 4000);
      if (c.throttle > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 });
      const p95Limit = c.p95 * slack;
      const dropLimit = Math.min(1, c.drop * slack);
      log(
        `scroll     ${c.name}: p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, ${(ft.dropped * 100).toFixed(1)}% dropped over ${ft.n} frames (limits ${p95Limit.toFixed(1)} ms, ${(dropLimit * 100).toFixed(0)}%)`,
      );
      assert.ok(ft.n > 0, `scroll ${c.name}: no frame was measured`);
      assert.ok(ft.p95 <= p95Limit, `scroll ${c.name}: p95 ${ft.p95.toFixed(1)} ms over ${p95Limit.toFixed(1)}`);
      assert.ok(ft.dropped <= dropLimit, `scroll ${c.name}: ${(ft.dropped * 100).toFixed(1)}% of frames dropped, over ${(dropLimit * 100).toFixed(0)}%`);
      await context.close();
    }
  }

  // ── The phone globe ────────────────────────────────────────────────────────
  const phone = await browser.newContext({
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 2,
    isMobile: true,
    hasTouch: true,
  });
  await phone.addInitScript(stillOn);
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
  log(`globe      webgl contexts ${stats.contexts}, workers ${stats.workers}`);
  await phone.close();
  console.log('\nsite-rest: all checks passed');
} catch (error) {
  console.error('\nsite-rest FAILED:', error.message);
  process.exitCode = 1;
} finally {
  await browser.close();
}
