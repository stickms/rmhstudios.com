// ─────────────────────────────────────────────────────────────────────────────
// The still path, in a browser: under reduced motion the site tier asks for no frame at rest, and the phone globe
// opens and closes. (Until 2026-12-06 this was steel-rest.mjs, the Steel section 17 check.)
//
//   pnpm build && PORT=7005 node .output/server/index.mjs
//   BASE_URL=http://localhost:7005 node testing/e2e/site-rest.mjs
//   CHROMIUM_PATH=/path/to/chrome …           # optional: a specific browser
//
// For `/`, `/terms` and `/settings`, under `prefers-reduced-motion: reduce`, with the window sampled over 1.5 s once
// the page has settled:
//   still    no requestAnimationFrame callback is pending and none is requested. This is what every motion owes a
//            reader who asked for stillness (design.md section 1, docs/design-sources.md SR3). It is not a rule that
//            nothing moves: Steel R5 said that, and the owner retired it on 2026-12-06.
//   report   WebGL contexts created and Workers constructed are printed, not asserted. Steel B3 capped them at one
//            and none; a design may use more and states their cost in its pull request (SR3).
// Then with motion allowed, on `/`:
//   drift    the globe's idle drift is a low tick (at most 36 frames a second), not a frame loop
// Then at 390 x 844, on `/`, under reduced motion:
//   globe    the docked globe is a button with aria-expanded=false that controls a nav; a tap opens it (aria-expanded
//            flips, data-open is set, the pins are visible and inside the viewport); Escape closes it and focus returns
//            to the button; once the move is over, frames stop again (nothing pending, nothing requested)
//
// Every check above runs with the flyover OFF (`localStorage['rmh-flyover'] = 'off'` before load). Then the flyover
// pass, with the flyover ON (it is a stylesheet on the scroll timeline, components/flyover/flyover.css):
//   still    at rest under reduced motion the page requests no frame, as with it off (the sheet runs no script)
//   rows     on `/`, the surface's rows carry the scroll-driven animations, and the rows in the middle of the
//            viewport are untransformed and fully opaque (readable)
//   budget   a scripted scroll: p95 of the frame deltas <= 16.7 ms at 1280 x 800, <= 20 ms at 390 x 844 under 4x CPU
//            throttling (reported always, asserted with SITE_REST_STRICT_FRAMES=1: a software-GL box renders slower)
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
    // Reduced motion: whatever a page moves by itself (the globe's idle drift in lib/globe, a 15 Hz tick, is one such
    // thing) must stop here. The drift itself is bounded in its own block below.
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
    assert.equal(rest.requested, 0, `${route}: ${rest.requested} requestAnimationFrame calls at rest under reduced motion`);
    assert.equal(rest.maxPending, 0, `${route}: a requestAnimationFrame callback was pending at rest under reduced motion`);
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

  // ── The flyover pass (components/flyover/flyover.css) ──────────────────────────────────────────────────────
  // With the flyover ON. Rest first, under reduced motion so the globe's drift is still, as for the flat pages above:
  // reduced motion also stamps the flyover off, so the rest check is made with the stylesheet forced on (the
  // attribute removed by hand) to hold that the sheet itself asks for nothing.
  {
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, reducedMotion: 'reduce' });
    await context.addInitScript(instrument);
    const page = await context.newPage();
    await page.goto(BASE + '/', { waitUntil: 'load' });
    await page.evaluate(() => document.documentElement.removeAttribute('data-flyover'));
    await page.waitForTimeout(4000);
    const rest = await sampleRest(page, WINDOW_MS);
    log(`flyover    at rest: rAF requested ${rest.requested}, max pending ${rest.maxPending}`);
    assert.equal(rest.requested, 0, `flyover at rest: ${rest.requested} requestAnimationFrame calls`);
    assert.equal(rest.maxPending, 0, 'flyover at rest: a requestAnimationFrame callback was pending');
    await context.close();
  }
  {
    const strict = Boolean(process.env.SITE_REST_STRICT_FRAMES);
    const scrollFrames = (page, ms) =>
      page.evaluate(
        (ms) =>
          new Promise((resolve) => {
            const raf = window.__nativeRaf ?? window.requestAnimationFrame.bind(window);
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
      { name: '1280', ctx: { viewport: { width: 1280, height: 800 } }, throttle: 1, limit: 16.7 },
      { name: '390', ctx: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true }, throttle: 4, limit: 20 },
    ];
    for (const c of cases) {
      const context = await browser.newContext(c.ctx);
      await context.addInitScript(instrument);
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
      const flying = await page.evaluate(() => document.documentElement.getAttribute('data-flyover') !== 'off');
      assert.ok(flying, `flyover ${c.name}: html[data-flyover='off'] with motion allowed and the setting On`);
      await page.evaluate(() => window.scrollTo(0, Math.round(document.documentElement.scrollHeight * 0.3)));
      await page.waitForTimeout(400);
      const rows = await page.evaluate(() => {
        // Rows lie flat (Shopify's panels never turn); the depth is the sky canvas behind them (docs/flyover.md).
        const els = [...document.querySelectorAll('[data-flyover-surface] .spine-item')];
        const mid = els.filter((el) => {
          const r = el.getBoundingClientRect();
          return r.top > innerHeight * 0.3 && r.bottom < innerHeight * 0.7;
        });
        const bent = mid.filter((el) => {
          const cs = getComputedStyle(el);
          const t = cs.transform;
          const identity = t === 'none' || /^matrix(3d)?\((1, 0, 0, 1, 0, 0|1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)\)$/.test(t);
          return !identity || Number(cs.opacity) < 0.999;
        });
        return { rows: els.length, mid: mid.length, bent: bent.length };
      });
      log(`flyover    ${c.name}: ${rows.rows} rows, ${rows.mid} in the reading band, ${rows.bent} of those turned or faded`);
      assert.ok(rows.rows > 0, `flyover ${c.name}: no row on the flying surface`);
      assert.equal(rows.bent, 0, `flyover ${c.name}: a row in the reading band is turned or faded`);
      const cdp = await context.newCDPSession(page);
      if (c.throttle > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: c.throttle });
      const ft = await scrollFrames(page, 4000);
      if (c.throttle > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 });
      log(`flyover    ${c.name}: scroll p50 ${ft.p50.toFixed(1)} ms, p95 ${ft.p95.toFixed(1)} ms over ${ft.n} frames (limit ${c.limit})`);
      if (strict) assert.ok(ft.p95 <= c.limit, `flyover ${c.name}: scroll p95 ${ft.p95.toFixed(1)} ms over ${c.limit}`);
      await context.close();
    }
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
  log(`globe      webgl contexts ${stats.contexts}, workers ${stats.workers}`);
  await phone.close();
  console.log('\nsite-rest: all checks passed');
} catch (error) {
  console.error('\nsite-rest FAILED:', error.message);
  process.exitCode = 1;
} finally {
  await browser.close();
}
