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
//   still    no requestAnimationFrame callback is pending, none is requested and no animation runs. This is what every motion owes a
//            reader who asked for stillness (design.md section 1, docs/design-sources.md SR3). It is not a rule that
//            nothing moves: Steel R5 said that, and the owner retired it on 2026-12-06.
//   report   WebGL contexts created and Workers constructed are printed, not asserted. Steel B3 capped them at one
//            and none; a design may use more and states their cost in its pull request (SR3).
// Then with motion allowed, on `/`:
//   rest     the globe settles and stops too: nothing on Home asks for a frame once its opening is over. The space behind
//            the page goes on turning on the compositor (owner, 2026-12-30: pages are alive), and that is all that does
// Then at 390 x 844, on `/`, under Still:
//   globe    it is a button with aria-expanded=false that controls a nav; a tap opens it
//            (aria-expanded flips, data-open is set, every place is in view, one under the other);
//            Escape closes it and focus returns to the button; then frames stop (nothing pending or requested)
// Then the scroll budget, on `/` (the space moves with every scroll):
//   budget   a scripted scroll, always asserted: at most 2% of frames dropped (a delta over 25 ms, i.e. a missed 60 Hz
//            vsync and then some) and p95 <= 18 ms at 1280 x 800; at 390 x 844 under 4x CPU throttling, at most 5%
//            dropped and p95 <= 22 ms. p95 alone at 16.7 ms is the vsync quantum itself, which ordinary rAF jitter
//            crosses. SITE_REST_FRAME_SLACK=<factor> loosens both limits; it never skips.
//            SITE_REST_SOFTWARE=1 is for a machine with no graphics card, as GitHub's runners are. There the processor
//            draws the space again on every frame (2027-01-02, 1280 px: p50 83 ms with it, 17 ms without, 17 ms on a blank
//            page), which says nothing about a reader's screen, and varies too much from run to run to hold to a limit. So the
//            budget is held on the page without its space, at the limits `software` below, and the scroll with the space is
//            printed.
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
    // The globe's script loads at idle; its first frames, the page's opening and its data come with it.
    await page.waitForTimeout(4000);
    const rest = await sampleRest(page, WINDOW_MS);
    const stats = await page.evaluate(() => ({
      contexts: [...window.__rest.contexts],
      workers: window.__rest.workers,
      running: document.getAnimations().filter((a) => a.playState === 'running').map((a) => a.animationName ?? a.id),
    }));
    log(
      `${route.padEnd(10)} rAF requested ${rest.requested}, max pending ${rest.maxPending}, ` +
        `webgl contexts ${stats.contexts.length}, workers ${stats.workers}`,
    );
    assert.equal(rest.requested, 0, `${route}: ${rest.requested} requestAnimationFrame calls at rest under Still`);
    assert.equal(rest.maxPending, 0, `${route}: a requestAnimationFrame callback was pending at rest under Still`);
    assert.deepEqual(stats.running, [], `${route}: animations run under Still`);
    await context.close();
  }

  // ── The globe settles ─────────────────────────────────────────────────────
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
    const others = await page.evaluate(() =>
      document
        .getAnimations()
        .filter((a) => a.playState === 'running' && !/^space-/.test(a.animationName ?? ''))
        .map((a) => a.animationName ?? a.id),
    );
    assert.deepEqual(others, [], 'only the space moves at rest');
    await context.close();
  }

  // ── The scroll budget ──────────────────────────────────────────────────────
  // Restored 2026-12-08 (it went with the flyover pass): the space and the globe move
  // with every scroll, so a frame budget for scrolling the feed is held here.
  {
    const slack = Math.max(1, Number(process.env.SITE_REST_FRAME_SLACK) || 1);
    const software = process.env.SITE_REST_SOFTWARE === '1';
    const scrollFrames = (page, ms) =>
      page.evaluate(
        (ms) =>
          new Promise((resolve) => {
            const deltas = [];
            let far = 0;
            const start = performance.now();
            let last = start;
            let dir = 8;
            const step = (t) => {
              deltas.push(t - last);
              last = t;
              const y = window.scrollY;
              // Under the site's smooth scrolling a plain scrollBy has not moved yet when it returns, and turned round for ever.
              window.scrollBy({ top: dir, behavior: 'instant' });
              if (window.scrollY === y) dir = -dir;
              far = Math.max(far, window.scrollY);
              if (t - start < ms) requestAnimationFrame(step);
              else {
                const sorted = deltas.slice(1).sort((a, b) => a - b);
                const dropped = sorted.filter((d) => d > 25).length;
                resolve({
                  n: sorted.length,
                  far,
                  room: document.documentElement.scrollHeight - window.innerHeight,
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
      { name: '1280', ctx: { viewport: { width: 1280, height: 800 } }, throttle: 1, p95: 18, drop: 0.02, software: { p95: 51, drop: 0.35 } },
      { name: '390', ctx: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true }, throttle: 4, p95: 22, drop: 0.05, software: { p95: 34, drop: 0.15 } },
    ];
    const measures = cases.flatMap((c) =>
      software ? [{ ...c, held: false }, { ...c, ...c.software, name: `${c.name}, no space`, held: true }] : [{ ...c, held: true }],
    );
    for (const c of measures) {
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
      if (software && c.held) await page.addStyleTag({ content: '.set-ground { display: none !important; }' });
      await page.waitForTimeout(2500);
      const cdp = await context.newCDPSession(page);
      if (c.throttle > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: c.throttle });
      const ft = await scrollFrames(page, 4000);
      if (c.throttle > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 });
      const p95Limit = c.p95 * slack;
      const dropLimit = Math.min(1, c.drop * slack);
      log(
        `scroll     ${c.name}: p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms, ${(ft.dropped * 100).toFixed(1)}% dropped over ${ft.n} frames (${c.held ? `limits ${p95Limit.toFixed(1)} ms, ${(dropLimit * 100).toFixed(0)}%` : 'drawn in software, not held'})`,
      );
      assert.ok(ft.n > 0, `scroll ${c.name}: no frame was measured`);
      if (!c.held) {
        await context.close();
        continue;
      }
      // With an empty database Home is short, on a phone under 500px of scroll: then it has to get to the end of it.
      assert.ok(ft.room > 200, `scroll ${c.name}: the page has ${ft.room}px to scroll`);
      assert.ok(ft.far >= Math.min(500, ft.room - 1), `scroll ${c.name}: the page went ${ft.far}px, which is no scroll`);
      assert.ok(ft.p95 <= p95Limit, `scroll ${c.name}: p95 ${ft.p95.toFixed(1)} ms over ${p95Limit.toFixed(1)}`);
      assert.ok(ft.dropped <= dropLimit, `scroll ${c.name}: ${(ft.dropped * 100).toFixed(1)}% of frames dropped, over ${(dropLimit * 100).toFixed(0)}%`);
      await context.close();
    }
  }

  // ── The globe on a phone ──────────────────────────────────────────────────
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
  assert.equal(await globe.count(), 1, 'one globe');
  assert.equal(await globe.getAttribute('aria-expanded'), 'false', 'at rest: aria-expanded is false');
  const controls = await globe.getAttribute('aria-controls');
  assert.ok(controls && (await page.locator(`nav[id="${controls}"]`).count()) === 1, 'aria-controls names the places nav');
  const rest = await globe.boundingBox();
  assert.ok(rest && rest.width >= 64 && Math.abs(rest.x + rest.width / 2 - 195) < 1.5, `the globe is in the middle (${JSON.stringify(rest)})`);
  assert.ok(844 - (rest.y + rest.height) >= 12, 'the globe stands off the bottom edge');
  log(`globe      ${rest.width}px, ${Math.round(844 - (rest.y + rest.height))}px above the bottom, aria-expanded=false`);

  await globe.tap();
  await page.waitForTimeout(1200);
  assert.equal(await globe.getAttribute('aria-expanded'), 'true', 'a tap opens it');
  assert.ok(await page.locator('.globe-nav[data-open]').count(), 'data-open is set');
  const places = await page.locator(`nav[id="${controls}"] a.globe-nav__pin`).evaluateAll((all) =>
    all.map((a) => {
      const box = a.getBoundingClientRect();
      const word = a.querySelector('.globe-nav__pin-name').getBoundingClientRect();
      return { top: box.top, foot: box.bottom, left: word.left, right: word.right, here: a.hasAttribute('aria-current') };
    }),
  );
  assert.ok(places.length >= 10, `every place is on it (found ${places.length})`);
  for (const [i, p] of places.entries()) {
    assert.ok(p.left >= 0 && p.right <= 390 && p.top >= 0 && p.foot <= 844, `place ${i} is in view`);
    // Two a row, either side of the trunk: each is below the one over it, in the order they are read in.
    if (i > 1) assert.ok(p.top >= places[i - 2].foot - 1, `place ${i} is below the one over it`);
    assert.ok(p.foot - p.top >= 44, `place ${i} is ${(p.foot - p.top).toFixed(0)}px high`);
  }
  log(`globe      tap: aria-expanded=true, ${places.length} places, all in view`);

  await page.keyboard.press('Escape');
  await page.waitForTimeout(700);
  assert.equal(await globe.getAttribute('aria-expanded'), 'false', 'Escape closes it');
  assert.equal(await page.locator('.globe-nav[data-open]').count(), 0, 'data-open is gone');
  assert.ok(await globe.evaluate((el) => el === document.activeElement), 'focus returns to the button');
  log('globe      Escape: aria-expanded=false, focus back on the button');

  const after = await sampleRest(page, WINDOW_MS);
  log(`globe      after close: rAF requested ${after.requested}, max pending ${after.maxPending}`);
  assert.equal(after.requested, 0, `${after.requested} requestAnimationFrame calls after it closed`);
  assert.equal(after.maxPending, 0, 'frames stop again after it closes');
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
