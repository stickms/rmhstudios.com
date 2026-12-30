// ─────────────────────────────────────────────────────────────────────────────
// The planet's water, frame by frame (docs/design/navigation.md): every frame it draws is read off its own draw calls.
//
//   BASE_URL=http://localhost:7005 node testing/e2e/liquid-frames.mjs           # Chromium
//   … liquid-frames.mjs --browser firefox                                       # or webkit, Safari's engine
//   … liquid-frames.mjs --out frames.json                                       # and keep every frame
//
// What it holds, on a desktop's window and a phone's:
//   path      no drop is ever further from its last frame than its springs could have carried it: no jump
//   answer    the frame after a press or the pointer's first move is already different
//   move      the next page goes on from the last frame of the page before, at the same speed. One that takes its
//             place in the document has the canvas already; one that loads whole shows nothing else first
//   rest      the loop stops, and the picture left on screen is a sharp one
//   layout    a frame lays the page out once at most, and with the planet out hardly ever (Chromium, which counts them)
//   threads   each place in orbit hangs on a thread of its own, which ends in the middle of its drop in every frame
//   names     a desktop's names go out and come home on their own drops, and are all there in the frame the planet lands
//   canvas    it changes size once on the way out and once on the way home: each time the browser stops for it
//
// How long a frame takes says more about the machine than about the page, so times are printed and not judged.
// Point it at a BUILT server that has the Rust pages. Firefox needs a display for WebGL (xvfb-run), without one it draws
// the still planet and there is nothing to read.
// ─────────────────────────────────────────────────────────────────────────────

/* global document, performance, location, sessionStorage, localStorage, WebGL2RenderingContext, PerformanceObserver, addEventListener -- in page.evaluate() and init scripts only. */
import playwright from 'playwright';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';

const BASE = (process.env.BASE_URL ?? 'http://localhost:7005').replace(/\/$/, '');
const args = process.argv.slice(2);
const flag = (name) => (args.includes(`--${name}`) ? args[args.indexOf(`--${name}`) + 1] : undefined);
const name = flag('browser') ?? 'chromium';
const INSTALLED = '/opt/pw-browsers/chromium';
const browser = await playwright[name].launch({
  headless: !(name === 'firefox' && process.env.DISPLAY),
  executablePath: process.env.LIQUID_BROWSER ?? (name === 'chromium' && existsSync(INSTALLED) ? INSTALLED : undefined),
  ...(name === 'firefox' ? { firefoxUserPrefs: { 'webgl.force-enabled': true, 'webgl.forbid-software': false } } : {}),
});

/** The release notes a returning reader has already seen. */
const NOTES_SEEN = /WHATS_NEW_SEEN: &str = "([^"]+)"/.exec(
  readFileSync(new URL('../../web-rs/crates/ui/src/browser/mod.rs', import.meta.url), 'utf8'),
)[1];

/** Runs in the page before anything else: keeps every frame drawn, over page loads too. */
function record() {
  const KEY = 'liquid-frames';
  const began = performance.timeOrigin;
  const frames = [];
  const paints = [];
  let last;
  const names = new WeakMap();
  let now = null;
  let seen = {};
  const gl = WebGL2RenderingContext.prototype;
  const { getUniformLocation, uniform3fv, drawArrays } = gl;
  gl.getUniformLocation = function (program, uniform) {
    const at = getUniformLocation.call(this, program, uniform);
    if (at) names.set(at, uniform);
    return at;
  };
  gl.uniform3fv = function (at, values) {
    const uniform = names.get(at);
    if (['uPlanet', 'uMoon', 'uEmber', 'uDrop'].includes(uniform)) seen[uniform.slice(1)] = Array.from(values);
    return uniform3fv.call(this, at, values);
  };
  const { uniform4f } = gl;
  gl.uniform4f = function (at, ...values) {
    if (names.get(at) === 'uView') seen.View = values;
    return uniform4f.call(this, at, ...values);
  };
  // The threads of the open planet: where each one ends, and how far it is lit.
  const { uniform4fv } = gl;
  gl.uniform4fv = function (at, values) {
    if (names.get(at) === 'uTo') seen.Ends = Array.from(values);
    return uniform4fv.call(this, at, values);
  };
  const { drawArraysInstanced } = gl;
  gl.drawArraysInstanced = function (...rest) {
    // Under the glass first, before the ball is drawn, and then over it.
    if (seen.Ends && !seen.Moon) seen.threads = rest[3];
    return drawArraysInstanced.apply(this, rest);
  };
  gl.drawArrays = function (...rest) {
    // A frame is several draws. The one with the ball in it says where everything is.
    if (!seen.Moon) return drawArrays.apply(this, rest);
    const { width, height, clientWidth } = this.canvas;
    const at = began + (now ?? performance.now());
    frames.push({ at, page: location.pathname, sharp: width / clientWidth, pixels: width * height, ...seen });
    seen = {};
    return drawArrays.apply(this, rest);
  };
  const ask = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (run) =>
    ask((at) => {
      now = at;
      try {
        run(at);
      } finally {
        now = null;
      }
    });
  new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) paints.push(began + entry.startTime);
  }).observe({ type: 'paint', buffered: true });
  const kept = () => JSON.parse(sessionStorage.getItem(KEY) ?? '[]');
  const mine = () => ({
    page: location.pathname,
    frames,
    last: frames.at(-1) ?? last,
    paint: Math.min(...paints),
    /** What the first paint shows where the ember is, before there is a canvas. */
    still: document.documentElement.style.getPropertyValue('--ember-y'),
  });
  window.liquid = {
    last: () => frames.at(-1) ?? last,
    take: () => [...kept(), mine()],
    clear() {
      sessionStorage.removeItem(KEY);
      last = frames.at(-1) ?? last;
      frames.length = 0;
    },
  };
  addEventListener('pagehide', () => sessionStorage.setItem(KEY, JSON.stringify([...kept(), mine()])));
}

/**
 * Scrolls a phone's page down and back while the window's bottom edge moves 62px, as Safari's toolbar moves it. The
 * furthest the globe was drawn from its own button in any frame, px.
 */
async function ride() {
  const root = document.querySelector('.globe-nav');
  const [dock, water] = ['dock', 'water'].map((name) => root.querySelector(`.globe-nav__${name}`));
  const began = performance.now();
  let worst = null;
  for (let t = 0; t < 1900; t = performance.now() - began) {
    await new Promise(requestAnimationFrame);
    if (t < 1500) scrollBy(0, t < 800 ? 22 : -22);
    root.style.setProperty('--vv-follow', `${Math.sin(Math.min(1, t / 1500) * Math.PI) * 62}px`);
    // Once everything this frame had to run has run.
    await new Promise((done) => {
      const { port1, port2 } = new MessageChannel();
      port1.onmessage = done;
      port2.postMessage(0);
    });
    const { Moon, View } = window.liquid.last() ?? {};
    if (!Moon || !View) continue;
    const [box, canvas] = [dock.getBoundingClientRect(), water.getBoundingClientRect()];
    const x = canvas.left + Moon[0] - View[0] - box.left - box.width / 2;
    const y = canvas.top + Moon[1] - View[1] - box.top - box.height / 2;
    worst = Math.max(worst ?? 0, Math.hypot(x, y));
  }
  root.style.removeProperty('--vv-follow');
  return worst;
}

/**
 * Opens the planet, closes it, and looks at every name in the sidebar in every frame: `off` is the furthest a name that can
 * be read stood from its own drop, px, and `faint` the palest one in the frame the planet landed.
 */
async function names() {
  const root = document.querySelector('.globe-nav');
  const frame = root.closest('.site-shell__frame');
  const rows = [...document.querySelectorAll('.site-sidebar__link')].filter(
    (a) => a.offsetParent && !a.closest('[data-yield]'),
  );
  const inner = document.querySelector('.site-sidebar__inner');
  const state = { off: 0, read: 0, faint: null, who: '' };
  const next = async () => {
    await new Promise(requestAnimationFrame);
    await new Promise((done) => {
      const { port1, port2 } = new MessageChannel();
      port1.onmessage = done;
      port2.postMessage(0);
    });
  };
  root.querySelector('[data-globe-button]').click();
  const began = performance.now();
  let shut = false;
  for (let t = 0; t < 9000; t = performance.now() - began) {
    await next();
    if (t > 1300 && !shut) {
      shut = true;
      document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      continue;
    }
    const out = frame.hasAttribute('data-planet-out');
    const seen = getComputedStyle(inner).clipPath === 'none' ? Number(getComputedStyle(inner).opacity) : 0;
    const { Drop } = window.liquid.last();
    let faint = 1;
    for (const row of rows) {
      const word = row.querySelector('.site-sidebar__label');
      const up = seen * Number(getComputedStyle(word).opacity);
      faint = Math.min(faint, up);
      if (!out || up < 0.2) continue;
      const [icon, text] = [row.querySelector('svg').getBoundingClientRect(), word.getBoundingClientRect()];
      const [x, y] = [icon.left + icon.width / 2, icon.top + icon.height / 2];
      let off = Infinity;
      for (let i = 0; i < Drop.length; i += 3) off = Math.min(off, Math.hypot(Drop[i] - x, Drop[i + 1] - y));
      // Its drop has gone into the planet, and the name with it.
      if (off > 3 && up < 0.6) continue;
      const beside = text.left > x ? text.left - x : x - text.right;
      off = Math.max(off, Math.abs(text.top + text.height / 2 - y) - 3, beside > 70 || beside < 0 ? 99 : 0);
      state.read++;
      if (off > state.off) Object.assign(state, { off, who: `${word.textContent} at ${Math.round(t)} ms` });
    }
    if (shut && !out) return { ...state, faint };
  }
  return state;
}

const wrong = [];
const all = {};
const say = (ok, what) => {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name} ${what}`);
  if (!ok) wrong.push(what);
};
const middle = (list, part) => [...list].sort((a, b) => a - b)[Math.floor(list.length * part)] ?? 0;
const point = (frame, body, i = 0) => frame[body]?.slice(i * 3, i * 3 + 3);
const between = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** The furthest any one drop went past what its speed and springs allow, px. */
function jumps(frames) {
  let worst = { over: 0 };
  for (let i = 2; i < frames.length; i++) {
    const [a, b, c] = [frames[i - 2], frames[i - 1], frames[i]];
    const [before, after] = [(b.at - a.at) / 1000, Math.min(0.1, (c.at - b.at) / 1000)];
    if (before <= 0 || after <= 0) continue;
    for (const body of ['Planet', 'Moon', 'Ember', 'Drop']) {
      // A drop that comes or goes moves the ones after it along the list.
      if (a[body]?.length !== c[body]?.length || b[body]?.length !== c[body]?.length) continue;
      for (let n = 0; n < c[body].length / 3; n++) {
        const [p, q, r] = [point(a, body, n), point(b, body, n), point(c, body, n)];
        // Nothing is there, or only just.
        if (p[2] < 2 || q[2] < 2 || r[2] < 2) continue;
        const speed = between(p, q) / Math.min(0.1, before);
        // A loose spring's push (its stiffness, at most 260) over the longest way there is, 1000px across the window.
        const over = between(q, r) - speed * after - 0.5 * 260 * 1000 * after * after - 2;
        if (over > worst.over)
          worst = { over, body: `${body} ${n}`, frame: i, ms: Math.round((c.at - b.at) * 10) / 10 };
      }
    }
  }
  return worst;
}

for (const [size, width, height] of [
  ['desktop', 1280, 800],
  ['phone', 390, 844],
]) {
  const context = await browser.newContext({
    viewport: { width, height },
    serviceWorkers: 'block',
    hasTouch: size === 'phone',
  });
  await context.addInitScript((notes) => {
    localStorage.setItem(notes, '1');
    localStorage.setItem('rmh-lang-picked-v1', '1');
    localStorage.setItem('rmh-cookie-consent', 'essential');
  }, NOTES_SEEN);
  await context.addInitScript(record);
  const page = await context.newPage();
  const cdp = name === 'chromium' ? await context.newCDPSession(page) : null;
  await cdp?.send('Performance.enable');
  const layouts = async () => {
    const { metrics } = (await cdp?.send('Performance.getMetrics')) ?? { metrics: [] };
    return metrics.find((m) => m.name === 'LayoutCount')?.value ?? 0;
  };
  // Twice, so the reader has the site's files and the page can wait for the planet.
  for (const path of ['/news', '/services']) await page.goto(BASE + path, { waitUntil: 'load' });
  await page
    .locator('[data-planet-wet]')
    .waitFor({ state: 'attached', timeout: 10_000 })
    .catch(() => {});
  if (!(await page.locator('[data-planet-wet]').count())) {
    say(false, `${size}: no WebGL here, so nothing to read`);
    continue;
  }
  await page.waitForTimeout(3000);
  const link = (path) => page.locator(`.site-sidebar__link[href$="${path}"]`).first();

  /** What a phone does to move: the globe, then the place. */
  const openThe = (path) => async () => {
    await page.locator('[data-globe-button]').click();
    await page.waitForTimeout(1200);
    await page.locator(`.globe-nav__pin[href$="${path}"]`).evaluate((pin) => pin.click());
  };

  /** Does something and reads what was drawn. */
  const watch = async (what, act, wait = 2600) => {
    await page.evaluate(() => window.liquid.clear());
    const before = await layouts();
    await act();
    await page.waitForTimeout(wait);
    let pages;
    for (let tries = 0; !pages && tries < 5; tries++) {
      pages = await page.evaluate(() => window.liquid.take()).catch(() => page.waitForTimeout(500));
    }
    const laidOut = (await layouts()) - before;
    const frames = pages.flatMap((p) => p.frames);
    all[`${size} ${what}`] = pages;
    const gaps = frames.slice(1).map((f, i) => f.at - frames[i].at);
    console.log(
      `     ${size} ${what}: ${frames.length} frames, ${middle(gaps, 0.5).toFixed(1)} ms apart, ${middle(gaps, 0.95).toFixed(1)} at the 95th`,
    );
    for (const { page: path, frames: of } of pages) {
      const { over, body, frame, ms } = jumps(of);
      say(
        over === 0,
        `${size} ${what} on ${path}: no jump${over ? ` (${body}, ${over.toFixed(1)}px too far, frame ${frame}, ${ms} ms)` : ''}`,
      );
    }
    return { pages, frames, laidOut };
  };

  if (size === 'desktop') {
    const { frames, laidOut } = await watch('hover', async () => {
      for (let y = 200; y < 560; y += 12) await page.mouse.move(60, y);
      await page.mouse.move(900, 400);
    });
    say(frames.length > 5, 'desktop hover: the skin answers the pointer');
    if (cdp) say(laidOut <= frames.length * 1.2 + 4, `desktop hover: ${laidOut} layouts in ${frames.length} frames`);
  }

  const out = await watch('open', () => page.locator('[data-globe-button]').click());
  const [first, second] = out.frames;
  say(
    first && second && (between(point(first, 'Moon'), point(second, 'Moon')) > 0.05 || point(second, 'Planet')[2] > 1),
    `${size} open: the second frame has moved`,
  );
  if (cdp)
    say(
      out.laidOut <= out.frames.length * 0.25 + 20,
      `${size} open: ${out.laidOut} layouts in ${out.frames.length} frames`,
    );
  const pins = await page.locator('.globe-nav__pin').count();
  // From the press on: before it a desktop's planet is the limb, which holds nothing.
  const began = out.frames.findIndex((f) => f.threads);
  const hung = out.frames.slice(began).filter((f) => began >= 0 && f.Planet[2] > 20);
  const loose = hung.filter((f) => {
    if (f.threads !== pins) return true;
    const drops = Array.from({ length: f.Drop.length / 3 }, (_, i) => point(f, 'Drop', i));
    return Array.from({ length: pins }, (_, i) => f.Ends.slice(i * 4, i * 4 + 3)).some(
      (end) => end[2] > 1 && !drops.some((d) => between(d, end) < 0.05),
    );
  });
  say(
    hung.length > 2 && loose.length === 0,
    `${size} open: ${pins} places on ${pins} threads in all of ${hung.length} frames${loose.length ? ` but ${loose.length}` : ''}`,
  );
  const home = await watch('close', () => page.keyboard.press('Escape'));
  for (const [what, frames] of Object.entries({ open: out.frames, close: home.frames })) {
    const sizes = frames.slice(1).filter((f, i) => f.pixels !== frames[i].pixels).length;
    say(sizes <= 1, `${size} ${what}: the canvas changes size ${sizes} time(s)`);
  }
  if (size === 'desktop') {
    const { off, who, faint, read } = await page.evaluate(names);
    say(
      read > 40 && off < 4,
      `desktop names: on their drops all the way (${off.toFixed(1)}px off, ${who}, ${read} read)`,
    );
    say(faint !== null && faint > 0.95, `desktop names: all there as the planet lands (the palest at ${faint})`);
    await page.waitForTimeout(1500);
  }

  const go = async (what, act, from, to) => {
    const rest = await page.evaluate(() => window.liquid.last());
    const { pages } = await watch(what, act, 3200);
    if (pages.length === 1) {
      const [{ frames }] = pages;
      const at = frames.findIndex((f) => f.page.endsWith(to));
      if (at >= 0) {
        // Where nothing moved before the press, the picture at rest is the frame before.
        const [a, b] = [frames[at - 1] ?? rest, frames[at]];
        const gap = between(point(a, 'Ember'), point(b, 'Ember'));
        const most = 12 + Math.min(100, b.at - a.at) * 3;
        say(
          gap < most,
          `${size} ${what}: the water goes on in the same document (${gap.toFixed(1)}px in ${(b.at - a.at).toFixed(0)} ms)`,
        );
        return;
      }
    }
    const [left, entered] = [pages.find((p) => p.page.endsWith(from)), pages.findLast((p) => p.page.endsWith(to))];
    if (!left?.last || !entered?.frames.length || left === entered) {
      return say(false, `${size} ${what}: read ${pages.map((p) => `${p.page} ${p.frames.length}`).join(', ')}`);
    }
    const [a, b] = [left.last, entered.frames[0]];
    const gap = between(point(a, 'Ember'), point(b, 'Ember'));
    say(gap < 2, `${size} ${what}: the ember goes on from where it was (${gap.toFixed(1)}px off)`);
    // The canvas before the first paint, or the still ember in the same place. From the open planet there is no still
    // picture to show: where the canvas is late, the next page is there first.
    if (size === 'phone' && what === 'move') return;
    const y = Number.parseFloat(entered.still);
    say(
      entered.frames[0].at <= entered.paint + 1 || Number.isFinite(y),
      `${size} ${what}: nothing else is shown first (painted ${(entered.paint - b.at).toFixed(0)} ms after its first frame)`,
    );
  };
  if (size === 'desktop') await go('move', () => link('/news').click(), '/services', '/news');
  else {
    await page.goto(`${BASE}/services`);
    await page.waitForTimeout(2500);
    await go('move', openThe('/games'), '/services', '/games');
    // A phone has the globe alone: the water stays in it while the page and the browser's toolbar move.
    // From rest: what still ran down would draw before this moves the page, and be a frame behind it.
    await page.waitForFunction(
      () => {
        const at = window.liquid.last()?.at;
        const still = at === window.was;
        window.was = at;
        return still;
      },
      null,
      { polling: 500 },
    );
    const worst = await page.evaluate(ride);
    say(
      worst !== null && worst < 0.5,
      `phone scroll: the globe is drawn on its own button (${worst?.toFixed(2)}px off)`,
    );
  }
  await go('back', () => page.goBack({ waitUntil: 'commit' }), size === 'desktop' ? '/news' : '/games', '/services');

  await page.waitForTimeout(2500);
  await page.evaluate(() => window.liquid.clear());
  await page.waitForTimeout(700);
  const rest = await page.evaluate(() => window.liquid.take());
  say(rest.at(-1).frames.length === 0, `${size}: at rest nothing is drawn (${rest.at(-1).frames.length} frames)`);
  const sharp = await page.evaluate(() => {
    const canvas = document.querySelector('.globe-nav__water');
    return canvas.width / canvas.clientWidth;
  });
  say(sharp >= 0.99, `${size}: the picture left on screen is sharp (${sharp.toFixed(2)} px a CSS px)`);
  await context.close();
}

await browser.close();
if (flag('out')) writeFileSync(flag('out'), JSON.stringify(all));
console.log(wrong.length ? `\n${wrong.length} check(s) failed` : '\nevery check passed');
process.exit(wrong.length ? 1 : 0);
