// ─────────────────────────────────────────────────────────────────────────────
// MJify idle takeover browser check (spec section 8, NFR-2, NFR-9).
//
//   BASE_URL=http://localhost:7005 CHROMIUM_PATH=/opt/pw-browsers/chromium node testing/e2e/mjify-idle.mjs
//   MJIFY_IDLE_SHOTS=/some/dir …      # also run the screenshot gallery (page, 0.3 s, 3 s, 6 s, settled)
//   MJIFY_IDLE_SLOW=3 …               # multiply the "appears by" and "frames stop within" limits (default 3)
//
// Automated browsers have the takeover off unless localStorage['rmh-idle-mjify'] is 'on', so every context but the
// "pref absent" one sets it before any page script runs. SwiftShader would make the site decline (FR-I8: a software
// renderer is "low end"), so the init script masks WEBGL_debug_renderer_info as privacy browsers do. The dev server compiles modules on first use, so one
// warm-up takeover is allowed to happen before any timed run starts.
//
// On ROUTE (default /help) at 1280 x 800:
//   NFR-2     at 3 s no frame is pending or requested, no Worker exists, no WebGL context was created by this
//             feature, no request for mjify_core was made
//   appears   with no input a body > canvas[aria-hidden] with pointer-events none exists by 11.5 s (x slow)
//   first     a screenshot 300 ms after it appears differs from the page at 7 s by <= 6 / 255 inside the square; the
//             canvas's computed opacity reaches '1' within 2 s x slow of the first morph frame (the fade-in ran)
//   frames    while the overlay exists and before it settles, frame callbacks attributed to the feature were counted
//   morph     once frame callbacks have stopped, the square differs from the page at 7 s by more than
//             max(2.0, 3 x the first-frame difference)
//   stops     frame callbacks stop within 40 s of the overlay appearing (x slow)
//   wake      mouse.move removes the canvas within 700 ms + 2 x the slowest morph frame interval (at most 1500 ms),
//             then nothing is pending, the canvas count equals the count before, every WebGL context the feature
//             created is lost and no iframe[id^="__SANDBOX__"] is left; again with a click on a link inside the square mid-morph, which
//             must also navigate (AC-I5)
// On /: the 3D world opens; the overlay appears, differs by <= 12 / 255 from the page just before, mouse.move
// removes it. A key press at 9 s (during preparation) keeps the overlay away for the next 4 s, leaves no
// screenshot-library iframe, and a later takeover still appears (also at 8.3 s when the capture is done by 9 s);
// outside    /games and /rmh-capital, pages outside the site shell that are listed as still sections: the overlay
//            appears and a mouse move removes it
// pref absent: nothing in 12 s; /terms (static, no script): nothing; prefers-reduced-motion: nothing; /mjify and
// /canvas: nothing; /laundry-sort (a game outside the shell, not listed): nothing; no console error and no
// securitypolicyviolation.
// aligned    on ROUTE with a fixture in front of the content (an inline button on a line set in a font no text
//            uses, a block whose last child's margin collapses out of it, a baseline-aligned row, rows after a
//            generated ::before box) and the page scrolled so those lie above the square: the
//            takeover's first frame, held still, matches the page with no shift (best offset 0, 0 over +-4 x +-40 px)
//            and leaves no data-mjify-* attribute on the page
// images     an <img> from another origin inside the square is drawn from /api/image-proxy (one request, sized for
//            its box), not left blank
// under      a sticky layer behind sections the page paints over it is drawn under them: a point inside a band over
//            the layer and a point in the layer's window match the page within 12 / 255 per channel; again with the
//            page taking no pointer events (as under an open dialog)
// carried    an auto margin on a flex item and on a block, an inline SVG texture drawn through its own filter, and
//            a plane tilted past the viewer's eye and filled from a page pattern show the page's colours in the
//            held first frame, with a backdrop video (muted, looping, no controls) playing on the page; so do a
//            moved block after a margin that collapsed out of its neighbour, a block after a captioned table, the
//            fronts of two flip cards (one turned with transform, one with rotate), a box moved into the square out
//            of a spacer far outside it, a box aligned to the baseline of a turned-away one, four canvases over
//            something painted before them (a background, a border, text, a box placed lower), and an opaque
//            column that holds a canvas, over a canvas fixed behind the page; all below a table the capture
//            emptied, with a table laid out as a block among them; and a fixed layer's ring outside its box and
//            the box placed in its corner
// fonts      the held first frame on /roadmap scrolled 1500 px differs from the page by <= 2.0 / 255 (each capture
//            image is drawn again once its embedded fonts apply)
// dense      in a browser that lays the page out in device pixels (two to the CSS pixel, a 390 x 844 window): the
//            held first frame on /rmh-cars and /homes differs from the page by <= 1.0 / 255; and on ROUTE
//            scrolled, two bands and the button of a file field the page has styled show the page's colours, and
//            so does the place where a bar stuck to the bottom of the window and a banner fixed there, both outside
//            the square, would be drawn if they kept to the bottom of the capture's own picture
// phone      in a browser with three device pixels to the CSS pixel (a 390 x 844 window): the held first frame on
//            /adaptive-intelligence/simulations scrolled 2900 px differs from the page by <= 1.5 / 255, on
//            /deeplink/co-scientist scrolled 5870 px by <= 0.4 and on /homes/rent-split at the top (faces loaded
//            with font-display: optional) by <= 0.5; and on ROUTE scrolled, no more than 100 pixels
//            differ around each part of a fixture: twelve boxes with a border of 1.5 px over a band, the second
//            row of a table with collapsed borders whose first row is above the square, 192 lines of a numeric
//            line height that each hold a mark, a fixed box at a fraction of a pixel with a transform that moves
//            nothing and bands at fractions inside it, the rule a fixed box above the square hangs into it, and
//            the end of a box over 4000 px long, with a band held from its end, that lies on the middle of a
//            device pixel and whose height six digits report a step of the layout short, and a generated box
//            with a background image that a box above the square, inside one that clips sideways, carries
//            into it, and a tick box ticked, an option chosen and a text area filled in since the page was
//            made, with a time field shaped as the site's, and a box with a depth that moves nothing in its plane
//            under a margin that collapsed out of the box above it, a strip that scrolls sideways with its
//            content at its foot and a scrollbar that takes no room on the page, and a table with collapsed
//            borders whose head, out of the square, has a wider rule than its rows, over a group of rows that is
//            out of the square too, a heading out of the square whose rule under its text has a top margin, a
//            strip panned sideways whose content is an svg, and a box at a fraction of a pixel that an animation
//            grew and left at scale 1; and on
//            /rmh-research/authors the held first frame of a second takeover, 2972 px down from the first,
//            differs from the page by <= 1.0
// unfocused  with document.hasFocus() false the takeover still appears; a blur event leaves it up; a focus event on
//            the window returns the page with the return animation (not at once) within the wake limit
// Exits 1 on the first failure.
// ─────────────────────────────────────────────────────────────────────────────
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { chromium } from 'playwright';
import sharp from 'sharp';

const BASE = (process.env.BASE_URL ?? 'http://localhost:7005').replace(/\/$/, '');
const SHOTS = process.env.MJIFY_IDLE_SHOTS || '';
// /terms and the other staticDocument pages are never hydrated (no script), so the takeover cannot run there.
const ROUTE = process.env.MJIFY_IDLE_ROUTE ?? '/help';
const SLOW = Number(process.env.MJIFY_IDLE_SLOW ?? 3);
const APPEAR_BY_MS = 11_500 * SLOW;
const STOP_WITHIN_MS = 40_000 * SLOW;
const RESTORE_LIMIT_MS = 1500;
const FIRST_FRAME_DIFF = 6;
const WORLD_DIFF = 12;
const MORPH_MIN_DIFF = 2.0;
const MORPH_FIRST_FACTOR = 3;
// The held first frame against the page under it; a 2 px shift of the fixture's rows is several times this.
const ALIGNED_DIFF = 3;
// A capture image not drawn a second time measured 4.7 on /roadmap scrolled 1500 px; with the redraw 0.5.
const FONTS_DIFF = 2.0;
// A copy laid out at one device pixel to the CSS pixel and magnified measured 3.1 on /rmh-cars and 1.6 on /homes;
// laid out as the page is, 0.1 and under.
const DENSE_DIFF = 1.0;
// At three device pixels to the CSS pixel. A font measured in another text mode than its text is drawn in gave 3.3
// on /adaptive-intelligence/simulations scrolled 2900 px, where the capture's own is 0.7. A web font drawn where the
// page had not taken it up gave 0.8 on /deeplink/co-scientist scrolled 5870 px, where the capture's own is 0.05
// (the page takes the font up when it arrives in time, and the check then passes either way). Faces the page loads
// with `font-display: optional` and draws with, embedded as they are, set /homes/rent-split's title and labels in the
// next family: 2.5, where the capture's own is 0.02.
const PHONE_DIFF = { '/adaptive-intelligence/simulations': 1.5, '/deeplink/co-scientist': 0.4, '/homes/rent-split': 0.5 };
const PHONE_SCROLL = { '/deeplink/co-scientist': 5870, '/homes/rent-split': 0 };
// Pixels around one part of the fixture that differ by more than 48 / 255. Each fault moves an edge by a device
// pixel or more and measured 144 or over; the capture's own is 0.
const PHONE_PIXELS = 100;
// A second takeover of one page load, further down the page. Fonts embedded from the first capture's list alone
// left the names here in a fallback font and measured 4.6; with its own fonts the capture measures 0.01.
const PHONE_SECOND = { route: '/rmh-research/authors', scroll: 2972, diff: 1.0 };
// The return runs for at least the 150 ms fade; a teardown removes the canvas in the same task.
const RETURN_AT_LEAST_MS = 150;

const log = (line) => console.log(line);
const problems = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Runs before any page script: the switch the automation needs. */
function prefOn() {
  try {
    localStorage.setItem('rmh-idle-mjify', 'on');
  } catch {
    /* storage blocked */
  }
}

/** Runs before any page script: what NFR-2 forbids, and the takeover's own life cycle. */
function instrument() {
  const s = {
    pending: new Set(),
    requested: 0,
    mjifyRequested: 0,
    mjifyPending: new Set(),
    mjifyFrames: [],
    glMjify: [],
    contexts: [],
    workers: 0,
    workerAt: null,
    solvePostedAt: null,
    solvedAt: null,
    appeared: null,
    opacityTransitions: [],
    removed: null,
    wakeAt: null,
    csp: [],
  };
  Object.defineProperty(window, '__idle', { value: s });

  const raf = window.requestAnimationFrame.bind(window);
  const caf = window.cancelAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => {
    s.requested += 1;
    // Reads the module URLs in the stack, so it needs the dev server (a bundled build has no "mjify" in them);
    // the frame count assertion makes a broken attribution fail the run.
    const mine = /mjify/.test(new Error().stack ?? '');
    if (mine) s.mjifyRequested += 1;
    const id = raf((t) => {
      s.pending.delete(id);
      s.mjifyPending.delete(id);
      if (mine) s.mjifyFrames.push(t);
      cb(t);
    });
    s.pending.add(id);
    if (mine) s.mjifyPending.add(id);
    return id;
  };
  window.cancelAnimationFrame = (id) => {
    s.pending.delete(id);
    s.mjifyPending.delete(id);
    caf(id);
  };

  const GL = /^(experimental-)?webgl2?$/;
  const original = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (type, ...rest) {
    const ctx = original.call(this, type, ...rest);
    if (ctx && GL.test(String(type))) {
      const mjify = /mjify/.test(new Error().stack ?? '');
      s.contexts.push({ type: String(type), mjify });
      if (mjify && !s.glMjify.includes(ctx)) s.glMjify.push(ctx);
    }
    return ctx;
  };

  // The site declines the takeover on a software renderer (FR-I8, isLowEndCapability), and this box only has
  // SwiftShader. A browser that masks the renderer string is treated as capable, so the string is masked here.
  for (const Ctx of [window.WebGLRenderingContext, window.WebGL2RenderingContext]) {
    if (!Ctx) continue;
    const getExtension = Ctx.prototype.getExtension;
    Ctx.prototype.getExtension = function (name) {
      return name === 'WEBGL_debug_renderer_info' ? null : getExtension.call(this, name);
    };
  }

  const NativeWorker = window.Worker;
  window.Worker = class extends NativeWorker {
    constructor(...args) {
      super(...args);
      s.workers += 1;
      s.workerAt ??= performance.now();
      const post = this.postMessage.bind(this);
      this.postMessage = (message, ...more) => {
        if (message && message.type === 'solve') s.solvePostedAt = performance.now();
        return post(message, ...more);
      };
      this.addEventListener('message', (e) => {
        if (e.data && e.data.type === 'solved') s.solvedAt = performance.now();
      });
    }
  };

  document.addEventListener('securitypolicyviolation', (e) => {
    // The dev server's own tooling evals on every page (with or without the takeover); that is not this feature.
    if (e.blockedURI !== 'eval' || /mjify/.test(e.sourceFile ?? '')) s.csp.push(`${e.violatedDirective} ${e.blockedURI}`);
  });
  window.addEventListener(
    'pointermove',
    () => {
      if (s.wakeAt === null) s.wakeAt = performance.now();
    },
    { capture: true },
  );

  const isOverlay = (n) =>
    n instanceof HTMLCanvasElement && n.parentNode === document.body && /z-idle-takeover/.test(n.style.zIndex);
  new MutationObserver((records) => {
    for (const r of records) {
      for (const n of r.addedNodes) {
        if (!isOverlay(n)) continue;
        if (s.appeared === null) s.appeared = performance.now();
        n.addEventListener('transitionrun', (e) => {
          if (e.propertyName === 'opacity') s.opacityTransitions.push(performance.now());
        });
      }
      for (const n of r.removedNodes) {
        if (n instanceof HTMLCanvasElement && /z-idle-takeover/.test(n.style.zIndex)) s.removed = performance.now();
      }
    }
  }).observe(document, { childList: true, subtree: true });
}

const overlayInfo = (page) =>
  page.evaluate(() => {
    const c = [...document.body.children].find(
      (n) => n instanceof HTMLCanvasElement && /z-idle-takeover/.test(n.style.zIndex),
    );
    if (!c) return null;
    const r = c.getBoundingClientRect();
    return {
      ariaHidden: c.getAttribute('aria-hidden'),
      pointerEvents: getComputedStyle(c).pointerEvents,
      rect: { x: Math.round(r.left), y: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height) },
    };
  });
const canvasCount = (page) => page.evaluate(() => document.querySelectorAll('canvas').length);
// The page's own animation (the globe's drift) also uses frames; the feature's are told apart by their stack.
const pendingNow = (page) => page.evaluate(() => window.__idle.mjifyPending.size);
const sinceAppeared = (page) => page.evaluate(() => performance.now() - window.__idle.appeared);

async function newPage(browser, { pref = true, viewport = { width: 1280, height: 800 }, ignoredConsole = null, ...options } = {}) {
  const context = await browser.newContext({ viewport, ...options });
  if (pref) await context.addInitScript(prefOn);
  await context.addInitScript(instrument);
  const page = await context.newPage();
  page.on('console', (m) => {
    if (m.type() !== 'error') return;
    if (ignoredConsole) ignoredConsole.push(m.text());
    else problems.push(`console error on ${page.url()}: ${m.text()}`);
  });
  page.on('pageerror', (e) => problems.push(`page error on ${page.url()}: ${e.message}`));
  page.__requests = [];
  page.on('request', (r) => page.__requests.push(r.url()));
  return { context, page };
}

async function closeChecked(context, page, label) {
  const csp = await page.evaluate(() => window.__idle.csp).catch(() => []);
  if (csp.length) problems.push(`${label}: securitypolicyviolation ${csp.join(', ')}`);
  await context.close();
}

/** Mean absolute difference per channel, 0..255, between two PNG screenshots of the same size. */
async function meanDiff(a, b) {
  const [ra, rb] = await Promise.all([sharp(a).removeAlpha().raw().toBuffer(), sharp(b).removeAlpha().raw().toBuffer()]);
  assert.equal(ra.length, rb.length, 'screenshots differ in size');
  let sum = 0;
  for (let i = 0; i < ra.length; i++) sum += Math.abs(ra[i] - rb[i]);
  return sum / ra.length;
}

/** How many pixels inside `rect` (window coordinates) differ by more than 48 / 255 between two shots of `sq`. */
async function pixelsOff(a, b, sq, rect) {
  const raw = (buf) => sharp(buf).removeAlpha().raw().toBuffer({ resolveWithObject: true });
  const [ra, rb] = await Promise.all([raw(a), raw(b)]);
  assert.equal(ra.data.length, rb.data.length, 'screenshots differ in size');
  const { width, height } = ra.info;
  const ratio = width / sq.width;
  const x0 = Math.max(0, Math.floor((rect.left - sq.x) * ratio));
  const x1 = Math.min(width, Math.ceil((rect.right - sq.x) * ratio));
  const y0 = Math.max(0, Math.floor((rect.top - sq.y) * ratio));
  const y1 = Math.min(height, Math.ceil((rect.bottom - sq.y) * ratio));
  let off = 0;
  for (let y = y0; y < y1; y++) {
    for (let x = x0; x < x1; x++) {
      const i = (y * width + x) * 3;
      const d = Math.max(Math.abs(ra.data[i] - rb.data[i]), Math.abs(ra.data[i + 1] - rb.data[i + 1]), Math.abs(ra.data[i + 2] - rb.data[i + 2]));
      if (d > 48) off++;
    }
  }
  return off;
}

const save = (name, buf) => {
  if (!SHOTS) return;
  fs.mkdirSync(SHOTS, { recursive: true });
  fs.writeFileSync(path.join(SHOTS, name), buf);
};

async function waitAppear(page, limitMs) {
  await page.waitForFunction(() => window.__idle.appeared !== null, null, { timeout: limitMs, polling: 50 });
}
async function waitStopped(page, limitMs) {
  // Frames are done when none is pending for a quiet stretch after the overlay is up.
  const start = Date.now();
  let quiet = 0;
  while (Date.now() - start < limitMs) {
    quiet = (await pendingNow(page)) === 0 ? quiet + 1 : 0;
    if (quiet >= 4) return Date.now() - start;
    await sleep(250);
  }
  throw new Error(`frame callbacks still pending ${limitMs} ms after the overlay appeared`);
}

/** Wake with `act`, return ms from the input event to the canvas being gone. */
async function wake(page, act) {
  await page.evaluate(() => {
    window.__idle.wakeAt = null;
    window.__idle.removed = null;
  });
  await act();
  await page.waitForFunction(() => window.__idle.removed !== null, null, { timeout: 8000, polling: 20 });
  return page.evaluate(() => window.__idle.removed - window.__idle.wakeAt);
}

async function firstLink(page, rect) {
  return page.evaluate((rect) => {
    for (const a of document.querySelectorAll('a[href^="/"]')) {
      const r = a.getBoundingClientRect();
      const x = r.left + r.width / 2;
      const y = r.top + r.height / 2;
      if (r.width === 0 || r.height === 0) continue;
      if (x < rect.x || x > rect.x + rect.width || y < rect.y || y > rect.y + rect.height) continue;
      const hit = document.elementFromPoint(x, y);
      if (hit && (a === hit || a.contains(hit))) return { href: a.getAttribute('href'), x, y };
    }
    return null;
  }, rect);
}

/**
 * Runs before any page script: holds the takeover on its first frame (the capture at rest), hidden until asked.
 * The first `skip` takeovers run as they are.
 */
function holdFirstFrame(skip = 0) {
  const isOverlay = (n) => n instanceof HTMLCanvasElement && /z-idle-takeover/.test(n.style.zIndex);
  let seen = 0;
  new MutationObserver((records) => {
    for (const r of records) {
      for (const n of r.addedNodes) {
        if (!isOverlay(n) || seen++ < skip) continue;
        n.style.transition = 'none';
        n.style.visibility = 'hidden';
        // No frame from here on: the sim never steps, so the canvas keeps what the capture drew.
        window.requestAnimationFrame = () => 0;
        window.__held = n;
      }
    }
  }).observe(document, { childList: true, subtree: true });
}

const showHeld = (page) =>
  page.evaluate(() => {
    window.__held.style.setProperty('opacity', '1', 'important');
    window.__held.style.visibility = 'visible';
  });

/**
 * Runs in the page: content that the capture used to misplace. An inline-flex button and a block whose child's
 * bottom margin collapses out of it sit above the rows; scrolled out of the square they are cloned without their
 * children, which used to change the line's height and drop the margin. The button's line is set in the page's
 * font, which no text of the fixture uses. The rows sit in a block with a generated ::before box, which is not a
 * margin to pin.
 */
function alignmentFixture() {
  const host = document.querySelector('main') ?? document.body;
  const box = document.createElement('div');
  box.id = '__idle_align_fixture';
  const rows = Array.from(
    { length: 60 },
    (_, i) =>
      `<p style="margin:0;padding:6px 0;border-bottom:2px solid #223;font:14px/20px monospace">row ${i} <a href="/help" style="display:inline-block;padding:0 4px;border:1px solid #223">link ${i}</a> the quick brown fox jumps over the lazy dog</p>`,
  ).join('');
  box.innerHTML = `
    <style>#__idle_align_fixture .with-before::before{content:"";display:block;height:9px}</style>
    <button type="button" style="display:inline-flex;align-items:center;gap:6px;height:20px;padding:0;border:0;background:none;font:12px/1 monospace"><svg width="16" height="16" viewBox="0 0 16 16"><rect width="16" height="16" fill="#223"/></svg><span>Menu</span></button>
    <header style="margin-bottom:14px"><h1 style="margin:0;font:700 28px/1.1 sans-serif">Alignment fixture</h1></header>
    <div><div style="height:80px;margin-bottom:12px;background:#ccd"></div></div>
    <section><div style="margin-top:20px;height:40px;background:#dcc"></div></section>
    <div><p style="margin:0 0 16px;font:14px/20px monospace">A kept block whose last child has a bottom margin.</p></div>
    <div style="display:flex;align-items:baseline;gap:8px"><div style="font:28px/1 sans-serif"><span>Big</span></div><div style="font:12px/1 sans-serif">small, aligned on the baseline</div></div>
    <div class="with-before">${rows}</div>`;
  host.prepend(box);
}

/** The offset of `b` against `a` (PNG screenshots of one size) with the smallest mean luminance difference. */
async function bestOffset(a, b, rangeX, rangeY) {
  const raw = async (buf) => {
    const { data, info } = await sharp(buf).removeAlpha().raw().toBuffer({ resolveWithObject: true });
    return { data, width: info.width, height: info.height };
  };
  const [A, B] = await Promise.all([raw(a), raw(b)]);
  assert.equal(A.data.length, B.data.length, 'screenshots differ in size');
  const { width, height } = A;
  const lum = (img, x, y) => {
    const i = (y * width + x) * 3;
    return 0.299 * img.data[i] + 0.587 * img.data[i + 1] + 0.114 * img.data[i + 2];
  };
  const cost = (dx, dy) => {
    let sum = 0;
    let n = 0;
    for (let y = rangeY; y < height - rangeY; y += 2) {
      for (let x = rangeX; x < width - rangeX; x += 2) {
        sum += Math.abs(lum(A, x, y) - lum(B, x + dx, y + dy));
        n++;
      }
    }
    return sum / n;
  };
  let best = { dx: 0, dy: 0, diff: cost(0, 0) };
  const atZero = best.diff;
  for (let dy = -rangeY; dy <= rangeY; dy++) {
    for (let dx = -rangeX; dx <= rangeX; dx++) {
      const diff = cost(dx, dy);
      if (diff < best.diff - 1e-9) best = { dx, dy, diff };
    }
  }
  return { ...best, atZero };
}

/** Content put into the page before React has hydrated it is thrown away with the mismatch, so wait for that. */
const hydrated = (page) =>
  page.waitForFunction(
    () => {
      const main = document.querySelector('main');
      return main !== null && Object.keys(main).some((k) => k.startsWith('__reactFiber'));
    },
    null,
    { timeout: 60_000 },
  );

const squareOf = (page) =>
  page.evaluate(() => {
    const s = Math.min(document.documentElement.clientWidth, document.documentElement.clientHeight);
    return {
      x: Math.floor((document.documentElement.clientWidth - s) / 2),
      y: Math.floor((document.documentElement.clientHeight - s) / 2),
      width: s,
      height: s,
    };
  });

const LAUNCH_ARGS = ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'];
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || undefined,
  args: LAUNCH_ARGS,
});

try {
  // ── Warm-up: the first takeover of a dev server's life compiles its modules ────────────────────────────────
  {
    const { context, page } = await newPage(browser);
    await page.goto(BASE + ROUTE, { waitUntil: 'load' });
    const started = Date.now();
    await waitAppear(page, 120_000).catch(() => {});
    log(`warm-up    first takeover ${((Date.now() - started) / 1000).toFixed(1)} s after load (not timed)`);
    await sleep(500);
    await closeChecked(context, page, 'warm-up');
  }

  // ── ROUTE: rest, appearance, first frame, morph, stop, wake by pointer ───────────────────────────────────
  const route = ROUTE;
  {
    const { context, page } = await newPage(browser);
    const t0 = Date.now();
    await page.goto(BASE + route, { waitUntil: 'load' });
    const sinceLoad = () => Date.now() - t0;
    const waitUntil = async (ms) => {
      const left = ms - sinceLoad();
      if (left > 0) await sleep(left);
    };

    // NFR-2 at 3 s.
    await waitUntil(2500);
    const rest = await page.evaluate(
      () =>
        new Promise((resolve) => {
          const s = window.__idle;
          const start = s.requested;
          const mjStart = s.mjifyRequested;
          let maxPending = s.mjifyPending.size;
          const timer = setInterval(() => (maxPending = Math.max(maxPending, s.mjifyPending.size)), 25);
          setTimeout(() => {
            clearInterval(timer);
            resolve({ requested: s.mjifyRequested - mjStart, maxPending, otherRequested: s.requested - start });
          }, 1000);
        }),
    );
    const early = await page.evaluate(() => ({
      workers: window.__idle.workers,
      mjifyContexts: window.__idle.contexts.filter((c) => c.mjify).length,
    }));
    const coreRequests = page.__requests.filter((u) => /mjify_core/.test(u));
    log(
      `${route.padEnd(8)} at ~3 s: rAF requested by the feature ${rest.requested} (by the page ${rest.otherRequested - rest.requested}), max pending ${rest.maxPending}, ` +
        `workers ${early.workers}, mjify webgl contexts ${early.mjifyContexts}, mjify_core requests ${coreRequests.length}`,
    );
    assert.equal(rest.requested, 0, `${route}: ${rest.requested} requestAnimationFrame calls at 3 s`);
    assert.equal(rest.maxPending, 0, `${route}: a frame callback was pending at 3 s`);
    assert.equal(early.workers, 0, `${route}: a Worker existed at 3 s`);
    assert.equal(early.mjifyContexts, 0, `${route}: the feature created a WebGL context at 3 s`);
    assert.equal(coreRequests.length, 0, `${route}: mjify_core was requested at 3 s`);

    // The page as it is at 7 s.
    await waitUntil(6800);
    const countBefore = await canvasCount(page);
    const square = await page.evaluate(() => {
      const s = Math.min(document.documentElement.clientWidth, document.documentElement.clientHeight);
      return {
        x: Math.round((document.documentElement.clientWidth - s) / 2),
        y: Math.round((document.documentElement.clientHeight - s) / 2),
        width: s,
        height: s,
      };
    });
    const pageShot = await page.screenshot({ clip: square });
    save('page-1280-0-page.png', pageShot);

    // Appearance.
    await waitAppear(page, APPEAR_BY_MS - sinceLoad() + 1000);
    const appearedAt = sinceLoad();
    const timing = await page.evaluate(() => ({
      worker: window.__idle.workerAt,
      posted: window.__idle.solvePostedAt,
      solved: window.__idle.solvedAt,
      appeared: window.__idle.appeared,
    }));
    const info = await overlayInfo(page);
    assert.ok(info, 'the overlay canvas is in the document');
    assert.equal(info.ariaHidden, 'true');
    assert.equal(info.pointerEvents, 'none');
    assert.deepEqual(info.rect, square, 'the overlay covers the centered square');
    log(
      `appears    overlay ${(appearedAt / 1000).toFixed(1)} s after load (limit ${(APPEAR_BY_MS / 1000).toFixed(1)} s); ` +
        `capture <= ${(timing.posted - timing.worker).toFixed(0)} ms (worker created to solve posted), ` +
        `solve ${(timing.solved - timing.posted).toFixed(0)} ms (posted to solved)`,
    );
    assert.ok(appearedAt <= APPEAR_BY_MS, `overlay appeared at ${appearedAt} ms, limit ${APPEAR_BY_MS}`);

    // First frame is the page.
    const lag = await sinceAppeared(page);
    if (lag < 300) await sleep(300 - lag);
    const shotAt = await sinceAppeared(page);
    const firstShot = await page.screenshot({ clip: square });
    save('page-1280-1-first.png', firstShot);
    const dFirst = await meanDiff(pageShot, firstShot);
    log(`first      mean difference from the page ${dFirst.toFixed(2)} / 255 (screenshot ${shotAt.toFixed(0)} ms after appearing; limit ${FIRST_FRAME_DIFF})`);
    assert.ok(dFirst <= FIRST_FRAME_DIFF, `first frame differs from the page by ${dFirst.toFixed(2)}`);

    // The canvas is appended at the end of preparation but stays at opacity 0 until show() starts the morph, which
    // can be later (idle time counts from the last input, not from load). The fade-in is measured from show(),
    // whose first frame callback is the first one attributed to the feature.
    await page.waitForFunction(() => window.__idle.mjifyFrames.length > 0, null, { timeout: 20_000, polling: 25 });
    // Poll instead of reading at a fixed offset: a loaded machine can take longer than 300 ms to finish the fade.
    const fadeLimit = 2000 * SLOW;
    const fade = await page.evaluate(
      (limit) =>
        new Promise((resolve) => {
          const readOpacity = () => {
            const c = [...document.body.children].find(
              (n) => n instanceof HTMLCanvasElement && /z-idle-takeover/.test(n.style.zIndex),
            );
            return c ? getComputedStyle(c).opacity : null;
          };
          const t0 = window.__idle.mjifyFrames[0];
          const poll = () => {
            const opacity = readOpacity();
            const sinceShow = performance.now() - t0;
            if (opacity === '1' || sinceShow >= limit) {
              resolve({ opacity, sinceShow, showAfterAppend: t0 - window.__idle.appeared });
            } else setTimeout(poll, 25);
          };
          poll();
        }),
      fadeLimit,
    );
    log(`fade-in    computed opacity ${fade.opacity} reached after ${fade.sinceShow.toFixed(0)} ms from the first morph frame (limit ${fadeLimit} ms; first frame ${fade.showAfterAppend.toFixed(0)} ms after the canvas was appended; needs '1')`);
    assert.equal(fade.opacity, '1', `the overlay fade-in did not complete within ${fadeLimit} ms of the morph starting (last opacity ${fade.opacity})`);
    const fadeRuns = await page.evaluate(() => window.__idle.opacityTransitions.length);
    log(`fade-in    opacity transitions started on the overlay: ${fadeRuns} (needs >= 1)`);
    assert.ok(fadeRuns >= 1, 'no opacity transition ran on the overlay');

    // Frames: the feature's own frame callbacks run while the overlay is up (also proves the attribution works).
    const framesWhileUp = await page.evaluate(() => ({
      n: window.__idle.mjifyFrames.filter((t) => t >= window.__idle.appeared).length,
      overlay: [...document.body.children].some(
        (n) => n instanceof HTMLCanvasElement && /z-idle-takeover/.test(n.style.zIndex),
      ),
    }));
    log(`frames     ${framesWhileUp.n} frame callbacks attributed to the feature since the overlay appeared (overlay present: ${framesWhileUp.overlay}; needs > 0)`);
    assert.ok(framesWhileUp.overlay, 'the overlay is gone before it settled');

    // Frames stop.
    const stoppedIn = await waitStopped(page, STOP_WITHIN_MS);
    const sinceUp = await sinceAppeared(page);
    log(`stops      frame callbacks stopped ${(sinceUp / 1000).toFixed(1)} s after the overlay appeared (limit ${(STOP_WITHIN_MS / 1000).toFixed(0)} s; waited ${(stoppedIn / 1000).toFixed(1)} s)`);
    assert.ok(sinceUp <= STOP_WITHIN_MS, `frames stopped ${sinceUp} ms after appearing`);
    const settledShot = await page.screenshot({ clip: square });
    save('page-1280-3-settled.png', settledShot);
    const dSettled = await meanDiff(pageShot, settledShot);
    const morphNeeds = Math.max(MORPH_MIN_DIFF, MORPH_FIRST_FACTOR * dFirst);
    log(`morph      settled square differs from the page by ${dSettled.toFixed(2)} / 255 (needs > ${morphNeeds.toFixed(2)} = max(${MORPH_MIN_DIFF}, ${MORPH_FIRST_FACTOR} x ${dFirst.toFixed(2)}))`);
    assert.ok(dSettled > morphNeeds, `settled square differs from the page by only ${dSettled.toFixed(2)} (needs > ${morphNeeds.toFixed(2)})`);

    // The return no longer depends on the frame rate: allow two of the slowest morph frames beyond the 700 ms spec.
    const slowest = await page.evaluate(() => {
      const t = window.__idle.mjifyFrames.filter((x) => x >= window.__idle.appeared);
      let max = 0;
      for (let i = 1; i < t.length; i++) max = Math.max(max, t[i] - t[i - 1]);
      return max;
    });
    const wakeLimit = Math.min(1500, 700 + 2 * slowest);

    // Wake by pointer.
    const restored = await wake(page, () => page.mouse.move(5, 5));
    log(`wake       mouse.move to canvas removed ${restored.toFixed(0)} ms (spec limit 700 ms; asserted ${wakeLimit.toFixed(0)} ms = 700 + 2 x slowest morph frame ${slowest.toFixed(0)} ms, at most ${RESTORE_LIMIT_MS})`);
    assert.ok(restored <= wakeLimit, `restored in ${restored} ms, limit ${wakeLimit}`);
    await sleep(600);
    const after = await page.evaluate(() => ({
      glTotal: window.__idle.glMjify.length,
      glLive: window.__idle.glMjify.filter((gl) => !gl.isContextLost()).length,
      sandboxes: document.querySelectorAll('iframe[id^="__SANDBOX__"]').length,
    }));
    log(`cleanup    feature WebGL contexts ${after.glTotal} (not lost: ${after.glLive}), screenshot-library iframes left ${after.sandboxes}`);
    assert.ok(after.glTotal > 0, 'no WebGL context of the feature was recorded');
    assert.equal(after.glLive, 0, 'a WebGL context of the feature is not lost after the wake');
    assert.equal(after.sandboxes, 0, 'a screenshot-library iframe is left in the document');
    assert.equal(await pendingNow(page), 0, 'a frame callback is pending after the wake');
    assert.equal(await canvasCount(page), countBefore, 'canvas count differs from before the takeover');
    assert.equal(await overlayInfo(page), null, 'the overlay is still in the document');
    await closeChecked(context, page, 'pointer wake');
  }

  // ── Wake by clicking a link inside the square, mid-morph ──────────────────────────────────────────────────
  {
    let linkPage = null;
    for (const candidate of [ROUTE, '/explore']) {
      const { context, page } = await newPage(browser);
      await page.goto(BASE + candidate, { waitUntil: 'load' });
      await sleep(1500);
      const rect = await page.evaluate(() => {
        const s = Math.min(document.documentElement.clientWidth, document.documentElement.clientHeight);
        return {
          x: Math.round((document.documentElement.clientWidth - s) / 2),
          y: Math.round((document.documentElement.clientHeight - s) / 2),
          width: s,
          height: s,
        };
      });
      const link = await firstLink(page, rect);
      if (!link) {
        await context.close();
        continue;
      }
      linkPage = { candidate, link, context, page };
      break;
    }
    assert.ok(linkPage, 'no page of ROUTE or /explore has a link inside the square');
    const { candidate, link, context, page } = linkPage;
    log(`click      link ${link.href} on ${candidate}`);
    await waitAppear(page, APPEAR_BY_MS + 5000);
    await sleep(2000);
    assert.ok(await overlayInfo(page), 'the overlay is up mid-morph');
    const before = page.url();
    const restored = await wake(page, async () => {
      await page.mouse.click(link.x, link.y);
    });
    log(`wake       click to canvas removed ${restored.toFixed(0)} ms (limit ${RESTORE_LIMIT_MS} ms)`);
    assert.ok(restored <= RESTORE_LIMIT_MS, `restored in ${restored} ms`);
    await page.waitForFunction((u) => location.href !== u, before, { timeout: 8000 });
    log(`click      URL changed: ${before} -> ${page.url()}`);
    assert.notEqual(page.url(), before, 'the click did not reach the link');
    await closeChecked(context, page, 'click wake');
  }

  // ── Home: the 3D world opens on arrival ───────────────────────────────────────────────────────────────────
  {
    const { context, page } = await newPage(browser);
    const t0 = Date.now();
    await page.goto(BASE + '/', { waitUntil: 'load' });
    const open = await page
      .waitForFunction(() => document.documentElement.dataset.world === 'open', null, { timeout: 15_000 })
      .then(() => true)
      .catch(() => false);
    log(`home       data-world="open" reached: ${open}`);
    const square = await page.evaluate(() => {
      const s = Math.min(document.documentElement.clientWidth, document.documentElement.clientHeight);
      return {
        x: Math.round((document.documentElement.clientWidth - s) / 2),
        y: Math.round((document.documentElement.clientHeight - s) / 2),
        width: s,
        height: s,
      };
    });
    const left = 7500 - (Date.now() - t0);
    if (left > 0) await sleep(left);
    const beforeShot = await page.screenshot({ clip: square });
    save('home-1280-0-page.png', beforeShot);
    await waitAppear(page, APPEAR_BY_MS + 5000);
    const lag = await sinceAppeared(page);
    if (lag < 300) await sleep(300 - lag);
    const shot = await page.screenshot({ clip: square });
    save('home-1280-1-first.png', shot);
    const d = await meanDiff(beforeShot, shot);
    log(`home       overlay appeared; first frame differs from the page by ${d.toFixed(2)} / 255 (limit ${WORLD_DIFF})`);
    assert.ok(d <= WORLD_DIFF, `home first frame differs by ${d.toFixed(2)}`);
    const restored = await wake(page, () => page.mouse.move(7, 7));
    log(`home       mouse.move to canvas removed ${restored.toFixed(0)} ms`);
    assert.ok(restored <= RESTORE_LIMIT_MS, `home restored in ${restored} ms`);
    assert.equal(await overlayInfo(page), null);
    await closeChecked(context, page, 'home');
  }

  // ── /explore: the takeover happens there (it does not check which element is focused) ──────────────────────
  {
    // Exempt from the console-error assertion: the page's own hydration and signed-out requests log errors.
    const ignored = [];
    const { context, page } = await newPage(browser, { ignoredConsole: ignored });
    const t0 = Date.now();
    await page.goto(BASE + '/explore', { waitUntil: 'load' });
    const focus = await page.evaluate(() => ({
      tag: document.activeElement?.tagName,
      value: document.activeElement?.value ?? null,
    }));
    await waitAppear(page, APPEAR_BY_MS + 5000);
    const appearedAt = Date.now() - t0;
    log(`explore    takes over (active element ${focus.tag}, value ${JSON.stringify(focus.value)}, not asserted); overlay ${(appearedAt / 1000).toFixed(1)} s after load (limit ${(APPEAR_BY_MS / 1000).toFixed(1)} s)`);
    assert.ok(appearedAt <= APPEAR_BY_MS, `/explore overlay appeared at ${appearedAt} ms, limit ${APPEAR_BY_MS}`);
    assert.ok(await overlayInfo(page), '/explore: the overlay is in the document');
    log(`explore    console errors ignored for this case: ${ignored.length}${ignored.map((t) => `\n             ${t.slice(0, 160)}`).join('')}`);
    await wake(page, () => page.mouse.move(7, 7));
    await closeChecked(context, page, '/explore');
  }

  // ── Typing rule on ROUTE: an empty focused field does not block the takeover ───────────────────────────────
  {
    const { context, page } = await newPage(browser);
    await page.goto(BASE + ROUTE, { waitUntil: 'load' });
    const started = Date.now();
    await page.evaluate(() => {
      const input = document.createElement('input');
      input.type = 'search';
      input.id = '__idle_test_input';
      input.style.cssText = 'position:fixed;left:0;bottom:0;width:1px;height:1px;opacity:0';
      document.body.append(input);
      input.focus();
    });
    const limit = APPEAR_BY_MS + 2000;
    await waitAppear(page, limit);
    const state = await page.evaluate(() => ({
      isInput: document.activeElement?.id === '__idle_test_input',
      value: document.activeElement?.value ?? null,
    }));
    const took = Date.now() - started;
    log(`typing     empty focused field: overlay ${(took / 1000).toFixed(1)} s after focusing (limit ${(limit / 1000).toFixed(1)} s); active element is the input: ${state.isInput}, value ${JSON.stringify(state.value)}`);
    assert.ok(took <= limit, `empty focused field: overlay appeared ${took} ms after focusing, limit ${limit}`);
    assert.ok(state.isInput, 'empty focused field: document.activeElement is not the test input when the overlay appeared');
    assert.equal(state.value, '', 'empty focused field: the input value is not empty');
    assert.ok(await overlayInfo(page), 'empty focused field: the overlay is in the document');
    await wake(page, () => page.mouse.move(7, 7));
    await closeChecked(context, page, 'empty focused field');
  }

  // ── Typing rule on ROUTE: a field with text blocks the takeover ────────────────────────────────────────────
  {
    const { context, page } = await newPage(browser);
    await page.goto(BASE + ROUTE, { waitUntil: 'load' });
    await page.evaluate(() => {
      const input = document.createElement('input');
      input.type = 'search';
      input.id = '__idle_test_input';
      input.style.cssText = 'position:fixed;left:0;bottom:0;width:1px;height:1px;opacity:0';
      input.value = 'abc';
      document.body.append(input);
      input.focus();
    });
    await sleep(14_000);
    const appeared = await page.evaluate(() => window.__idle.appeared);
    const focused = await page.evaluate(() => document.activeElement?.id === '__idle_test_input');
    log(`typing     focused field with text: overlay ${appeared === null ? 'none in 14 s' : 'APPEARED'} (input still focused: ${focused})`);
    assert.ok(focused, 'focused field with text: the input lost focus, so the case proves nothing');
    assert.equal(appeared, null, 'focused field with text: the overlay appeared');
    assert.equal(await overlayInfo(page), null);
    await closeChecked(context, page, 'focused field with text');
  }

  // ── A key press during preparation keeps the overlay away, leaks nothing and does not disable later takeovers ──
  const interrupt = async (atMs, label) => {
    const { context, page } = await newPage(browser);
    const t0 = Date.now();
    await page.goto(BASE + ROUTE, { waitUntil: 'load' });
    const left = atMs - (Date.now() - t0);
    if (left > 0) await sleep(left);
    const captureDone = await page.evaluate(() => window.__idle.solvePostedAt !== null);
    await page.keyboard.press('Shift');
    const pressedAt = Date.now();
    await sleep(4000);
    const appeared = await page.evaluate(() => window.__idle.appeared);
    log(`key        overlay after a key press at ${(atMs / 1000).toFixed(1)} s (capture already done: ${captureDone}), watched 4 s: ${appeared === null ? 'none' : 'APPEARED'}`);
    assert.equal(appeared, null, `${label}: the overlay appeared after input during preparation`);
    assert.equal(await overlayInfo(page), null);
    assert.equal(await pendingNow(page), 0, `${label}: a frame is pending after the aborted preparation`);
    const sandboxes = await page.evaluate(() => document.querySelectorAll('iframe[id^="__SANDBOX__"]').length);
    assert.equal(sandboxes, 0, `${label}: a screenshot-library iframe was left by the interrupted preparation`);
    // No input from here: a takeover must still come.
    await waitAppear(page, Math.max(1000, APPEAR_BY_MS - (Date.now() - pressedAt)));
    log(`key        a takeover appeared ${((Date.now() - pressedAt) / 1000).toFixed(1)} s after the key press (limit ${(APPEAR_BY_MS / 1000).toFixed(1)} s)`);
    assert.ok(await overlayInfo(page), `${label}: no overlay after an interrupted preparation`);
    await closeChecked(context, page, label);
    return captureDone;
  };
  if (await interrupt(9000, 'key press at 9 s')) await interrupt(8300, 'key press at 8.3 s');

  // ── The capture sits where the page is: emptied inline boxes and margins that collapsed out of a box ────────
  {
    const { context, page } = await newPage(browser);
    await context.addInitScript(holdFirstFrame);
    await page.goto(BASE + ROUTE, { waitUntil: 'load' });
    await hydrated(page);
    await page.evaluate(alignmentFixture);
    // The button and the margin blocks now lie above the square, so they are cloned without their children.
    await page.evaluate(() => window.scrollTo(0, 420));
    await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
    const sq = await squareOf(page);
    const before = await page.screenshot({ clip: sq });
    await showHeld(page);
    await sleep(200);
    const held = await page.screenshot({ clip: sq });
    save('aligned-page.png', before);
    save('aligned-capture.png', held);
    const off = await bestOffset(before, held, 4, 40);
    const marks = await page.evaluate(() => document.querySelectorAll('[data-mjify-pin], [data-mjify-cap]').length);
    log(`aligned    scrolled fixture: best offset ${off.dx}, ${off.dy} px (difference ${off.diff.toFixed(2)} / 255; at no offset ${off.atZero.toFixed(2)}, limit ${ALIGNED_DIFF}); marks left on the page: ${marks}`);
    assert.deepEqual([off.dx, off.dy], [0, 0], `the capture is offset from the page by ${off.dx}, ${off.dy} px`);
    assert.ok(off.atZero <= ALIGNED_DIFF, `the held first frame differs from the page by ${off.atZero.toFixed(2)} / 255`);
    assert.equal(marks, 0, 'the capture left data-mjify attributes on the page');
    await closeChecked(context, page, 'aligned');
  }

  // ── A picture from another origin is drawn from the site's image proxy ─────────────────────────────────────
  {
    const { context, page } = await newPage(browser);
    await context.addInitScript(holdFirstFrame);
    const flat = (r, g, b) =>
      sharp({ create: { width: 64, height: 64, channels: 3, background: { r, g, b } } }).png().toBuffer();
    // Two flat colors, so the picture the page shows and the one the proxy answers with can be told apart.
    const [red, blue] = await Promise.all([flat(220, 30, 30), flat(30, 60, 220)]);
    const proxied = [];
    await context.route('https://images.example.test/**', (r) => r.fulfill({ contentType: 'image/png', body: red }));
    await context.route('**/api/image-proxy?**', (r) => {
      proxied.push(new URL(r.request().url()));
      return r.fulfill({ contentType: 'image/png', body: blue });
    });
    await page.goto(BASE + ROUTE, { waitUntil: 'load' });
    await hydrated(page);
    await page.evaluate(() => {
      const img = document.createElement('img');
      img.id = '__idle_test_img';
      img.src = 'https://images.example.test/photo.png';
      img.style.cssText = 'display:block;width:300px;height:200px';
      (document.querySelector('main') ?? document.body).prepend(img);
    });
    await page.waitForFunction(
      () => {
        const img = document.getElementById('__idle_test_img');
        return img.complete && img.naturalWidth > 0;
      },
      null,
      { timeout: 10_000 },
    );
    await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
    const center = await page.evaluate(() => {
      const r = document.getElementById('__idle_test_img').getBoundingClientRect();
      return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) };
    });
    const pixelAt = async () => {
      const shot = await page.screenshot({ clip: { x: center.x, y: center.y, width: 1, height: 1 } });
      return [...(await sharp(shot).removeAlpha().raw().toBuffer())];
    };
    const onPage = await pixelAt();
    await showHeld(page);
    await sleep(200);
    const inCapture = await pixelAt();
    const asked = proxied.map((u) => `${u.searchParams.get('url')} w=${u.searchParams.get('w')} f=${u.searchParams.get('f')}`);
    log(`images     cross-origin picture: page shows rgb(${onPage}), the capture rgb(${inCapture}); proxy asked for ${asked.join(' | ') || 'nothing'}`);
    assert.ok(onPage[0] > 180 && onPage[2] < 80, `the page does not show the test picture (rgb ${onPage})`);
    assert.ok(inCapture[2] > 180 && inCapture[0] < 80, `the capture did not draw the proxied picture (rgb ${inCapture})`);
    assert.deepEqual(asked, ['https://images.example.test/photo.png w=64 f=webp']);
    await closeChecked(context, page, 'images');
  }

  // ── A sticky layer under the page's content is drawn under it ──────────────────────────────────────────────
  // Again with the page taking no pointer events, as it does under an open dialog: a hit test lists none of it.
  for (const inert of [false, true]) {
    const { context, page } = await newPage(browser);
    await context.addInitScript(holdFirstFrame);
    await page.goto(BASE + ROUTE, { waitUntil: 'load' });
    await hydrated(page);
    await page.evaluate((inert) => {
      const box = document.createElement('div');
      box.id = '__idle_under_fixture';
      box.style.position = 'relative';
      if (inert) box.style.pointerEvents = 'none';
      box.innerHTML = `
        <div style="position:sticky;top:0;z-index:0;height:300px;margin-bottom:-300px;background:rgb(200,0,200)"></div>
        <div style="position:relative;z-index:1;height:120px"></div>
        <div style="position:relative;z-index:1;height:900px;background:rgb(0,150,60)"></div>`;
      (document.querySelector('main') ?? document.body).prepend(box);
    }, inert);
    // The fixture's top edge sits 2 px above the window, so the stage is stuck there and the band covers its lower part.
    await page.evaluate(() => {
      const top = document.getElementById('__idle_under_fixture').getBoundingClientRect().top;
      window.scrollTo(0, window.scrollY + top + 2);
    });
    await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
    const sq = await squareOf(page);
    const x = sq.x + Math.round(sq.width / 2);
    const bandY = 200;
    const windowY = 90;
    const pixelAt = async (y) => {
      const shot = await page.screenshot({ clip: { x, y, width: 1, height: 1 } });
      return [...(await sharp(shot).removeAlpha().raw().toBuffer())];
    };
    const onPage = { band: await pixelAt(bandY), window: await pixelAt(windowY) };
    await showHeld(page);
    await sleep(200);
    const inCapture = { band: await pixelAt(bandY), window: await pixelAt(windowY) };
    log(
      `under      ${inert ? 'no pointer events, ' : ''}band: page rgb(${onPage.band}), capture rgb(${inCapture.band}); window: page rgb(${onPage.window}), capture rgb(${inCapture.window})`,
    );
    assert.ok(
      onPage.band[1] > 120 && onPage.band[0] < 40,
      `the page does not show the band over the layer (rgb ${onPage.band})`,
    );
    assert.ok(
      onPage.window[0] > 160 && onPage.window[1] < 40,
      `the page does not show the layer in its window (rgb ${onPage.window})`,
    );
    for (const key of ['band', 'window']) {
      const off = Math.max(...inCapture[key].map((c, i) => Math.abs(c - onPage[key][i])));
      assert.ok(off <= 12, `the capture's ${key} point is rgb(${inCapture[key]}), the page's rgb(${onPage[key]})`);
    }
    await closeChecked(context, page, 'under');
  }

  // ── What a clone does not carry over by itself: a drop capital, a first line, a slider's thumb, a shared gradient,
  //    an exact row ────────────────────────────────────────────────────────────────────────────────────────────
  {
    const { context, page } = await newPage(browser);
    await context.addInitScript(holdFirstFrame);
    await page.goto(BASE + ROUTE, { waitUntil: 'load' });
    await hydrated(page);
    await page.evaluate(() => {
      const box = document.createElement('div');
      box.id = '__idle_clone_fixture';
      // The gradient is defined in the page and used inside a fixed layer, which is cloned on its own. The row's
      // width is the sum of its parts on the layout grid (39007/64 px), which the browser reports as 609.484px.
      box.innerHTML = `
        <style>
          #__idle_cap::first-letter { float: left; font-size: 80px; line-height: 80px; padding: 0 24px;
            color: rgb(220, 40, 40); background: rgb(220, 40, 40); }
          #__idle_line::first-line { color: rgb(0, 90, 200); background: rgb(0, 90, 200); }
          #__idle_range::-webkit-slider-thumb { appearance: none; width: 40px; height: 40px; border: 0;
            background: var(--idle-thumb); }
        </style>
        <svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>
          <linearGradient id="__idle_grad"><stop offset="0" stop-color="rgb(0,160,255)"/>
            <stop offset="1" stop-color="rgb(0,160,255)"/></linearGradient></defs></svg>
        <p id="__idle_cap" style="margin:0 auto;width:320px;height:120px">Wide open spaces follow the first letter.</p>
        <p id="__idle_line" style="margin:0 auto;width:320px;height:40px;font:20px/24px sans-serif">MMMMMMMM MMMM</p>
        <input id="__idle_range" type="range" min="0" max="100" value="50"
          style="display:block;margin:0 auto;width:320px;height:40px;appearance:none;background:transparent;--idle-thumb:rgb(0,150,60)">
        <div style="text-align:center;height:60px"><div id="__idle_row"
          style="display:inline-flex;flex-wrap:wrap;gap:18px;background:rgb(0,0,0)">
          <div style="width:274.140625px;height:40px;background:rgb(0,150,60)"></div>
          <div id="__idle_row_end" style="width:317.34375px;height:40px;background:rgb(200,0,200)"></div>
        </div></div>
        <div id="__idle_layer" style="position:fixed;left:calc(50% - 60px);top:420px;width:120px;height:120px;z-index:5">
          <svg width="120" height="120"><rect width="120" height="120" fill="url(#__idle_grad)"/></svg></div>`;
      (document.querySelector('main') ?? document.body).prepend(box);
    });
    await page.evaluate(() => {
      const top = document.getElementById('__idle_clone_fixture').getBoundingClientRect().top;
      window.scrollTo(0, window.scrollY + top - 100);
    });
    await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
    const sq = await squareOf(page);
    const points = await page.evaluate(() => {
      const at = (id, dx, dy) => {
        const r = document.getElementById(id).getBoundingClientRect();
        return { x: Math.round(r.left + (dx < 0 ? r.width + dx : dx)), y: Math.round(r.top + dy) };
      };
      return {
        capital: at('__idle_cap', 10, 40),
        line: at('__idle_line', 10, 12),
        thumb: at('__idle_range', 160, 20),
        gradient: at('__idle_layer', 60, 60),
        rowEnd: at('__idle_row_end', -20, 20),
        rowWidth: getComputedStyle(document.getElementById('__idle_row')).width,
      };
    });
    assert.equal(points.rowWidth, '609.484px', `the fixture's row is ${points.rowWidth} wide`);
    const pixelAt = async ({ x, y }) => {
      const shot = await page.screenshot({ clip: { x, y, width: 1, height: 1 } });
      return [...(await sharp(shot).removeAlpha().raw().toBuffer())];
    };
    const want = { capital: [220, 40, 40], line: [0, 90, 200], thumb: [0, 150, 60], gradient: [0, 160, 255], rowEnd: [200, 0, 200] };
    const onPage = {};
    for (const key of Object.keys(want)) {
      const point = points[key];
      assert.ok(
        point.x > sq.x && point.x < sq.x + sq.width && point.y > sq.y && point.y < sq.y + sq.height,
        `the fixture's ${key} point (${point.x}, ${point.y}) is outside the square`,
      );
      onPage[key] = await pixelAt(point);
    }
    await showHeld(page);
    await sleep(200);
    const inCapture = {};
    for (const key of Object.keys(want)) inCapture[key] = await pixelAt(points[key]);
    log(
      `clone      ${Object.keys(want)
        .map((key) => `${key}: page rgb(${onPage[key]}), capture rgb(${inCapture[key]})`)
        .join('; ')}`,
    );
    for (const key of Object.keys(want)) {
      const off = (rgb) => Math.max(...rgb.map((c, i) => Math.abs(c - want[key][i])));
      assert.ok(off(onPage[key]) <= 12, `the page does not show the fixture's ${key} (rgb ${onPage[key]})`);
      assert.ok(
        off(inCapture[key]) <= 12,
        `the capture's ${key} point is rgb(${inCapture[key]}), the page's rgb(${onPage[key]})`,
      );
    }
    await closeChecked(context, page, 'clone');
  }

  // ── What the page's layout and paint do that a copied style does not say ─────────────────────────────────────
  {
    // A taller window than the other cases: the fixture's samples span about 840 px and all must be in the square.
    const { context, page } = await newPage(browser, { viewport: { width: 1280, height: 1000 } });
    await context.addInitScript(holdFirstFrame);
    await page.goto(BASE + ROUTE, { waitUntil: 'load' });
    await hydrated(page);
    await page.evaluate(async () => {
      // The texture is an inline SVG image whose rect is drawn through a filter of that image: yellow with the
      // filter, nothing without it. The plane is hung from its top edge and tilted over the reader's head, so its
      // lower rows pass behind the eye (0.866 * 1200 px toward a viewer 400 px away); it is filled from a pattern
      // defined in the page. The film is a muted, looping video without controls, playing.
      const texture = encodeURIComponent(
        `<svg xmlns='http://www.w3.org/2000/svg' width='60' height='60'><filter id='f'><feFlood flood-color='rgb(250,200,0)'/></filter><rect width='60' height='60' filter='url(#f)'/></svg>`,
      );
      const box = document.createElement('div');
      box.id = '__idle_carry_fixture';
      box.innerHTML = `
        <svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>
          <pattern id="__idle_tile" width="40" height="40" patternUnits="userSpaceOnUse">
            <rect width="40" height="40" fill="rgb(200,0,200)"/></pattern></defs></svg>
        <table style="width:100px;height:60px"><tbody><tr><td></td></tr></tbody></table>
        <div style="height:110px"></div>
        <div style="display:flex"><div id="__idle_flex_auto"
          style="width:200px;height:40px;margin-inline:auto;background:rgb(0,150,60)"></div></div>
        <div id="__idle_block_auto" style="width:200px;height:40px;margin:0 auto;background:rgb(0,160,255)"></div>
        <div id="__idle_texture" style="height:60px;background:url(&quot;data:image/svg+xml,${texture}&quot;)"></div>
        <div id="__idle_vault" style="position:relative;height:200px;overflow:hidden;perspective:400px;perspective-origin:50% 0">
          <div style="position:absolute;inset:0 0 auto;height:1200px;transform-origin:50% 0;transform:rotateX(60deg)">
            <svg width="100%" height="100%" style="display:block"><rect width="100%" height="100%" fill="url(#__idle_tile)"/></svg>
          </div></div>
        <div><div><div style="height:10px;margin-bottom:40px;background:rgb(90,90,90)"></div></div>
          <div id="__idle_moved" style="width:200px;height:30px;background:rgb(255,90,0);transform:translate3d(24px,0,0)"></div></div>
        <table style="border-collapse:collapse;width:300px"><caption style="caption-side:bottom;height:30px">A caption</caption>
          <tbody><tr><td style="height:20px;background:rgb(120,0,0)"></td></tr>
          <tr><td style="height:20px;background:rgb(160,0,0)"></td></tr></tbody></table>
        <table style="display:block;width:300px;height:30px;border-collapse:collapse"><tbody><tr><td style="height:10px;padding:0"></td></tr></tbody></table>
        <div id="__idle_after_table" style="width:300px;height:16px;background:rgb(0,90,200)"></div>
        <div style="display:flex;gap:20px">
          <div style="width:120px;height:60px;perspective:600px"><div style="position:relative;height:100%;transform-style:preserve-3d">
            <div id="__idle_flip" style="position:absolute;inset:0;background:rgb(0,170,170);backface-visibility:hidden"></div>
            <div style="position:absolute;inset:0;background:rgb(170,0,170);backface-visibility:hidden;transform:rotateY(180deg)"></div></div></div>
          <div style="width:120px;height:60px;perspective:600px"><div style="position:relative;height:100%;transform-style:preserve-3d">
            <div id="__idle_flip_rotate" style="position:absolute;inset:0;background:rgb(0,170,170);backface-visibility:hidden"></div>
            <div style="position:absolute;inset:0;background:rgb(170,0,170);backface-visibility:hidden;rotate:y 180deg"></div></div></div></div>
        <div style="position:relative;height:40px"><div style="position:absolute;top:-3000px;left:0;width:120px;height:40px"><div><div><div><div><div>
          <div id="__idle_reach" style="width:120px;height:40px;background:rgb(120,120,0);transform:translateY(3000px)"></div></div></div></div></div></div></div></div>
        <div style="display:flex;align-items:baseline;height:60px;background:rgb(40,40,40)">
          <div style="width:60px"><div style="height:50px;background:rgb(170,0,170);backface-visibility:hidden;transform:rotateY(180deg)">x</div></div>
          <div id="__idle_level" style="width:60px;height:20px;background:rgb(0,200,160)"></div></div>
        <div style="display:flex;gap:20px">
          <div style="position:relative;width:120px;height:40px"><div style="position:absolute;inset:0;background:rgb(200,30,30)"></div>
            <canvas id="__idle_over" width="120" height="40" style="position:absolute;inset:0;width:100%;height:100%"></canvas></div>
          <div style="position:relative;width:120px;height:40px"><div style="position:absolute;inset:0;box-sizing:border-box;border:20px solid rgb(200,30,30)"></div>
            <canvas id="__idle_over_border" width="120" height="40" style="position:absolute;inset:0;width:100%;height:100%"></canvas></div>
          <div style="position:relative;width:120px;height:40px;overflow:hidden;font:60px/40px monospace;color:rgb(200,30,30)">&#9608;&#9608;&#9608;&#9608;&#9608;&#9608;<canvas
            id="__idle_over_text" width="120" height="40" style="position:absolute;inset:0;width:100%;height:100%"></canvas></div>
          <div style="position:relative;isolation:isolate;width:120px;height:40px"><div style="position:absolute;inset:0;z-index:-2;background:rgb(200,30,30)"></div>
            <canvas id="__idle_over_low" width="120" height="40" style="position:absolute;inset:0;z-index:-1;width:100%;height:100%"></canvas></div></div>
        <canvas id="__idle_sky" width="8" height="8" style="position:fixed;inset:0;width:100%;height:100%;z-index:-1"></canvas>
        <div id="__idle_badge" style="position:fixed;top:300px;right:160px;width:60px;height:40px;background:rgb(60,60,200);box-shadow:0 0 0 16px rgb(200,120,0)">
          <div id="__idle_badge_pin" style="position:absolute;right:0;bottom:0;width:20px;height:14px;background:rgb(0,220,220)"></div></div>
        <div id="__idle_column" style="position:relative;height:60px;background:rgb(240,240,200)">
          <canvas id="__idle_plate" width="20" height="20" style="position:absolute;top:0;right:0;width:20px;height:20px"></canvas></div>`;
      (document.querySelector('main') ?? document.body).prepend(box);
      // The first table is above the window, so the capture empties it and only its set height holds its place.
      // The moved block follows a margin that collapsed out of its neighbour's box. The second table's computed
      // height counts its caption. The card's back is turned away and hidden on the page. The box in the spacer is
      // drawn 3000 px below it, six boxes down. The turned-away box with the x sets the baseline its neighbour is
      // aligned to. The third table is laid out as a block, where a set height is the box's own. The second card's
      // back is turned with the rotate property. The four canvases over something red (a background, a border, a
      // line of text, a box placed lower still) and the sky behind the page are painted here. The badge is a fixed
      // layer that draws a ring outside its own box and places a box of its own in its corner.
      const green = 'rgb(30,200,30)';
      const painted = [['__idle_over', green], ['__idle_over_border', green], ['__idle_over_text', green],
        ['__idle_over_low', green], ['__idle_sky', 'rgb(0,0,120)'], ['__idle_plate', 'rgb(0,0,0)']];
      for (const [id, colour] of painted) {
        const canvas = document.getElementById(id);
        const paint = canvas.getContext('2d');
        paint.fillStyle = colour;
        paint.fillRect(0, 0, canvas.width, canvas.height);
      }
      const film = document.createElement('video');
      film.muted = true;
      film.loop = true;
      film.style.cssText = 'position:absolute;width:2px;height:2px;opacity:0';
      // The film is recorded here from a canvas, so the test needs no video file and no codec beyond WebM. It is a
      // file and not the stream itself: the capture's library reloads a video to redraw it, and a stream cannot be.
      const source = document.createElement('canvas');
      source.width = source.height = 16;
      const pen = source.getContext('2d');
      const recorder = new MediaRecorder(source.captureStream(30), { mimeType: 'video/webm' });
      const chunks = [];
      recorder.ondataavailable = (e) => chunks.push(e.data);
      const recorded = new Promise((resolve) => (recorder.onstop = resolve));
      recorder.start();
      const started = performance.now();
      await new Promise((resolve) => {
        const draw = () => {
          const t = performance.now() - started;
          pen.fillStyle = `rgb(${Math.round(t / 4) % 255},0,0)`;
          pen.fillRect(0, 0, 16, 16);
          if (t < 600) requestAnimationFrame(draw);
          else resolve();
        };
        draw();
      });
      recorder.stop();
      await recorded;
      film.src = URL.createObjectURL(new Blob(chunks, { type: 'video/webm' }));
      box.append(film);
      await film.play();
      window.__film = film;
    });
    await page.evaluate(() => {
      const top = document.getElementById('__idle_carry_fixture').getBoundingClientRect().top;
      // The fixture's first 60 px (the table) are above the window; its samples start 100 px down.
      window.scrollTo(0, window.scrollY + top + 70);
    });
    await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
    assert.equal(
      await page.evaluate(() => !window.__film.paused && !window.__film.ended),
      true,
      "the fixture's film is not playing, so it did not test the backdrop rule",
    );
    const sq = await squareOf(page);
    const points = await page.evaluate(() => {
      const mid = (id) => {
        const r = document.getElementById(id).getBoundingClientRect();
        return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) };
      };
      return {
        flexAuto: mid('__idle_flex_auto'),
        blockAuto: mid('__idle_block_auto'),
        texture: mid('__idle_texture'),
        plane: mid('__idle_vault'),
        moved: mid('__idle_moved'),
        afterTable: mid('__idle_after_table'),
        flip: mid('__idle_flip'),
        flipRotate: mid('__idle_flip_rotate'),
        reach: mid('__idle_reach'),
        level: mid('__idle_level'),
        over: mid('__idle_over'),
        overBorder: mid('__idle_over_border'),
        overText: mid('__idle_over_text'),
        overLow: mid('__idle_over_low'),
        column: mid('__idle_column'),
        badgePin: mid('__idle_badge_pin'),
        badgeRing: ((r) => ({ x: Math.round(r.left - 8), y: Math.round(r.top + r.height / 2) }))(
          document.getElementById('__idle_badge').getBoundingClientRect(),
        ),
      };
    });
    const pixelAt = async ({ x, y }) => {
      const shot = await page.screenshot({ clip: { x, y, width: 1, height: 1 } });
      return [...(await sharp(shot).removeAlpha().raw().toBuffer())];
    };
    const want = {
      flexAuto: [0, 150, 60],
      blockAuto: [0, 160, 255],
      texture: [250, 200, 0],
      plane: [200, 0, 200],
      moved: [255, 90, 0],
      afterTable: [0, 90, 200],
      flip: [0, 170, 170],
      flipRotate: [0, 170, 170],
      reach: [120, 120, 0],
      level: [0, 200, 160],
      over: [30, 200, 30],
      overBorder: [30, 200, 30],
      overText: [30, 200, 30],
      overLow: [30, 200, 30],
      column: [240, 240, 200],
      badgePin: [0, 220, 220],
      badgeRing: [200, 120, 0],
    };
    const onPage = {};
    for (const key of Object.keys(want)) {
      const point = points[key];
      assert.ok(
        point.x > sq.x && point.x < sq.x + sq.width && point.y > sq.y && point.y < sq.y + sq.height,
        `the fixture's ${key} point (${point.x}, ${point.y}) is outside the square`,
      );
      onPage[key] = await pixelAt(point);
    }
    await showHeld(page);
    await sleep(200);
    const inCapture = {};
    for (const key of Object.keys(want)) inCapture[key] = await pixelAt(points[key]);
    const marks = await page.evaluate(
      () => document.querySelectorAll('[data-mjify-auto], [data-mjify-plane], [data-mjify-pin], [data-mjify-cap]').length,
    );
    log(
      `carried    ${Object.keys(want)
        .map((key) => `${key}: page rgb(${onPage[key]}), capture rgb(${inCapture[key]})`)
        .join('; ')}; marks left on the page ${marks}`,
    );
    for (const key of Object.keys(want)) {
      const off = (rgb) => Math.max(...rgb.map((c, i) => Math.abs(c - want[key][i])));
      assert.ok(off(onPage[key]) <= 12, `the page does not show the fixture's ${key} (rgb ${onPage[key]})`);
      assert.ok(
        off(inCapture[key]) <= 12,
        `the capture's ${key} point is rgb(${inCapture[key]}), the page's rgb(${onPage[key]})`,
      );
    }
    assert.equal(marks, 0, 'the capture left data-mjify attributes on the page');
    await closeChecked(context, page, 'carried');
  }

  // ── A capture is drawn again once its embedded fonts apply ──────────────────────────────────────────────────
  {
    const { context, page } = await newPage(browser);
    await context.addInitScript(holdFirstFrame);
    await page.goto(BASE + '/roadmap', { waitUntil: 'load' });
    await hydrated(page);
    await page.evaluate(() => window.scrollTo(0, 1500));
    await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
    const scrolled = await page.evaluate(() => window.scrollY);
    const sq = await squareOf(page);
    const before = await page.screenshot({ clip: sq });
    await showHeld(page);
    await sleep(200);
    const held = await page.screenshot({ clip: sq });
    save('fonts-page.png', before);
    save('fonts-capture.png', held);
    const diff = await meanDiff(before, held);
    log(
      `fonts      /roadmap scrolled ${scrolled} px: the held first frame differs from the page by ${diff.toFixed(2)} / 255 (limit ${FONTS_DIFF})`,
    );
    assert.equal(scrolled, 1500, `/roadmap scrolls to ${scrolled} px, not 1500`);
    assert.ok(diff <= FONTS_DIFF, `the held first frame differs from the page by ${diff.toFixed(2)} / 255`);
    await closeChecked(context, page, 'fonts');
  }

  // ── A screen with two device pixels to the CSS pixel ─────────────────────────────────────────────────────────
  {
    // deviceScaleFactor alone magnifies a page that is still laid out at one device pixel to the CSS pixel. The
    // browser's own flag lays the page out in device pixels, as a phone or a dense laptop screen does: a hairline
    // is half a CSS pixel thick, and tracks and lines end between two CSS pixels.
    const dense = await chromium.launch({
      executablePath: process.env.CHROMIUM_PATH || undefined,
      args: [...LAUNCH_ARGS, '--force-device-scale-factor=2'],
    });
    const phone = { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2 };
    try {
      for (const route of ['/rmh-cars', '/homes']) {
        const { context, page } = await newPage(dense, phone);
        await context.addInitScript(holdFirstFrame);
        await page.goto(BASE + route, { waitUntil: 'load' });
        const hairline = await page.evaluate(() => {
          const probe = document.createElement('div');
          probe.style.cssText = 'position:fixed;left:-99px;top:0;width:9px;height:0;border-top:0.5px solid';
          document.body.append(probe);
          const height = probe.getBoundingClientRect().height;
          probe.remove();
          return height;
        });
        assert.equal(hairline, 0.5, `dense: a half-pixel border is laid out ${hairline} px thick, so the page is not laid out in device pixels`);
        await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
        const sq = await squareOf(page);
        const before = await page.screenshot({ clip: sq });
        await showHeld(page);
        await sleep(200);
        const held = await page.screenshot({ clip: sq });
        const tag = route.slice(1).replace(/\W/g, '-');
        save(`dense-${tag}-page.png`, before);
        save(`dense-${tag}-capture.png`, held);
        const diff = await meanDiff(before, held);
        log(`dense      ${route} at two device pixels to the CSS pixel: the held first frame differs from the page by ${diff.toFixed(2)} / 255 (limit ${DENSE_DIFF})`);
        assert.ok(diff <= DENSE_DIFF, `dense: the held first frame on ${route} differs from the page by ${diff.toFixed(2)} / 255`);
        await closeChecked(context, page, `dense ${route}`);
      }

      const { context, page } = await newPage(dense, phone);
      await context.addInitScript(holdFirstFrame);
      await page.goto(BASE + ROUTE, { waitUntil: 'load' });
      await hydrated(page);
      await page.evaluate(() => {
        const host = document.querySelector('main') ?? document.body;
        const box = document.createElement('div');
        box.id = '__idle_dense_fixture';
        box.style.cssText = 'position:relative;background:#fff';
        box.innerHTML = `<div id="__idle_dense_top" style="height:360px"></div>
          <div id="__idle_dense_a" style="height:40px;background:rgb(255,90,0)"></div>
          <div id="__idle_dense_b" style="height:40px;background:rgb(0,90,200)"></div>
          <style>#__idle_dense_file::file-selector-button{width:150px;height:60px;margin:0;border:0;padding:0;background:rgb(120,0,160);color:rgb(120,0,160)}</style>
          <input id="__idle_dense_file" type="file" style="display:block;width:300px;height:60px;padding:0;border:0;font:16px sans-serif">
          <div style="height:900px;background:rgb(0,150,60)"></div>
          <div id="__idle_dense_bar" style="position:sticky;bottom:0;height:56px;background:rgb(200,0,200)"></div>
          <div id="__idle_dense_banner" style="position:fixed;left:0;right:0;bottom:0;z-index:9999;height:56px;background:rgb(250,200,0)"></div>`;
        host.prepend(box);
        // The fixture starts at least 170 px down the page, so that scrolled 130 px past its top the page is
        // scrolled at least 300 px: a box kept to the bottom of the capture's own picture would then be drawn that
        // far above the window's bottom, inside the square.
        const top = () => document.getElementById('__idle_dense_top').getBoundingClientRect().top + window.scrollY;
        if (top() < 170) box.style.paddingTop = `${170 - top()}px`;
        window.scrollTo(0, top() + 130);
      });
      await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
      const sq = await squareOf(page);
      const points = await page.evaluate(() => {
        const mid = (id) => {
          const r = document.getElementById(id).getBoundingClientRect();
          return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) };
        };
        const bar = document.getElementById('__idle_dense_bar').getBoundingClientRect();
        return {
          barTop: bar.top,
          bannerTop: document.getElementById('__idle_dense_banner').getBoundingClientRect().top,
          windowHeight: document.documentElement.clientHeight,
          bandA: mid('__idle_dense_a'),
          bandB: mid('__idle_dense_b'),
          // The middle of the file field's button, which the page paints in one colour.
          fileButton: ((r) => ({ x: Math.round(r.left + 75), y: Math.round(r.top + 30) }))(
            document.getElementById('__idle_dense_file').getBoundingClientRect(),
          ),
          // Where the bar and the banner would be drawn if they kept to the bottom of a picture as tall as the
          // window, laid over the page from its top.
          ghost: { x: Math.round(bar.left + bar.width / 2), y: Math.round(bar.top + bar.height / 2 - window.scrollY) },
        };
      });
      for (const [name, at] of [['bar', points.barTop], ['banner', points.bannerTop]]) {
        assert.ok(
          at >= sq.y + sq.height && Math.abs(at + 56 - points.windowHeight) < 1,
          `dense: the fixture's ${name} is at ${at} px, not at the window's bottom below the square`,
        );
      }
      // A 1 x 1 CSS pixel clip is 2 x 2 device pixels here; the first is read.
      const pixelAt = async ({ x, y }) => {
        const shot = await page.screenshot({ clip: { x, y, width: 1, height: 1 } });
        return [...(await sharp(shot).removeAlpha().raw().toBuffer())].slice(0, 3);
      };
      const want = { bandA: [255, 90, 0], bandB: [0, 90, 200], fileButton: [120, 0, 160], ghost: [0, 150, 60] };
      const onPage = {};
      for (const key of Object.keys(want)) {
        const point = points[key];
        assert.ok(
          point.x > sq.x && point.x < sq.x + sq.width && point.y > sq.y && point.y < sq.y + sq.height,
          `dense: the fixture's ${key} point (${point.x}, ${point.y}) is outside the square`,
        );
        onPage[key] = await pixelAt(point);
      }
      save('dense-fixture-page.png', await page.screenshot({ clip: sq }));
      await showHeld(page);
      await sleep(200);
      save('dense-fixture-capture.png', await page.screenshot({ clip: sq }));
      const inCapture = {};
      for (const key of Object.keys(want)) inCapture[key] = await pixelAt(points[key]);
      const marks = await page.evaluate(
        () => document.querySelectorAll('[data-mjify-cap], [data-mjify-pin], [data-mjify-render], [data-mjify-lead], [data-mjify-part]').length,
      );
      log(
        `dense      ${Object.keys(want)
          .map((key) => `${key}: page rgb(${onPage[key]}), capture rgb(${inCapture[key]})`)
          .join('; ')}; marks left on the page ${marks}`,
      );
      for (const key of Object.keys(want)) {
        const off = (rgb) => Math.max(...rgb.map((c, i) => Math.abs(c - want[key][i])));
        assert.ok(off(onPage[key]) <= 12, `dense: the page does not show the fixture's ${key} (rgb ${onPage[key]})`);
        assert.ok(
          off(inCapture[key]) <= 12,
          `dense: the capture's ${key} point is rgb(${inCapture[key]}), the page's rgb(${onPage[key]})`,
        );
      }
      assert.equal(marks, 0, 'dense: the capture left data-mjify attributes on the page');
      await closeChecked(context, page, 'dense fixture');
    } finally {
      await dense.close();
    }
  }

  // ── A phone screen with three device pixels to the CSS pixel ────────────────────────────────────────────────
  {
    // Three to the CSS pixel is where a length the page reports to six digits no longer comes back whole: a border
    // of four device pixels reads 1.33333px, and three times that is cut down to three.
    const dense = await chromium.launch({
      executablePath: process.env.CHROMIUM_PATH || undefined,
      args: [...LAUNCH_ARGS, '--force-device-scale-factor=3'],
    });
    const phone = { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3 };
    try {
      for (const [route, limit] of Object.entries(PHONE_DIFF)) {
        const scroll = PHONE_SCROLL[route] ?? 2900;
        const { context, page } = await newPage(dense, phone);
        await context.addInitScript(holdFirstFrame);
        await page.goto(BASE + route, { waitUntil: 'load' });
        await hydrated(page);
        await page.evaluate((y) => window.scrollTo({ top: y, behavior: 'instant' }), scroll);
        await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
        const scrolled = await page.evaluate(() => window.scrollY);
        const sq = await squareOf(page);
        const before = await page.screenshot({ clip: sq });
        await showHeld(page);
        await sleep(200);
        const held = await page.screenshot({ clip: sq });
        const tag = route.slice(1).replace(/\W/g, '-');
        save(`phone-${tag}-page.png`, before);
        save(`phone-${tag}-capture.png`, held);
        const diff = await meanDiff(before, held);
        log(`phone      ${route} scrolled ${scrolled} px at three device pixels to the CSS pixel: the held first frame differs from the page by ${diff.toFixed(2)} / 255 (limit ${limit})`);
        assert.equal(scrolled, scroll, `phone: ${route} scrolls to ${scrolled} px, not ${scroll}`);
        assert.ok(diff <= limit, `phone: the held first frame on ${route} differs from the page by ${diff.toFixed(2)} / 255`);
        await closeChecked(context, page, `phone ${route}`);
      }

      {
        // The second capture of a page load names fonts the first did not: the names of the authors, further down.
        const { context, page } = await newPage(dense, phone);
        await context.addInitScript(holdFirstFrame, 1);
        await page.goto(BASE + PHONE_SECOND.route, { waitUntil: 'load' });
        await hydrated(page);
        await waitAppear(page, APPEAR_BY_MS);
        await wake(page, () => page.mouse.move(3, 3));
        await page.evaluate((y) => window.scrollTo({ top: y, behavior: 'instant' }), PHONE_SECOND.scroll);
        await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
        const scrolled = await page.evaluate(() => window.scrollY);
        const sq = await squareOf(page);
        const before = await page.screenshot({ clip: sq });
        await showHeld(page);
        await sleep(200);
        const held = await page.screenshot({ clip: sq });
        save('phone-second-page.png', before);
        save('phone-second-capture.png', held);
        const diff = await meanDiff(before, held);
        log(`phone      ${PHONE_SECOND.route}: the held first frame of a second takeover, ${scrolled} px down from the first, differs from the page by ${diff.toFixed(2)} / 255 (limit ${PHONE_SECOND.diff})`);
        assert.equal(scrolled, PHONE_SECOND.scroll, `phone: ${PHONE_SECOND.route} scrolls to ${scrolled} px, not ${PHONE_SECOND.scroll}`);
        assert.ok(diff <= PHONE_SECOND.diff, `phone: the held first frame of a second takeover on ${PHONE_SECOND.route} differs from the page by ${diff.toFixed(2)} / 255`);
        await closeChecked(context, page, `phone ${PHONE_SECOND.route}`);
      }

      const { context, page } = await newPage(dense, phone);
      await context.addInitScript(holdFirstFrame);
      const tile = '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="rgb(200,60,0)"/></svg>';
      await context.route('**/__idle_tile.svg', (r) => r.fulfill({ contentType: 'image/svg+xml', body: tile }));
      await page.goto(BASE + ROUTE, { waitUntil: 'load' });
      await hydrated(page);
      await page.evaluate(() => {
        const host = document.querySelector('main') ?? document.body;
        const box = document.createElement('div');
        box.id = '__idle_phone_fixture';
        box.style.cssText = 'position:relative;height:4800px;background:#fff';
        // The 192 lines end here: 192 times 4378 of the 192 steps a CSS pixel is laid out in.
        const K = 4378;
        const mark = '<b style="display:inline-block;width:60px;height:5px;background:rgb(255,90,0)"></b>\n';
        const border = '<div style="height:2px;border-top:1.5px solid rgb(0,90,200)"></div>';
        const row = (inner) => `<tr><td style="border:6px solid rgb(90,90,90);padding:0;height:14px">${inner}</td></tr>`;
        const band = '<div style="margin-top:10.1px;height:8px;background:rgb(0,90,200)"></div>';
        const cell = (colour) =>
          `<tr><td style="padding:0;border-bottom:1px solid rgb(90,90,90);background:${colour}"><div style="height:9px"></div></td></tr>`;
        const stripe = cell('rgb(0,120,200)') + cell('rgb(250,200,0)');
        box.innerHTML = `
          <style>
            #__idle_phone_hang::after{content:"";position:absolute;left:0;top:52px;width:80px;height:6px;background:rgb(200,0,200)}
            @keyframes __idle_grow{from{scale:0.9}to{scale:1}}
            #__idle_phone_label h2::after{content:"";display:block;height:4px;margin-top:14px;background:rgb(200,0,60)}
            #__idle_phone_drift::after{content:"";position:absolute;left:0;top:0;width:80px;height:12px;background-image:url(/__idle_tile.svg);transform:translateY(440px)}
          </style>
          <div id="__idle_phone_lines" style="position:absolute;left:0;top:0;width:80px;font:14.08px/1.62 monospace;white-space:pre;color:transparent">${mark.repeat(192)}</div>
          <div id="__idle_phone_borders" style="position:absolute;left:90px;top:${K - 100}px;width:80px">${border.repeat(12)}
            <div style="height:12px;background:rgb(200,0,60)"></div>
          </div>
          <table id="__idle_phone_table" style="position:absolute;left:180px;top:${K - 176}px;width:80px;border-collapse:collapse;border-spacing:0;margin:0">
            <tbody>${row('')}${row('<div style="height:14px;background:rgb(0,150,60)"></div>')}${row('')}</tbody>
          </table>
          <div id="__idle_phone_pin" style="position:fixed;left:290px;top:300.14px;width:80px;height:120px;transform:translate(0px,0px);background:rgb(225,225,225)">${band.repeat(6)}</div>
          <div id="__idle_phone_hang" style="position:fixed;left:290px;top:180px;width:80px;height:40px;background:rgb(250,200,0)"></div>
          <div style="position:absolute;left:0;top:${K - 400}px;width:80px;height:20px;overflow-x:clip">
            <div id="__idle_phone_drift" style="position:relative;height:20px"></div>
          </div>
          <div id="__idle_phone_fields" style="position:absolute;left:90px;top:${K - 30}px;width:170px">
            <input type="checkbox" style="display:block;width:40px;height:40px;margin:0;accent-color:rgb(0,120,60)">
            <select style="display:block;width:160px;height:40px;margin:0;font:500 20px/28px 'DM Sans',sans-serif"><option>aaaa</option><option>WWWW</option></select>
            <textarea style="display:block;width:160px;height:60px;margin:0;padding:0;font:500 20px/28px 'DM Sans',sans-serif;resize:none">old</textarea>
            <input type="time" value="09:00" style="display:flex;width:128px;height:40px;margin:0;padding:0 12px;font:500 16px/24px 'DM Sans',sans-serif">
          </div>
          <div id="__idle_phone_tilt" style="position:absolute;left:300px;top:${K + 100}px;width:60px">
            <div><div style="height:20px;margin-bottom:16px;background:rgb(60,60,200)"></div></div>
            <div style="height:20px;background:rgb(200,120,0);transform:matrix3d(1,0,0,0,0,1,0,0,0,0,1,-0.00125,0,0,0,1)"></div>
          </div>
          <div id="__idle_phone_strip" style="position:absolute;left:300px;top:${K + 170}px;width:60px;height:60px;display:flex;align-items:flex-end;overflow-x:auto;overflow-y:hidden">
            <div style="flex:none;width:120px;height:24px;background:rgb(0,120,200)"></div>
          </div>
          <div style="position:absolute;left:82px;top:${K - 230}px;width:6px;height:0">
          <table id="__idle_phone_ledger" style="width:6px;border-collapse:collapse;border-spacing:0;margin:0">
            <caption style="position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)">Ledger</caption>
            <thead><tr><td style="padding:0;border-bottom:2px solid rgb(0,0,0)"><div style="height:10px"></div></td></tr></thead>
            <tbody>${stripe.repeat(3)}</tbody>
            <tbody>${stripe.repeat(5)}</tbody>
          </table>
          </div>
          <div id="__idle_phone_pan" style="position:absolute;left:185px;top:${K - 95}px;width:70px;height:40px;overflow-x:auto;overflow-y:hidden">
            <svg width="210" height="40" style="display:block"><rect width="70" height="40" fill="rgb(0,90,200)"/><rect x="70" width="70" height="40" fill="rgb(200,0,60)"/><rect x="140" width="70" height="40" fill="rgb(0,150,60)"/></svg>
          </div>
          <div id="__idle_phone_grown" style="position:absolute;left:300.17px;top:${K - 118.17}px;width:60px;height:24px;padding:1.5px;box-sizing:border-box;animation:__idle_grow 1ms both;transform-origin:0 0">
            <div style="height:100%;border:1px solid rgb(0,0,0);background:rgb(250,200,0)"></div>
          </div>
          <div id="__idle_phone_label" style="position:absolute;left:100px;top:${K - 200}px;width:70px">
            <h2 style="margin:0;font:12px/20px sans-serif;color:rgb(0,0,0)">Label</h2>
            <div style="height:30px;background:rgb(0,150,60)"></div>
          </div>
          <div id="__idle_phone_long" style="position:absolute;left:264px;top:0;width:24px;height:4290px;box-sizing:border-box;border-bottom:3px solid rgb(120,0,160)">
            <div style="position:absolute;left:0;bottom:12px;width:100%;height:6px;background:rgb(0,160,160)"></div>
          </div>`;
        host.prepend(box);
        // What a visitor does to a form is held apart from its attributes, which are all that a copy has.
        const fields = document.getElementById('__idle_phone_fields');
        fields.querySelector('input').checked = true;
        fields.querySelector('select').selectedIndex = 1;
        fields.querySelector('textarea').value = 'MMMM\nMMMM';
        document.getElementById('__idle_phone_pan').scrollLeft = 70;
        // The lines' last 150 px are in the square, and the table's first row is above it.
        const root = document.documentElement;
        const size = Math.min(root.clientWidth, root.clientHeight);
        const squareTop = Math.floor((root.clientHeight - size) / 2);
        window.scrollTo({ top: Math.round(box.getBoundingClientRect().top + window.scrollY + K - 150 - squareTop), behavior: 'instant' });
        // The long box ends on the middle of a device pixel, which the page rounds up, and is as long as six digits
        // report a step short: 192 steps to the CSS pixel and 64 to the device pixel, and a report of two decimals.
        const long = document.getElementById('__idle_phone_long');
        const top = Math.round(long.getBoundingClientRect().top * 192);
        for (let steps = 4290 * 192; steps < 4320 * 192; steps++) {
          if ((((top + steps) % 64) + 64) % 64 !== 32) continue;
          if (Math.floor((Math.round((steps / 192) * 100) / 100) * 192 + 1e-9) >= steps) continue;
          long.style.height = `${(steps + 0.25) / 192}px`;
          break;
        }
      });
      await page.waitForFunction(() => window.__held, null, { timeout: APPEAR_BY_MS + 5000, polling: 50 });
      const sq = await squareOf(page);
      const laid = await page.evaluate(() => {
        const rect = (el) => {
          const r = el.getBoundingClientRect();
          return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
        };
        const part = (name) => document.getElementById(`__idle_phone_${name}`);
        const hang = rect(part('hang'));
        const drift = rect(part('drift'));
        return {
          rects: {
            lines: rect(part('lines')),
            borders: rect(part('borders')),
            table: rect(part('table')),
            pin: rect(part('pin')),
            // The rule hangs 12 px under its box.
            hang: { ...hang, bottom: hang.bottom + 30 },
            // The end of the long box, with its band.
            long: { ...rect(part('long')), top: rect(part('long')).bottom - 30 },
            fields: rect(part('fields')),
            // A margin that collapsed out of a box, above a box with a depth that moves nothing in its plane.
            tilt: rect(part('tilt')),
            // A strip that scrolls sideways with its content at its foot, whose scrollbar takes no room on the page.
            strip: rect(part('strip')),
            // A table with collapsed borders: its head, out of the square with a wider rule than the rows', and a group
            // of rows under it, out of the square, over the rows that reach into it.
            ledger: rect(part('ledger')),
            // A heading out of the square, over a box in it, with a rule under its text whose margin stays inside it.
            label: rect(part('label')),
            // A strip panned sideways, whose content is a drawing rather than HTML.
            pan: rect(part('pan')),
            // A box at a fraction of a pixel that an animation grew, and left at its own size.
            grown: rect(part('grown')),
            // The generated box, 440 px under the box that carries it.
            drift: { ...drift, top: drift.top + 440, bottom: drift.top + 452 },
          },
          driftEnd: drift.bottom,
          long: { reported: getComputedStyle(part('long')).height, height: part('long').getBoundingClientRect().height },
          border: getComputedStyle(part('borders').firstElementChild).borderTopWidth,
          firstRow: rect(part('table').rows[0]),
          secondRow: rect(part('table').rows[1]),
          pinTop: rect(part('pin')).top,
        };
      });
      assert.equal(laid.border, '1.33333px', `phone: a 1.5 px border is laid out ${laid.border} thick, so the page is not laid out at three device pixels to the CSS pixel`);
      assert.ok(laid.rects.hang.top + 40 <= sq.y, `phone: the fixture's fixed box ends at ${laid.rects.hang.top + 40} px, inside the square`);
      assert.ok(
        laid.firstRow.bottom <= sq.y && laid.secondRow.bottom > sq.y + 8,
        `phone: the table's first row ends at ${laid.firstRow.bottom} px and its second at ${laid.secondRow.bottom} px; the square starts at ${sq.y} px`,
      );
      assert.ok(Math.abs(laid.pinTop * 3 - Math.round(laid.pinTop * 3)) > 0.2, `phone: the fixture's pinned box is at ${laid.pinTop} px, on a whole device pixel`);
      assert.ok(laid.driftEnd <= sq.y, `phone: the box that carries the generated box ends at ${laid.driftEnd} px, inside the square`);
      assert.ok(Math.abs(laid.rects.lines.bottom - (sq.y + 150)) <= 1, `phone: the fixture's lines end at ${laid.rects.lines.bottom} px, not 150 px into the square at ${sq.y} px`);
      assert.ok(
        Math.floor(Number.parseFloat(laid.long.reported) * 192 + 1e-9) < Math.round(laid.long.height * 192),
        `phone: the long box is ${laid.long.height} px long and reported as ${laid.long.reported}, which is no shorter`,
      );
      assert.equal(
        ((Math.round(laid.rects.long.bottom * 192) % 64) + 64) % 64,
        32,
        `phone: the long box ends at ${laid.rects.long.bottom} px, off the middle of a device pixel`,
      );
      const before = await page.screenshot({ clip: sq });
      await showHeld(page);
      await sleep(200);
      const held = await page.screenshot({ clip: sq });
      save('phone-fixture-page.png', before);
      save('phone-fixture-capture.png', held);
      const off = {};
      for (const [name, r] of Object.entries(laid.rects)) {
        off[name] = await pixelsOff(before, held, sq, { left: r.left - 8, top: r.top - 8, right: r.right + 8, bottom: r.bottom + 8 });
      }
      // What the page shows of each part, so that a part that is not drawn does not pass for one that matches.
      const shown = {};
      const blank = await sharp({ create: { width: sq.width * 3, height: sq.height * 3, channels: 3, background: '#fff' } }).png().toBuffer();
      for (const [name, r] of Object.entries(laid.rects)) shown[name] = await pixelsOff(before, blank, sq, r);
      const marks = await page.evaluate(
        () =>
          document.querySelectorAll(
            '[data-mjify-cap], [data-mjify-pin], [data-mjify-render], [data-mjify-lead], [data-mjify-part], [data-mjify-family], [data-mjify-size], [data-mjify-hold], [data-mjify-state], [data-mjify-bare], [data-mjify-seal], [data-mjify-shift], mjify-probe',
          ).length,
      );
      log(
        `phone      pixels that differ around each part of the fixture (limit ${PHONE_PIXELS}): ${Object.keys(off)
          .map((name) => `${name} ${off[name]} of ${shown[name]} drawn`)
          .join(', ')}; marks left on the page ${marks}`,
      );
      for (const name of Object.keys(off)) {
        assert.ok(shown[name] > 1000, `phone: the page shows ${shown[name]} pixels of the fixture's ${name}`);
        assert.ok(off[name] <= PHONE_PIXELS, `phone: ${off[name]} pixels differ around the fixture's ${name}`);
      }
      assert.equal(marks, 0, 'phone: the capture left marks or probes on the page');
      await closeChecked(context, page, 'phone fixture');
    } finally {
      await dense.close();
    }
  }

  // ── A window without focus: the takeover still comes, blur leaves it, focus returns the page ───────────────
  {
    const { context, page } = await newPage(browser);
    await context.addInitScript(() => {
      Document.prototype.hasFocus = () => false;
    });
    const t0 = Date.now();
    await page.goto(BASE + ROUTE, { waitUntil: 'load' });
    await waitAppear(page, APPEAR_BY_MS);
    const appearedAt = Date.now() - t0;
    assert.equal(await page.evaluate(() => document.hasFocus()), false);
    assert.ok(await overlayInfo(page), 'unfocused: the overlay is in the document');
    await sleep(1500);
    await page.evaluate(() => window.dispatchEvent(new Event('blur')));
    await sleep(1000);
    const afterBlur = await overlayInfo(page);
    assert.ok(afterBlur, 'unfocused: a blur event removed the overlay');
    const took = await wake(page, () =>
      page.evaluate(() => {
        window.__idle.wakeAt = performance.now();
        window.dispatchEvent(new Event('focus'));
      }),
    );
    log(`unfocused  overlay ${(appearedAt / 1000).toFixed(1)} s after load with document.hasFocus() false; still up after blur; a focus event returned the page in ${took.toFixed(0)} ms (animated: at least ${RETURN_AT_LEAST_MS} ms, limit ${RESTORE_LIMIT_MS} ms)`);
    assert.ok(took >= RETURN_AT_LEAST_MS, `focus removed the overlay in ${took.toFixed(0)} ms: that is a teardown, not the return animation`);
    assert.ok(took <= RESTORE_LIMIT_MS, `focus took ${took.toFixed(0)} ms to return the page, limit ${RESTORE_LIMIT_MS}`);
    assert.equal(await pendingNow(page), 0, 'unfocused: a frame is pending after the return');
    await closeChecked(context, page, 'unfocused');
  }

  // ── Pages outside the site shell that take part ───────────────────────────────────────────────────────────
  for (const route of ['/games', '/rmh-capital']) {
    // Exempt from the console-error assertion: these pages' own signed-out requests can log errors.
    const { context, page } = await newPage(browser, { ignoredConsole: [] });
    const t0 = Date.now();
    await page.goto(BASE + route, { waitUntil: 'load' });
    await waitAppear(page, APPEAR_BY_MS + 5000);
    log(`outside    ${route}: overlay after ${((Date.now() - t0) / 1000).toFixed(1)} s`);
    assert.ok(await overlayInfo(page), `${route}: the overlay is in the document`);
    await wake(page, () => page.mouse.move(7, 7));
    assert.equal(await overlayInfo(page), null, `${route}: the overlay is gone after the wake`);
    await closeChecked(context, page, route);
  }

  // ── Things that must not start ────────────────────────────────────────────────────────────────────────────
  for (const scenario of [
    { name: 'pref absent', route: ROUTE, options: { pref: false } },
    { name: 'reduced motion', route: ROUTE, options: { reducedMotion: 'reduce' } },
    { name: '/mjify', route: '/mjify', options: {} },
    { name: '/canvas', route: '/canvas', options: {} },
    // A game outside the shell: the mount is there, the route is not listed.
    { name: '/laundry-sort', route: '/laundry-sort', options: {} },
    // Static documents ship no script, so the takeover cannot mount there.
    { name: '/terms', route: '/terms', options: {} },
  ]) {
    const { context, page } = await newPage(browser, scenario.options);
    await page.goto(BASE + scenario.route, { waitUntil: 'load' });
    await sleep(12_000);
    const appeared = await page.evaluate(() => window.__idle.appeared);
    log(`absent     ${scenario.name}: overlay ${appeared === null ? 'none in 12 s' : 'APPEARED'}`);
    assert.equal(appeared, null, `${scenario.name}: the overlay appeared`);
    assert.equal(await overlayInfo(page), null);
    await closeChecked(context, page, scenario.name);
  }

  // ── Gallery (only with MJIFY_IDLE_SHOTS) ──────────────────────────────────────────────────────────────────
  if (SHOTS) {
    const cases = [
      { route: ROUTE, viewport: { width: 1280, height: 800 }, tag: 'page-1280' },
      { route: ROUTE, viewport: { width: 390, height: 844 }, tag: 'page-390' },
      { route: '/', viewport: { width: 1280, height: 800 }, tag: 'home-1280' },
    ];
    for (const scheme of ['light', 'dark']) {
      for (const c of cases) {
        const { context, page } = await newPage(browser, { viewport: c.viewport, colorScheme: scheme });
        await page.goto(BASE + c.route, { waitUntil: 'load' });
        await sleep(7000);
        const sq = await page.evaluate(() => {
          const s = Math.min(document.documentElement.clientWidth, document.documentElement.clientHeight);
          return {
            x: Math.round((document.documentElement.clientWidth - s) / 2),
            y: Math.round((document.documentElement.clientHeight - s) / 2),
            width: s,
            height: s,
          };
        });
        const tag = `g-${c.tag}-${scheme}`;
        save(`${tag}-0-page.png`, await page.screenshot({ clip: sq }));
        try {
          await waitAppear(page, APPEAR_BY_MS);
          for (const [label, at] of [['1-0.3s', 300], ['2-3s', 3000], ['3-6s', 6000]]) {
            const gone = await sinceAppeared(page);
            if (gone < at) await sleep(at - gone);
            save(`${tag}-${label}.png`, await page.screenshot({ clip: sq }));
          }
          await waitStopped(page, STOP_WITHIN_MS);
          save(`${tag}-4-settled.png`, await page.screenshot({ clip: sq }));
          const back = await wake(page, () => page.mouse.move(3, 3));
          await sleep(400);
          const after = await page.screenshot({ clip: sq });
          save(`${tag}-5-after.png`, after);
          log(`gallery    ${tag}: restored in ${back.toFixed(0)} ms`);
        } catch (error) {
          log(`gallery    ${tag}: ${error.message}`);
        }
        await closeChecked(context, page, tag);
      }
    }
  }

  assert.equal(problems.length, 0, `console errors or CSP violations:\n${problems.join('\n')}`);
  console.log('\nmjify-idle: all checks passed');
} catch (error) {
  console.error('\nmjify-idle FAILED:', error.message);
  if (problems.length) console.error(problems.join('\n'));
  process.exitCode = 1;
} finally {
  await browser.close();
}
