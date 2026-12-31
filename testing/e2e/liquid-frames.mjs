// ─────────────────────────────────────────────────────────────────────────────
// The globe and the space, frame by frame (docs/design/navigation.md, epoch.md), while a hand points, presses and goes
// from page to page. Every frame is read in the page as it is shown: where each name is, how much of the page is there,
// and the light the worker draws, small.
//
//   BASE_URL=http://localhost:7005 node testing/e2e/liquid-frames.mjs           # Chromium
//   … liquid-frames.mjs --browser firefox                                       # or webkit, Safari's engine
//   … liquid-frames.mjs --size desktop                                         # or phone, one of the two alone
//   … liquid-frames.mjs --out frames.json                                       # and keep every frame
//
// What it holds, on a desktop's window and a phone's:
//   answer    the frames after the pointer's first move or a press are already different
//   hand      the names stay where they are and the limb of the one under the pointer lights up
//   light     it takes over from the still picture without a step; it is never blank; it is alive, 40 s on too; the next place's
//             colours come over it without a step, and are the ones that page has when it is loaded
//   names     no name jumps, least of all when the next page takes the last one's place
//   passage   the page goes away and the next one comes, once each and without a cut; the next colour opens before the
//             next page is there, and behind the page there is a space in every frame
//   canvas    the picture stays in the document and the globe is in every frame
//   phone     the ball opens and closes as one with its names and its light, in one movement, over a page change too; the page goes and comes back; a pull that goes on to a
//             name goes there; the small globe stays on its own button while the page is scrolled
//   great     a desktop's globe grows until it is the window and goes home again, also when it is taken back half way: the
//             names travel with it from the column to their limbs, each as far along as the others, and nothing steps where
//             one globe takes over from the other; a place pressed on it is there and the globe is in its column; the keys
//             walk it, letters find a place, Escape gives the focus back; under Still its end is there at once
//   rest      a second later only the space goes on, on the compositor: no frame is asked for, and nothing moves but its
//             `space-*` animations of transform, rotate and translate. Until 2026-12-30 nothing at all moved; the owner
//             asked for pages that are alive (docs/design/epoch.md says what it costs). Under Still, and while the tab
//             is hidden, the globe is not drawn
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
  executablePath:
    process.env.LIQUID_BROWSER ??
    (name === 'firefox' && process.env.FIREFOX_PATH
      ? process.env.FIREFOX_PATH
      : name === 'chromium' && existsSync(INSTALLED)
        ? INSTALLED
        : undefined),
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
  const SIDE = 6;
  const glance = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  glance.canvas.width = glance.canvas.height = SIDE;
  /** The light that is on screen, six by six. */
  const light = () => {
    const { documentElement: root } = document;
    const canvas =
      document.querySelector('.great[data-out][data-lit] .great__light') ??
      (root.hasAttribute('data-globe') &&
        document.querySelector(`.globe-nav__water--${root.hasAttribute('data-globe-wide') ? 'wide' : 'rest'}`));
    if (!pictures || !canvas?.width) return null;
    glance.clearRect(0, 0, SIDE, SIDE);
    const [box, part] = [canvas.getBoundingClientRect(), globalThis.__film.part];
    const [sx, sy] = [canvas.width / box.width, canvas.height / box.height];
    if (part)
      glance.drawImage(
        canvas,
        (part.x - box.left) * sx,
        (part.y - box.top) * sy,
        part.width * sx,
        part.height * sy,
        0,
        0,
        SIDE,
        SIDE,
      );
    else glance.drawImage(canvas, 0, 0, SIDE, SIDE);
    return [...glance.getImageData(0, 0, SIDE, SIDE).data];
  };
  const visible = (el) => (el ? Number(getComputedStyle(el).opacity) : null);
  const look = () => {
    if (!frames) return;
    const wide = innerWidth >= 1024;
    const names = {};
    for (const el of document.querySelectorAll(wide ? '.site-sidebar__list > li[data-place]' : '.globe-nav__pin')) {
      const box = el.querySelector('.site-sidebar__label, .globe-nav__pin-name').getBoundingClientRect();
      if (box.height) names[el.dataset.place] = [box.top + box.height / 2, box.height, box.left + box.width / 2];
    }
    // The great globe has the names while it is out.
    const great = document.querySelector('.great[data-out]');
    if (great)
      for (const el of great.querySelectorAll('.great__name[data-place]')) {
        const box = el.querySelector('.great__word').getBoundingClientRect();
        if (names[el.dataset.place])
          names[el.dataset.place] = [box.top + box.height / 2, box.height, box.left + box.width / 2];
      }
    const globe = (
      great?.querySelector('.great__ball') ?? document.querySelector('.globe-nav__ball')
    ).getBoundingClientRect();
    const dock = document.querySelector('.globe-nav__dock')?.getBoundingClientRect();
    const rest = document.querySelector('.globe-nav__water--rest');
    const main = document.querySelector('main');
    frames.push({
      at: performance.now(),
      great: Boolean(great),
      page: main?.querySelector('[data-page], h1')?.textContent?.trim().slice(0, 30) ?? '',
      names,
      shown: visible(main),
      turned: main ? getComputedStyle(main).transform !== 'none' : false,
      here:
        document.documentElement.hasAttribute('data-globe') ||
        getComputedStyle(document.querySelector(wide ? '.site-sidebar .globe-nav__still' : '.globe-nav__moon'))
          .visibility === 'visible' ||
        visible(document.querySelector('.globe-nav__ball > .globe-nav__still')) > 0,
      // The next colour, over the last page's space; and how much of a space there is behind the page.
      drop: Boolean(document.querySelector('.space-drop')),
      space: Math.max(0, ...[...document.querySelectorAll('.set-ground')].map(visible)),
      ground: getComputedStyle(document.documentElement).backgroundColor,
      light: light(),
      globe: [globe.left + globe.width / 2, globe.top + globe.height / 2, globe.width, globe.height],
      dock: dock && [dock.left + dock.width / 2, dock.top + dock.height / 2],
      canvas: rest && !wide ? [rest.getBoundingClientRect().left, rest.getBoundingClientRect().top] : null,
      out: document.documentElement.hasAttribute('data-globe-out'),
    });
    requestAnimationFrame(look);
  };
  // How much of the page was there when it was taken out. The compositor goes on with its going while this thread is busy
  // with the next page, so the last frame seen here may be from long before.
  document.addEventListener('rmh:leave', () => {
    globalThis.__film.taken = visible(document.querySelector('main'));
  });
  globalThis.__film = {
    taken: null,
    /** Only this much of the light, where something is to happen. */
    part: null,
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
/** How much light there is, 0 to 255; and how unlike two are. */
const bright = (all) => all.reduce((sum, n, i) => sum + (i % 4 === 3 ? n : 0), 0) / (all.length / 4);
const unlike = (a, b) => a.reduce((sum, n, i) => sum + Math.abs(n - b[i]), 0) / a.length;
const far = (a, b) => (a && b ? Math.max(...a.map((n, i) => Math.abs(n - b[i]))) : 0);
/** Never blank, and no frame unlike the one before it. A canvas that takes over from the other is another picture. */
function light(what, frames, step = 20) {
  if (!PICTURES || !frames[0].light) return;
  const all = frames.map((f) => f.light);
  const least = Math.min(...all.map((one) => (one ? bright(one) : 0)));
  say(least > 12, `${what}: there is light in every frame (${least.toFixed(0)} at least)`);
  if (!step) return;
  // A frame that took long may have gone far.
  const most = Math.max(
    ...all
      .slice(1)
      .map((one, i) => (one && all[i] ? unlike(one, all[i]) / Math.max(1, (frames[i + 1].at - frames[i].at) / 40) : 0)),
  );
  say(most < step, `${what}: and no step in it (${most.toFixed(1)} at most)`);
}
/** The names are on the ball in every frame: each as far from its middle, in balls, as it was. */
function together(what, frames) {
  const on = (f) =>
    Object.fromEntries(
      Object.entries(f.names).map(([id, [y, , x]]) => [
        id,
        [(x - f.globe[0]) / f.globe[2], (y - f.globe[1]) / f.globe[3]],
      ]),
    );
  const [first, ...rest] = frames.map(on);
  const off = Math.max(...rest.flatMap((f) => Object.keys(first).map((id) => far(f[id], first[id]))));
  say(off < 0.06, `${what}: the names are on the ball in every frame (${(off * 100).toFixed(1)}% of it off at most)`);
}
/** The ball goes from one size to the other and is never suddenly at the end. */
function grows(what, frames, times = 1.8) {
  const high = frames.map((f) => f.globe[3]);
  const [least, most] = [Math.min(...high), Math.max(...high)];
  // A frame that took long may have gone further, but none may in the one the next page comes in, which is the longest.
  const steps = frames.slice(1).map((f, i) => {
    const share = f.page === frames[i].page ? Math.max(1, (f.at - frames[i].at) / 16.7) : 1;
    return Math.abs(high[i + 1] - high[i]) / share / (most - least);
  });
  const step = Math.max(...steps);
  say(
    most > least * times && step < 0.25,
    `${what}: the ball goes in one movement (${(step * 100).toFixed(0)}% a frame)`,
  );
}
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

for (const size of ['desktop', 'phone'].filter((one) => !flag('size') || flag('size') === one)) {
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
  // A page asked for with #still has no canvas for a worker: what is there is the picture in the document.
  await context.addInitScript(() => {
    if (location.hash !== '#still') return;
    delete globalThis.OffscreenCanvas;
    delete HTMLCanvasElement.prototype.transferControlToOffscreen;
  });
  await context.addInitScript(record, PICTURES);
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (error) => errors.push(String(error)));
  console.log(`\n${size}, ${name}`);
  const small = { x: 145, y: 740, width: 100, height: 100 };
  const large = { x: 0, y: 0, width: 330, height: 900 };
  /** The globe as a reader sees it, blurred to sixteen by sixteen: what is there, and not which spark is where. */
  const seen = async (clip = wide ? large : small) => {
    const shot = await page.screenshot({ clip });
    return page.evaluate(
      async (url) => {
        const picture = new Image();
        picture.src = url;
        await picture.decode();
        const glance = document.createElement('canvas').getContext('2d');
        glance.canvas.width = glance.canvas.height = 16;
        glance.imageSmoothingQuality = 'high';
        glance.drawImage(picture, 0, 0, 16, 16);
        return [...glance.getImageData(0, 0, 16, 16).data];
      },
      `data:image/png;base64,${shot.toString('base64')}`,
    );
  };
  /** The light is there. A browser without WebGL in a worker keeps the still picture, and all else holds as with it. */
  const lit = () =>
    page
      .waitForFunction(() => document.documentElement.hasAttribute('data-globe'), null, { polling: 100, timeout: 9000 })
      .then(
        () => page.waitForTimeout(900).then(() => true),
        () => false,
      );
  /** With light the drawn picture is gone: it lies over the light, and would hide it. */
  const bare = async (what) => {
    if (!lights) return;
    const left = await page.evaluate(() =>
      [...document.querySelectorAll('.globe-nav__still, .globe-nav__moon')]
        .filter((el) => el.checkVisibility({ opacityProperty: true, visibilityProperty: true }))
        .map((el) => `${el.parentElement.className} > ${el.className}`),
    );
    say(!left.length, `${what}: nothing is drawn over the light${left.length ? ` (${left.join(', ')})` : ''}`);
  };
  // What the globe is to look like, first; it also gives the reader the site's files.
  await page.goto(`${BASE}/library#still`, { waitUntil: 'load' });
  await page.waitForTimeout(1500);
  const drawn = await seen();
  await page.goto(`${BASE}/games`, { waitUntil: 'load' });
  await lit();
  const right = await seen();
  await page.goto(`${BASE}/library`, { waitUntil: 'load' });
  await page.waitForFunction(() => globalThis.__rmhGo && document.querySelector('.globe-nav[data-live]'), null, {
    polling: 100,
    timeout: 20_000,
  });
  const lights = await lit();
  if (!lights) console.log('       no WebGL in a worker here: the still picture stands');
  await page.evaluate(() => {
    globalThis.__canvas = document.querySelector('.globe-nav__water--rest');
  });

  const step = unlike(await seen(), drawn);
  say(step < 14, `the light takes over from the still picture without a step (${step.toFixed(1)} apart of 255)`);

  await bare('at rest');

  // Two pictures a moment apart: alike when nothing is drawn. The page under it may move, so the page is out of the way.
  await page.evaluate(() => {
    document.documentElement.insertAdjacentHTML(
      'beforeend',
      '<style id="away">.site-main, .site-margin, .space, .set-ground, .lq-bar { visibility: hidden !important }</style>',
    );
  });
  const moves = async () => {
    await page.waitForTimeout(400);
    const [a, b] = [await seen(), (await page.waitForTimeout(350), await seen())];
    return unlike(a, b);
  };
  const alive = await moves();
  const hide = (on) =>
    page.evaluate((to) => {
      Object.defineProperty(document, 'hidden', { configurable: true, get: () => to });
      document.dispatchEvent(new Event('visibilitychange'));
    }, on);
  await hide(true);
  const hidden = await moves();
  await hide(false);
  const again = await moves();
  await page.evaluate(() => (document.documentElement.dataset.jellyMotion = 'still'));
  const stopped = await moves();
  say(
    (!lights || (alive > 0 && again > 0)) && hidden === 0 && stopped === 0,
    `the light is alive, and not drawn while the tab is hidden or under Still (${[alive, hidden, again, stopped].map((n) => n.toFixed(2)).join(', ')})`,
  );
  await page.evaluate(() => {
    document.documentElement.removeAttribute('data-jelly-motion');
    document.querySelector('#away').remove();
  });
  await page.waitForTimeout(600);

  // Left alone it goes on: it slows down after 25 s, and only a machine that cannot keep up stops it.
  if (lights) {
    await page.goto(`${BASE}/library`, { waitUntil: 'load' });
    await lit();
    const plain = `<style id="away">.site-main, .site-margin, .space, .set-ground, .lq-bar { visibility: hidden !important }</style>`;
    await page.evaluate((style) => document.documentElement.insertAdjacentHTML('beforeend', style), plain);
    const long = [];
    for (const wait of wide ? [9000, 28_000] : [9000]) {
      await page.waitForTimeout(wait);
      long.push(await moves());
    }
    say(
      Math.min(...long) > 0,
      `the light is alive when nobody touches it (${long.map((n) => n.toFixed(2)).join(', ')})`,
    );
    await page.evaluate(() => document.querySelector('#away').remove());
    await page.evaluate(() => {
      globalThis.__canvas = document.querySelector('.globe-nav__water--rest');
    });
  }

  /** Films what `run` does, and a while after. */
  const film = async (what, run, ms = 1100) => {
    await page.evaluate(() => globalThis.__film.start());
    await page.waitForTimeout(60);
    const pressed = await page.evaluate(() => performance.now());
    await run();
    await page.waitForTimeout(ms);
    const [frames, taken] = await page.evaluate(() => [globalThis.__film.stop(), globalThis.__film.taken]);
    const gaps = frames.slice(1).map((f, i) => f.at - frames[i].at);
    gaps.sort((a, b) => a - b);
    console.log(
      `       ${what}: ${frames.length} frames, ${gaps[Math.floor(gaps.length / 2)]?.toFixed(1)} ms each, the longest ${gaps.at(-1)?.toFixed(0)}`,
    );
    kept[`${size} ${what}`] = frames;
    return { frames, pressed, taken, after: frames.filter((f) => f.at >= pressed) };
  };
  const at = (id) =>
    page.locator(`.site-sidebar__list > li[data-place="${id}"]`).evaluate((el) => {
      const box = el.getBoundingClientRect();
      return {
        x: box.left + 70,
        y: box.top + box.height / 2,
        height: box.height,
      };
    });
  /** The page goes and another comes. */
  const passage = (what, { frames, pressed, taken }) => {
    const swap = frames.findIndex((f, i) => i && f.page !== frames[i - 1].page);
    say(swap > 0, `${what}: the next page takes the last one's place in the document`);
    if (swap < 1) return;
    const first = frames[swap];
    say(
      taken !== null && taken < 0.6 && first.shown < 0.6,
      `${what}: no cut from page to page (${taken?.toFixed(2)}, ${first.shown.toFixed(2)} there)`,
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
    // The names stay where they are for a pointer: it is the limb that answers, between the name and the trunk.
    await page.evaluate((part) => (globalThis.__film.part = part), { x: 78, y: games.y - 14, width: 44, height: 28 });
    const point = await film(
      'pointing',
      async () => {
        await page.waitForTimeout(250);
        await page.mouse.move(700, 450);
        await page.mouse.move(games.x, games.y);
      },
      700,
    );
    await page.evaluate(() => (globalThis.__film.part = null));
    if (PICTURES && lights) {
      const calm = point.frames.filter((f) => f.at < point.pressed + 200);
      // One limb is struck now and then for nobody, and that may be this one: so not the most, but the middle of them.
      const middle = (all) => all.toSorted((a, b) => a - b)[Math.floor(all.length / 2)];
      const usual = calm[0].light.map((_, i) => middle(calm.map((f) => f.light[i])));
      const wild = Math.max(1, middle(calm.map((f) => unlike(f.light, usual))));
      const held = middle(point.frames.slice(-12).map((f) => unlike(f.light, usual)));
      say(
        held > wild * 2,
        `hand: the limb of the name pointed at lights up (${held.toFixed(1)}, on its own ${wild.toFixed(1)})`,
      );
      const answered = point.frames.find((f) => f.at > point.pressed + 200 && unlike(f.light, usual) > wild * 1.5);
      say(
        answered && answered.at - point.pressed < 420,
        `hand: ${(answered?.at - point.pressed - 250).toFixed(0)} ms after it came`,
      );
    }
    const jump = fastest(point.frames);
    say(jump.by < 1, `pointing: the names stay where they are (${jump.by.toFixed(1)}px a frame at most)`);

    const go = await film('a place', () => page.mouse.click(games.x, games.y), 1900);
    passage('a place', go);
    light('a place', go.frames, 24);
    const most = fastest(go.frames);
    say(
      most.by < 20,
      `a place: no name jumps, the swap included (${most.by.toFixed(1)}px a frame at most, ${most.id})`,
    );
    await page.mouse.move(900, 700);
    await page.waitForTimeout(800);
    const off = unlike(await seen(), right);
    say(off < 9, `a place: the globe has the colours that page has when it is loaded (${off.toFixed(1)} apart of 255)`);
    const back = await film('back', () => page.goBack({ waitUntil: 'commit' }).catch(() => {}), 1900);
    passage('back', back);
    const least = fastest(back.frames);
    say(least.by < 26, `back: no name jumps (${least.by.toFixed(1)}px a frame at most, ${least.id})`);

    // As large as the window, and home.
    const spot = await page.evaluate(() => {
      const box = document.querySelector('.globe-nav__globe').getBoundingClientRect();
      return { x: 24, y: box.top + box.height / 2 };
    });
    const state = () =>
      page.evaluate(() => ({
        out: Boolean(document.querySelector('.great[data-out]')),
        lit: Boolean(document.querySelector('.great[data-lit]')),
        expanded: document.querySelector('.globe-nav__globe').getAttribute('aria-expanded'),
        focus: document.activeElement?.className ?? '',
        word: document.activeElement?.textContent ?? '',
      }));
    /** Every name is as far on its way as the others, seen from the ball: they ride on it. */
    const ride = (what, frames, home, away) => {
      const on = (f) =>
        Object.fromEntries(
          Object.entries(f.names).map(([id, [y, , x]]) => [
            id,
            [(x - f.globe[0]) / f.globe[2], (y - f.globe[1]) / f.globe[3]],
          ]),
        );
      const [a, b] = [on(home), on(away)];
      const far = Math.max(
        ...frames
          .filter((f) => f.great)
          .map((f) => {
            const at = on(f);
            const ways = Object.keys(a)
              // One that hardly goes sideways has no way to be measured by.
              .filter((id) => at[id] && b[id] && Math.abs(b[id][0] - a[id][0]) > 0.15)
              .map((id) => (at[id][0] - a[id][0]) / (b[id][0] - a[id][0]));
            return Math.max(...ways) - Math.min(...ways);
          }),
      );
      say(far < 0.05, `${what}: the names go together (${(far * 100).toFixed(1)}% apart at most)`);
    };
    /** Where one globe takes over from the other no name steps and none changes its size. */
    const seam = (what, frames) => {
      const steps = frames
        .slice(1)
        .flatMap((f, i) =>
          f.great === frames[i].great
            ? []
            : Object.entries(f.names).map(([id, now]) => (frames[i].names[id] ? far(now, frames[i].names[id]) : 99)),
        );
      const most = Math.max(0, ...steps);
      say(steps.length > 0 && most < 1.6, `${what}: no step where the globes change (${most.toFixed(2)}px at most)`);
    };
    await page.mouse.move(700, 450);
    await page.mouse.move(spot.x, spot.y);
    await page.waitForSelector('.great__small', { state: 'attached' });
    await page.waitForTimeout(1200);
    const out = await film('opening', () => page.mouse.click(spot.x, spot.y), 1700);
    const [home, away] = [out.frames[0], out.frames.at(-1)];
    say(
      away.great && away.globe[2] >= 1430,
      `opening: the ball is as wide as the window (${away.globe[2].toFixed(0)}px)`,
    );
    grows('opening', out.frames);
    seam('opening', out.frames);
    ride('opening', out.frames, home, away);
    light('opening', out.frames, 0);
    say(away.shown < 0.02 && away.space > 0.99, 'opening: the page has gone and its space is there');
    const there = await state();
    say(there.lit === lights && there.expanded === 'true', 'opening: with its light, and the button says so');
    const inside = await page.evaluate(() =>
      [...document.querySelectorAll('.great__word')]
        .map((el) => [el.textContent, el.getBoundingClientRect()])
        .filter(([, box]) => box.left < 0 || box.top < 0 || box.right > innerWidth || box.bottom > innerHeight)
        .map(([word]) => word),
    );
    say(!inside.length, `opening: every name is in the window ${inside.join(', ')}`);
    const close = await film('closing', () => page.keyboard.press('Escape'), 1900);
    grows('closing', close.frames);
    seam('closing', close.frames);
    ride('closing', close.frames, close.frames.at(-1), close.frames[0]);
    light('closing', close.frames, 0);
    const shut = await state();
    say(
      !shut.out && shut.expanded === 'false' && /globe-nav__globe/.test(shut.focus) && close.frames.at(-1).shown > 0.99,
      'closing: the page is back, and the focus on the button',
    );
    const half = await film(
      'taken back half way',
      async () => {
        await page.mouse.click(spot.x, spot.y);
        await page
          .waitForFunction(
            () => document.querySelector('.great[data-moving] .great__ball')?.getBoundingClientRect().width > 850,
          )
          .catch(() => {});
        await page.keyboard.press('Escape');
      },
      1900,
    );
    grows('taken back half way', half.frames, 1.2);
    ride('taken back half way', half.frames, half.frames.at(-1), away);
    say(!(await state()).out, 'taken back half way: it is in the column again');

    // A place on it, and one of the small names.
    for (const [what, to, path] of [
      ['a place on it', '.great__name[data-place="/news"]', '/news'],
      ['a small name on it', '.great__small[href*="view=books"]', '/library'],
    ]) {
      await page.mouse.click(spot.x, spot.y);
      await page.waitForTimeout(1500);
      const pressed = await film(what, () => page.locator(to).click(), 3200);
      say(new URL(page.url()).pathname === path, `${what}: the page is there (${page.url().slice(BASE.length)})`);
      say(!(await state()).out && pressed.frames.at(-1).shown > 0.99, `${what}: and the globe in its column`);
      grows(what, pressed.frames);
      seam(what, pressed.frames);
      light(what, pressed.frames, 0);
    }

    // The keys alone.
    await page.locator('.globe-nav__globe').focus();
    await page.keyboard.press('Enter');
    await page.waitForTimeout(1500);
    const walked = [];
    for (const key of ['Home', 'ArrowDown', 'ArrowRight', 'ArrowRight', 'ArrowUp', 'Escape']) {
      await page.keyboard.press(key);
      walked.push((await state()).word);
    }
    say(
      walked[0] !== walked[1] && walked[1] !== walked[2] && walked[2] !== walked[3] && walked[3] !== walked[4],
      `keys: they walk the tree (${walked.slice(0, 5).join(' > ')})`,
    );
    await page.waitForTimeout(1500);
    await page.keyboard.press('Enter');
    await page.waitForTimeout(1500);
    await page.keyboard.type('lib');
    const found = (await state()).word;
    await page.keyboard.press('Enter');
    await page
      .waitForFunction(() => location.pathname === '/library', null, {
        timeout: 5000,
      })
      .catch(() => {});
    say(new URL(page.url()).pathname === '/library', `keys: letters find a place and Enter goes (${found})`);
    await page.waitForTimeout(2500);

    await page.evaluate(() => (document.documentElement.dataset.jellyMotion = 'still'));
    await page.waitForTimeout(600);
    const calm = await film('opening under Still', () => page.mouse.click(spot.x, spot.y), 700);
    const sizes = new Set(calm.frames.map((f) => Math.round(f.globe[2])));
    say(
      sizes.size === 2 && calm.frames.at(-1).great,
      `under Still its end is there at once (${[...sizes].join(', ')})`,
    );
    await page.keyboard.press('Escape');
    await page.evaluate(() => document.documentElement.removeAttribute('data-jelly-motion'));
    await page.waitForTimeout(900);
    await page.evaluate(() => {
      globalThis.__canvas = document.querySelector('.globe-nav__water--rest');
    });
    await page.mouse.move(900, 700);
  } else {
    const button = page.locator('[data-globe-button]');
    const open = await film('opening', () => button.tap(), 1000);
    const [first, last] = [open.frames[0], open.frames.at(-1)];
    together('opening', open.frames);
    grows('opening', open.frames);
    light('opening', open.frames, 0);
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
    const all = { x: 0, y: 200, width: 390, height: 520 };
    await bare('open');
    const tree = await seen(all);
    const close = await film('closing', () => button.tap(), 1000);
    together('closing', close.frames);
    grows('closing', close.frames);
    light('closing', close.frames, 0);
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
    light('scrolling', scroll.frames);
    await page.evaluate(() => scrollTo(0, 0));
    await page.waitForTimeout(400);

    // However it was opened it ends as the same tree: with the light's thread held up all the way, and before there is light.
    if (lights && name === 'chromium') {
      const held = page.workers()[0].evaluate(() => {
        const till = Date.now() + 900;
        while (Date.now() < till);
      });
      await button.tap();
      await held;
      await page.waitForTimeout(1200);
      const late = unlike(await seen(all), tree);
      await page.goto(`${BASE}/library`, { waitUntil: 'load' });
      await page.waitForSelector('.globe-nav[data-live]', { state: 'attached' });
      await button.tap();
      await lit();
      await page.waitForTimeout(900);
      const early = unlike(await seen(all), tree);
      say(
        late < 9 && early < 9,
        `opening: it ends as the same tree when the light was held up, and before it was there (${late.toFixed(1)}, ${early.toFixed(1)} apart of 255)`,
      );
      await button.tap();
      await page.waitForTimeout(900);
      await page.evaluate(() => {
        globalThis.__canvas = document.querySelector('.globe-nav__water--rest');
      });
    }

    await button.tap();
    await page.waitForTimeout(900);
    const go = await film('a place', () => page.locator('.globe-nav__pin[data-place="/news"]').tap(), 1900);
    say(new URL(page.url()).pathname === '/news' && go.frames.at(-1).shown > 0.99, 'a place: the page is there');
    grows('a place', go.frames);
    light('a place', go.frames, 0);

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
    }
  }
  if (lights)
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
