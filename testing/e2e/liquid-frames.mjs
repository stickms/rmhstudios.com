// ─────────────────────────────────────────────────────────────────────────────
// The globe and the space, frame by frame (docs/design/navigation.md, epoch.md), while a hand points, presses and goes
// from page to page. Every frame is read in the page as it is shown: where each name is, how much of the page is there,
// and a point of the picture the worker draws.
//
//   BASE_URL=http://localhost:7005 node testing/e2e/liquid-frames.mjs           # Chromium
//   … liquid-frames.mjs --browser firefox                                       # or webkit, Safari's engine
//   … liquid-frames.mjs --out frames.json                                       # and keep every frame
//
// What it holds, on a desktop's window and a phone's:
//   answer    the frames after the pointer's first move or a press are already different
//   lens      the name under the pointer comes nearer and stays under it
//   names     no name jumps, least of all when the next page takes the last one's place
//   passage   the page goes away and the next one comes, once each and without a cut; the next colour opens before the
//             next page is there, and behind the page there is a space in every frame
//   canvas    the picture stays in the document and the globe is in every frame
//   phone     the globe opens and closes with its names on it; the page goes and comes back; a pull that goes on to a
//             name goes there; the small globe stays on its own button while the page is scrolled
//   rest      a second later only the space goes on, on the compositor: no frame is asked for, and nothing moves but its
//             `space-*` animations of transform, rotate and translate. Until 2026-12-30 nothing at all moved; the owner
//             asked for pages that are alive (docs/design/epoch.md says what it costs)
//
// How long a frame takes says more about the machine than about the page, so times are printed and not judged.
// Point it at a BUILT server that has the Rust pages. In Firefox give it a screen of its own (xvfb-run).
// ─────────────────────────────────────────────────────────────────────────────

/* global document, performance, innerWidth, innerHeight, scrollBy, scrollTo, localStorage, getComputedStyle, requestAnimationFrame -- in page.evaluate() and init scripts only. */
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
});

/** The release notes a returning reader has already seen. */
const NOTES_SEEN = /WHATS_NEW_SEEN: &str = "([^"]+)"/.exec(
  readFileSync(new URL('../../web-rs/crates/ui/src/browser/mod.rs', import.meta.url), 'utf8'),
)[1];

/**
 * Firefox waits up to ten seconds, on the page's own thread, for a worker's canvas that is asked for its pixels. The site
 * never asks; this file did, and measured itself. There the pictures are for the eye (a film of screenshots).
 */
const PICTURES = name !== 'firefox';

/** Runs in the page before anything else. `__film.start()` keeps every frame until `stop()`. */
function record(pictures) {
  let frames = null;
  const glance = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  glance.canvas.width = glance.canvas.height = 1;
  /** One point of a picture, as it is shown. */
  const point = (canvas, x, y) => {
    if (!pictures || !canvas?.width) return null;
    const box = canvas.getBoundingClientRect();
    const [sx, sy] = [canvas.width / box.width, canvas.height / box.height];
    glance.clearRect(0, 0, 1, 1);
    glance.drawImage(canvas, (x - box.left) * sx, (y - box.top) * sy, 1, 1, 0, 0, 1, 1);
    return [...glance.getImageData(0, 0, 1, 1).data];
  };
  const visible = (el) => (el ? Number(getComputedStyle(el).opacity) : null);
  const look = () => {
    if (!frames) return;
    const wide = innerWidth >= 1024;
    const names = {};
    for (const el of document.querySelectorAll(wide ? '.site-sidebar__list > li[data-place]' : '.globe-nav__pin')) {
      const box = el.getBoundingClientRect();
      if (box.height) names[el.dataset.place] = [box.top + box.height / 2, box.height];
    }
    const dock = document.querySelector('.globe-nav__dock')?.getBoundingClientRect();
    const rest = document.querySelector('.globe-nav__water--rest');
    const main = document.querySelector('main');
    frames.push({
      at: performance.now(),
      page: main?.querySelector('[data-page], h1')?.textContent?.trim().slice(0, 30) ?? '',
      names,
      shown: visible(main),
      turned: main ? getComputedStyle(main).transform !== 'none' : false,
      here: document.documentElement.hasAttribute('data-globe'),
      // The next colour, over the last page's space; and how much of a space there is behind the page.
      drop: Boolean(document.querySelector('.space-drop')),
      space: Math.max(0, ...[...document.querySelectorAll('.set-ground')].map(visible)),
      ground: getComputedStyle(document.documentElement).backgroundColor,
      ball: dock && !wide ? point(rest, dock.left + dock.width / 2, dock.top + dock.height / 2) : null,
      dock: dock && [dock.left + dock.width / 2, dock.top + dock.height / 2],
      canvas: rest && !wide ? [rest.getBoundingClientRect().left, rest.getBoundingClientRect().top] : null,
      out: document.documentElement.hasAttribute('data-globe-out'),
    });
    requestAnimationFrame(look);
  };
  globalThis.__film = {
    start() {
      frames = [];
      requestAnimationFrame(look);
    },
    stop() {
      const all = frames;
      frames = null;
      return all;
    },
  };
}

let failed = 0;
const say = (ok, text) => {
  if (!ok) failed += 1;
  console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${text}`);
};
const kept = {};
const far = (a, b) => (a && b ? Math.max(...a.map((n, i) => Math.abs(n - b[i]))) : 0);
/** The most any name moved between two frames, px, for every 16.7 ms between them; and where. */
function fastest(frames) {
  let worst = { by: 0 };
  frames.forEach((frame, i) => {
    const before = frames[i - 1];
    if (!before) return;
    const share = Math.max(1, (frame.at - before.at) / 16.7);
    for (const [id, [y]] of Object.entries(frame.names)) {
      const by = before.names[id] ? Math.abs(y - before.names[id][0]) / share : 0;
      if (by > worst.by) worst = { by, id, i };
    }
  });
  return worst;
}

for (const size of ['desktop', 'phone']) {
  const wide = size === 'desktop';
  const context = await browser.newContext(
    wide
      ? { viewport: { width: 1440, height: 900 } }
      : { viewport: { width: 390, height: 844 }, hasTouch: true, ...(name === 'firefox' ? {} : { isMobile: true }) },
  );
  await context.addInitScript(
    ([seen]) => {
      const { hostname } = location;
      if (!hostname) return;
      for (const [key, value] of Object.entries({
        'rmh-cookie-consent': 'essential',
        'rmh-lang-picked-v1': '1',
        'rmh-welcome-seen-v1': '1',
        [seen]: '1',
      }))
        localStorage.setItem(key, value);
    },
    [NOTES_SEEN],
  );
  await context.addInitScript(record, PICTURES);
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (error) => errors.push(String(error)));
  console.log(`\n${size}, ${name}`);
  // Twice, so the reader has the site's files.
  for (let i = 0; i < 2; i += 1) await page.goto(`${BASE}/library`, { waitUntil: 'load' });
  await page.waitForFunction(() => globalThis.__rmhGo && document.documentElement.hasAttribute('data-globe'), null, {
    polling: 100,
    timeout: 20_000,
  });
  await page.waitForTimeout(900);
  await page.evaluate(() => {
    globalThis.__canvas = document.querySelector('.globe-nav__water--rest');
  });

  /** Films what `run` does, and a while after. */
  const film = async (what, run, ms = 1100) => {
    await page.evaluate(() => globalThis.__film.start());
    await page.waitForTimeout(60);
    const pressed = await page.evaluate(() => performance.now());
    await run();
    await page.waitForTimeout(ms);
    const frames = await page.evaluate(() => globalThis.__film.stop());
    const gaps = frames.slice(1).map((f, i) => f.at - frames[i].at);
    gaps.sort((a, b) => a - b);
    console.log(
      `       ${what}: ${frames.length} frames, ${gaps[Math.floor(gaps.length / 2)]?.toFixed(1)} ms each, the longest ${gaps.at(-1)?.toFixed(0)}`,
    );
    kept[`${size} ${what}`] = frames;
    return { frames, pressed, after: frames.filter((f) => f.at >= pressed) };
  };
  const at = (id) =>
    page.locator(`.site-sidebar__list > li[data-place="${id}"]`).evaluate((el) => {
      const box = el.getBoundingClientRect();
      return { x: box.left + 24, y: box.top + box.height / 2, height: box.height };
    });
  /** The page goes and another comes. */
  const passage = (what, { frames, pressed }) => {
    const swap = frames.findIndex((f, i) => i && f.page !== frames[i - 1].page);
    say(swap > 0, `${what}: the next page takes the last one's place in the document`);
    if (swap < 1) return;
    const [before, first] = [frames[swap - 1], frames[swap]];
    say(
      before.shown < 0.6 && first.shown < 0.6,
      `${what}: no cut from page to page (${before.shown.toFixed(2)}, ${first.shown.toFixed(2)} there)`,
    );
    const shown = frames.map((f) => f.shown);
    const rises = shown.slice(1, swap).filter((n, i) => n > shown[i] + 0.02).length;
    const falls = shown.slice(swap + 1).filter((n, i) => n < shown[swap + i] - 0.02).length;
    say(rises + falls === 0, `${what}: the page goes once and the next one comes once`);
    const last = frames.at(-1);
    say(last.shown > 0.99 && !last.turned, `${what}: the page has landed`);
    say(
      frames.every((f) => f.here),
      `${what}: the globe is drawn in every frame`,
    );
    // The next one fades in over the last one, and once the colour has filled the window that one goes.
    const least = Math.min(...frames.map((f) => f.space));
    say(least > 0.25, `${what}: there is a space behind the page in every frame (at least ${least.toFixed(2)} of it)`);
    const opens = frames.findIndex((f) => f.at >= pressed && f.drop);
    say(
      opens >= 0 && opens < swap,
      `${what}: the next colour opens before the next page is there (${opens < 0 ? 'never' : `${(frames[opens].at - pressed).toFixed(0)} ms, the page ${(first.at - pressed).toFixed(0)}`})`,
    );
    say(!last.drop, `${what}: and the drop has gone`);
  };

  if (wide) {
    const games = await at('/games');
    const point = await film(
      'pointing',
      async () => {
        await page.mouse.move(700, 450);
        await page.mouse.move(games.x, games.y);
      },
      700,
    );
    const [was, now] = [point.frames[0].names['/games'], point.frames.at(-1).names['/games']];
    say(
      now[1] > was[1] * 1.12,
      `lens: the name pointed at comes nearer (${was[1].toFixed(0)} to ${now[1].toFixed(0)}px)`,
    );
    say(
      Math.abs(now[0] - games.y) < now[1] / 2,
      `lens: and stays under the pointer (${(now[0] - games.y).toFixed(1)}px off its middle)`,
    );
    const moved = point.after.findIndex((f) => far(f.names['/games'], was) > 0.2);
    say(moved >= 0 && moved <= 5, `pointing: answered in frame ${moved}`);
    const jump = fastest(point.frames);
    say(jump.by < 20, `pointing: no name jumps (${jump.by.toFixed(1)}px a frame at most)`);

    const go = await film('a place', () => page.mouse.click(games.x, games.y), 1900);
    passage('a place', go);
    const most = fastest(go.frames);
    say(
      most.by < 20,
      `a place: no name jumps, the swap included (${most.by.toFixed(1)}px a frame at most, ${most.id})`,
    );
    await page.mouse.move(900, 700);
    await page.waitForTimeout(800);
    const back = await film('back', () => page.goBack({ waitUntil: 'commit' }).catch(() => {}), 1900);
    passage('back', back);
    const least = fastest(back.frames);
    say(least.by < 26, `back: no name jumps (${least.by.toFixed(1)}px a frame at most, ${least.id})`);
  } else {
    const button = page.locator('[data-globe-button]');
    const open = await film('opening', () => button.tap(), 1000);
    const [first, last] = [open.frames[0], open.frames.at(-1)];
    say(last.out && last.shown < 0.02, 'opening: the page has gone');
    say(
      open.frames.slice(1).every((f, i) => f.shown <= open.frames[i].shown + 0.02),
      'opening: and goes once',
    );
    say(last.space > 0.99 && last.ground === first.ground, 'opening: its ground stays as it was');
    const places = Object.values(last.names);
    say(
      places.length >= 10 && places.every(([y, high]) => y - high / 2 > 0 && y + high / 2 < 844),
      `opening: ${places.length} names, all in the window`,
    );
    say(
      fastest(open.frames).by < 90,
      `opening: no name jumps (${fastest(open.frames).by.toFixed(1)}px a frame at most)`,
    );
    const close = await film('closing', () => button.tap(), 1000);
    say(close.frames.at(-1).shown > 0.99 && !close.frames.at(-1).out, 'closing: the page is back');
    say(
      close.frames.slice(1).every((f, i) => f.shown >= close.frames[i].shown - 0.02),
      'closing: and comes once',
    );
    say(
      close.frames.every((f) => f.here),
      'closing: the globe is drawn in every frame',
    );

    const scroll = await film(
      'scrolling',
      () =>
        page.evaluate(async () => {
          for (let i = 0; i < 40; i += 1) {
            scrollBy(0, i < 28 ? 30 : -30);
            await new Promise((done) => requestAnimationFrame(done));
          }
        }),
      300,
    );
    const off = Math.max(
      ...scroll.frames.map((f) =>
        far(f.canvas && [f.canvas[0] - scroll.frames[0].canvas[0], f.canvas[1] - scroll.frames[0].canvas[1]], [
          f.dock[0] - scroll.frames[0].dock[0],
          f.dock[1] - scroll.frames[0].dock[1],
        ]),
      ),
    );
    say(off < 0.6, `scrolling: the globe is on its own button (${off.toFixed(2)}px off)`);
    if (PICTURES)
      say(
        scroll.frames.every((f) => f.ball === null || f.ball[3] > 40),
        'scrolling: and drawn in every frame',
      );
    await page.evaluate(() => scrollTo(0, 0));
    await page.waitForTimeout(400);

    // One stroke: up from the globe, along the names, and let go on one.
    if (name === 'chromium') {
      const cdp = await context.newCDPSession(page);
      const box = await button.boundingBox();
      const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
      const touch = (type, tx, ty) =>
        cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x: tx, y: ty }] });
      const stroke = await film(
        'one stroke',
        async () => {
          await touch('touchStart', x, y);
          for (let i = 1; i <= 10; i += 1) await touch('touchMove', x, y - i * 14);
          await page.waitForTimeout(650);
          const to = await page.locator('.globe-nav__pin[data-place="/games"]').boundingBox();
          const [tx, ty] = [to.x + to.width / 2, to.y + to.height / 2];
          for (let i = 1; i <= 12; i += 1)
            await touch('touchMove', x + ((tx - x) * i) / 12, y - 140 + ((ty - y + 140) * i) / 12);
          await page.waitForTimeout(250);
          await touch('touchEnd', 0, 0);
        },
        1900,
      );
      say(
        new URL(page.url()).pathname === '/games',
        `one stroke: up, along and there (${new URL(page.url()).pathname})`,
      );
      say(stroke.frames.at(-1).shown > 0.99, 'one stroke: the page is there');
    } else {
      await button.tap();
      await page.waitForTimeout(700);
      const go = await film('a place', () => page.locator('.globe-nav__pin[data-place="/games"]').tap(), 1900);
      say(new URL(page.url()).pathname === '/games' && go.frames.at(-1).shown > 0.99, 'a place: the page is there');
    }
  }
  say(
    await page.evaluate(() => globalThis.__canvas === document.querySelector('.globe-nav__water--rest')),
    'the canvas stayed',
  );
  await page.waitForTimeout(1500);
  const rest = await page.evaluate(async () => {
    let asked = 0;
    const { requestAnimationFrame: real } = globalThis;
    globalThis.requestAnimationFrame = (run) => ((asked += 1), real.call(globalThis, run));
    await new Promise((done) => setTimeout(done, 700));
    globalThis.requestAnimationFrame = real;
    const running = document.getAnimations().filter((a) => a.playState === 'running');
    const alive = running.filter(
      ({ animationName, effect }) =>
        /^space-/.test(animationName ?? '') &&
        effect
          .getKeyframes()
          .flatMap(Object.keys)
          .every((key) => /^(transform|rotate|translate|offset|computedOffset|easing|composite)$/.test(key)),
    );
    return { asked, alive: alive.length, moving: running.length - alive.length };
  });
  say(
    rest.asked === 0 && rest.moving === 0 && rest.alive > 0,
    `at rest only the space moves (${rest.asked} frames asked for, ${rest.alive} animations of the space, ${rest.moving} others)`,
  );
  say(errors.length === 0, `no errors ${errors.slice(0, 3).join(' | ')}`);
  await context.close();
}
if (flag('out')) writeFileSync(flag('out'), JSON.stringify(kept));
await browser.close();
console.log(failed ? `\nliquid-frames: ${failed} FAILED` : '\nliquid-frames: every check passed');
process.exitCode = failed ? 1 : 0;
