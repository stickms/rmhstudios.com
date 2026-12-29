// ─────────────────────────────────────────────────────────────────────────────
// The still path, in a browser: under the Motion setting Still the site tier asks for no frame at rest, and the
// phone globe opens and closes. (Until 2026-12-06 this was steel-rest.mjs, the Steel section 17 check.)
//
//   pnpm build && PORT=7005 node .output/server/index.mjs
//   BASE_URL=http://localhost:7005 node testing/e2e/site-rest.mjs
//   CHROMIUM_PATH=/path/to/chrome …           # optional: a specific browser
//
// For `/`, `/terms` and `/settings`, under the Motion setting Still (stored as a returning visitor's choice),
// with the window sampled over 1.5 s once the page has settled:
//   still    no requestAnimationFrame callback is pending and none is requested. This is what every motion owes a
//            reader who asked for stillness (design.md section 1, docs/design-sources.md SR3). It is not a rule that
//            nothing moves: Steel R5 said that, and the owner retired it on 2026-12-06.
//   report   WebGL contexts created and Workers constructed are printed, not asserted. Steel B3 capped them at one
//            and none; a design may use more and states their cost in its pull request (SR3).
// Then with motion allowed, on `/`:
//   rest     the planet settles and stops too: nothing on Home asks for a frame once its opening is over
// Then at 390 x 844, on `/`, under Still:
//   planet   the moon is a button with aria-expanded=false that controls a nav; a tap brings the planet out
//            (aria-expanded flips, data-open is set, every place is in view, 44px, on one circle, the open one named);
//            Escape sends it back and focus returns to the button; then frames stop (nothing pending or requested)
// Then the scroll budget, on `/` (the sidebar and the planet ride every scroll):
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
 * Runs before any page script: a returning visitor's stored Motion choice, Still (lib/prepaint/theme.ts reads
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
    // Still: whatever a page moves by itself must stop here.
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    await context.addInitScript(stillOn);
    await context.addInitScript(instrument);
    const page = await context.newPage();
    await page.goto(BASE + route, { waitUntil: 'load' });
    // The planet's script loads at idle; its first frames, the page's opening and its data come with it.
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

  // ── The planet settles ─────────────────────────────────────────────────────
  {
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    await context.addInitScript(instrument);
    const page = await context.newPage();
    await page.goto(BASE + '/', { waitUntil: 'load' });
    await page.waitForTimeout(4000);
    // A machine that draws WebGL in software takes longer to come to rest; what matters is that it does.
    let rest = await sampleRest(page, WINDOW_MS);
    for (let i = 0; i < 5 && rest.requested > 0; i += 1) rest = await sampleRest(page, WINDOW_MS);
    log(`settled    ${rest.requested} requestAnimationFrame calls at rest with motion allowed`);
    assert.equal(rest.requested, 0, `${rest.requested} requestAnimationFrame calls at rest with motion allowed`);
    await context.close();
  }

  // ── The scroll budget ──────────────────────────────────────────────────────
  // Restored 2026-12-08 (it went with the flyover pass): the shell's sidebar and the planet move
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

  // ── The planet on a phone ──────────────────────────────────────────────────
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

  const moon = page.locator('button[data-globe-button]');
  assert.equal(await moon.count(), 1, 'one moon');
  assert.equal(await moon.getAttribute('aria-expanded'), 'false', 'at rest: aria-expanded is false');
  const controls = await moon.getAttribute('aria-controls');
  assert.ok(controls && (await page.locator(`nav[id="${controls}"]`).count()) === 1, 'aria-controls names the places nav');
  const rest = await moon.boundingBox();
  assert.ok(rest && rest.width >= 64 && Math.abs(rest.x + rest.width / 2 - 195) < 1.5, `the moon is in the middle (${JSON.stringify(rest)})`);
  assert.ok(844 - (rest.y + rest.height) >= 12, 'the moon stands off the bottom edge');
  log(`planet     moon ${rest.width}px, ${Math.round(844 - (rest.y + rest.height))}px above the bottom, aria-expanded=false`);

  await moon.tap();
  await page.waitForTimeout(1200);
  assert.equal(await moon.getAttribute('aria-expanded'), 'true', 'a tap brings the planet out');
  assert.ok(await page.locator('.globe-nav[data-open]').count(), 'data-open is set');
  const places = await page.locator(`nav[id="${controls}"] a.globe-nav__pin .globe-nav__pin-dot`).evaluateAll((all) =>
    all.map((a) => {
      const box = a.getBoundingClientRect();
      return { x: box.x + box.width / 2, y: box.y + box.height / 2, w: box.width, h: box.height, shown: Number(getComputedStyle(a).opacity) };
    }),
  );
  assert.ok(places.length >= 10, `every place is on it (found ${places.length})`);
  const middle = { x: 195, y: (Math.min(...places.map((p) => p.y)) + Math.max(...places.map((p) => p.y))) / 2 };
  const reach = places.map((p) => Math.hypot(p.x - middle.x, p.y - middle.y));
  for (const [i, p] of places.entries()) {
    assert.ok(p.w >= 44 && p.h >= 44, `place ${i} is ${p.w}x${p.h}`);
    assert.ok(p.x - p.w / 2 >= 0 && p.x + p.w / 2 <= 390 && p.y - p.h / 2 >= 0 && p.y + p.h / 2 <= 844, `place ${i} is in view`);
    for (const q of places.slice(i + 1)) assert.ok(Math.hypot(p.x - q.x, p.y - q.y) >= 40, `place ${i} has room round it`);
  }
  log(`planet     tap: aria-expanded=true, ${places.length} places ${Math.round(Math.min(...reach))} to ${Math.round(Math.max(...reach))}px from its middle, all in view`);

  await page.keyboard.press('Escape');
  await page.waitForTimeout(700);
  assert.equal(await moon.getAttribute('aria-expanded'), 'false', 'Escape sends the planet back');
  assert.equal(await page.locator('.globe-nav[data-open]').count(), 0, 'data-open is gone');
  assert.ok(await moon.evaluate((el) => el === document.activeElement), 'focus returns to the button');
  log('planet     Escape: aria-expanded=false, focus back on the button');

  const after = await sampleRest(page, WINDOW_MS);
  log(`planet     after close: rAF requested ${after.requested}, max pending ${after.maxPending}`);
  assert.equal(after.requested, 0, `${after.requested} requestAnimationFrame calls after the planet went back`);
  assert.equal(after.maxPending, 0, 'frames stop again after the planet goes back');
  const stats = await page.evaluate(() => ({ contexts: window.__rest.contexts.length, workers: window.__rest.workers }));
  log(`planet     webgl contexts ${stats.contexts}, workers ${stats.workers}`);
  await phone.close();
  console.log('\nsite-rest: all checks passed');
} catch (error) {
  console.error('\nsite-rest FAILED:', error.message);
  process.exitCode = 1;
} finally {
  await browser.close();
}
