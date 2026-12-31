#!/usr/bin/env node
/**
 * Page moves that load no document (web-rs/crates/client/pages.js), in a real browser against a built server:
 *
 *   node testing/e2e/page-moves.mjs [--url http://127.0.0.1:7411] [--browser chromium|firefox|webkit]
 *     [--member]     signed in, with an account of the site's own database made on the first run
 *     [--part 1/3]   a third of the work, to run three at a time
 *
 *  - every page reached by a link is the page a load gives: the same `<html>`, `<body>`, head, sheets and markup;
 *  - the document stays, the canvas stays, and the keyboard and the title go to the new page;
 *  - Back gives the page as it was left: where it stood, what was typed in it;
 *  - a page that is left hears and does nothing more, and is let go;
 *  - links to pages of another kind load as ever.
 *
 * `BROWSER_PATH` names another browser file. Firefox stops drawing a window that is behind another, so one window is open
 * at a time, and each part needs a screen of its own (`xvfb-run -a`). Exits 1 on the first page that differs, after all were tried.
 */
import playwright from 'playwright';

const arg = (name, or) => (process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : or);
const base = arg('--url', 'http://127.0.0.1:7411');
const kind = arg('--browser', 'chromium');
const executablePath = process.env.BROWSER_PATH;
const browser = await playwright[kind].launch({
  ...(executablePath && { executablePath }),
  headless: !process.env.HEADED,
});

const member = process.argv.includes('--member');
const VISITOR = [
  ['/games/market', '/games/marketplace'],
  ['/emoji-packs', '/rmhbox-packs'],
  ['/games', '/library'],
  ['/games', '/games/store'],
  ['/games/store', '/games/store/slice-it'],
  ['/games', '/games/slice-it'],
  ['/compete', '/jams'],
  ['/library', '/news'],
  ['/news', '/communities'],
  ['/communities', '/services'],
  ['/services', '/'],
  ['/', '/tools'],
  ['/tools', '/tools/percent'],
  ['/tools/percent', '/predictions'],
  ['/tools/calc', '/tools/cron'],
  ['/tools', '/tools/bingo'],
  ['/predictions', '/store'],
  ['/store', '/developer'],
  ['/developer', '/credits'],
  ['/developer', '/developer/explorer'],
  ['/developer/explorer', '/developer/webhooks'],
  ['/credits', '/roadmap'],
  ['/roadmap', '/site-history'],
  ['/site-history', '/credits'],
  ['/credits', '/explore'],
  ['/explore', '/games'],
  ['/study', '/study/browse'],
  ['/study/browse', '/games'],
  ['/canvas', '/hunt'],
  ['/lights-out/boards', '/marathon'],
  ['/games', '/games/csgo'],
  ['/games/csgo', '/games/csgo/updates'],
  ['/games', '/games/shop'],
  ['/games/shop', '/games/membership'],
  ['/games/membership', '/games/hub/csgo'],
  ['/es/games', '/es/library'],
  ['/ar/library', '/ar/games'],
  ['/library', '/rings'],
  ['/rings', '/series'],
  ['/calendar', '/qotd'],
  ['/qotd', '/photo-of-the-day'],
  ['/photo-of-the-day', '/calendar'],
  // A build's page is drawn from what the server says of it.
  ['/builds/csgo', '/library'],
];
const MEMBER = [
  // The card pages: offers, the inventory and the market they are sold on.
  ['/games/inventory', '/games/trades'],
  ['/games/trades', '/games/market'],
  ['/advent', '/exchange'],
  ['/exchange', '/emoji-packs'],
  ['/', '/messages'],
  ['/messages', '/settings'],
  ['/settings', '/store'],
  ['/settings', '/settings/profile'],
  ['/settings', '/settings/security'],
  ['/settings', '/settings/privacy'],
  ['/settings', '/settings/device'],
  ['/settings', '/settings/lists'],
  ['/settings', '/settings/preview'],
  ['/store', '/library'],
  ['/library', '/create'],
  ['/create', '/history'],
  ['/history', '/'],
  ['/predictions', '/follows'],
  ['/study', '/study/stats'],
  ['/study/stats', '/study'],
  ['/study', '/study/review'],
  ['/study/review', '/study'],
  ['/account/connect', '/reset-password'],
  ['/reset-password', '/oauth/consent'],
  // A deck that is not there is drawn like any deck: the move to it and back is what is proven.
  ['/study', '/study/none'],
  ['/study/none', '/study'],
  ['/follows', '/rings'],
  ['/rings', '/series'],
  ['/series', '/saves'],
  ['/saves', '/feeds'],
  ['/feeds', '/connections/mine'],
  ['/connections/mine', '/connections/new'],
  ['/calendar', '/when'],
  ['/when', '/office-hours'],
  ['/office-hours', '/calendar'],
  ['/marathon', '/lights-out/new'],
  ['/wallet', '/progress'],
  ['/progress', '/progress/compare'],
  ['/hunt', '/canvas'],
];
const PAGES = member ? MEMBER : VISITOR;

let session = [];
if (member) {
  const site = await playwright.request.newContext();
  const data = {
    name: 'Page Moves',
    email: 'page-moves@example.test',
    password: 'page-moves-local-only',
  };
  for (const way of ['sign-up', 'sign-in']) {
    await site.post(`${base}/api/auth/${way}/email`, { data });
    session = (await site.storageState()).cookies;
    if (session.length) break;
  }
  await site.dispose();
  if (!session.length) throw new Error('could not sign in; the site has to allow sign-up with an email address');
}

const failures = [];
let oks = 0;
const check = (name, ok, more = '') => {
  if (ok) oks++;
  else failures.push(`${name}${more && `: ${more}`}`);
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${kind} ${name}${more && ` (${more})`}`);
};

async function visitor(options = {}) {
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    ...options,
  });
  await context.addCookies(session);
  await context.addInitScript(() => {
    for (const key of ['rmh-lang-picked-v1', 'rmh-whatsnew-seen-calls-and-packs-v1', 'rmh-welcome-seen-v1'])
      localStorage.setItem(key, '1');
    localStorage.setItem('rmh-cookie-consent', 'essential');
  });
  const page = await context.newPage();
  page.errors = [];
  page.on('pageerror', (error) => page.errors.push(error.stack ?? String(error)));
  return page;
}

/** The page's own code has taken over its links: before that a press loads, as it should. */
const ready = async (page) => {
  await page.waitForFunction(
    () => window.__rmhGo && history.state?.rmhPage && document.querySelector('.globe-nav__water--rest'),
    null,
    { polling: 100 },
  );
  await page.waitForTimeout(500);
};

/** Presses a link to `to` that the page itself was not given, so that any page can be reached from any other. */
const press = (page, to) =>
  page.evaluate((href) => {
    const link = document.createElement('a');
    link.href = href;
    document.querySelector('main').append(link);
    link.click();
    link.remove();
  }, to);
const settled = async (page, path) => {
  await page.waitForFunction((at) => location.pathname === at && document.readyState === 'complete', path, {
    polling: 100,
  });
  // What comes from the site's answers after the page is there: done when nothing was added for a second.
  await page.evaluate(
    () =>
      new Promise((done) => {
        const over = () => (watch.disconnect(), done());
        let quiet = setTimeout(over, 1000);
        const most = setTimeout(over, 6000);
        const watch = new MutationObserver(() => {
          clearTimeout(quiet);
          quiet = setTimeout(() => (clearTimeout(most), over()), 1000);
        });
        watch.observe(document.querySelector('main'), {
          childList: true,
          subtree: true,
        });
      }),
  );
};

/** What a page is, without what is drawn on it by the clock or by the globe. */
const state = () => {
  const attributes = (el, skip = []) =>
    [...el.attributes]
      .filter(({ name }) => !skip.includes(name))
      .map((a) => `${a.name}=${a.value}`)
      .sort();
  const head = [...document.head.querySelectorAll('title, meta[name], meta[property], link[rel=canonical]')].map((el) =>
    el.localName === 'title'
      ? el.textContent
      : `${el.getAttribute('name') ?? el.getAttribute('property') ?? 'canonical'} ${el.content ?? el.getAttribute('href')}`,
  );
  const sheets = [...document.head.querySelectorAll('link[rel=stylesheet], style')]
    .filter((el) => el.media !== 'not all' && !el.hasAttribute('data-rmh-defer'))
    .map((el) => el.dataset.rmhCss ?? el.getAttribute('href') ?? Object.keys(el.dataset)[0])
    .filter(Boolean);
  // What a page is made of. Not in it: what a server that had to wait leaves behind, the mark the back-to-top button
  // puts in a tall page, and posts, which are never twice the same.
  const none = 'canvas, script, template, svg, article, .page-wait, .back-to-top-sentinel';
  const outline = (el, depth = 0) =>
    depth > 9 || el.matches(none)
      ? ''
      : `${el.localName}${el.id ? `#${el.id}` : ''}(${[...el.children].map((child) => outline(child, depth + 1)).join('')})`;
  const { fontFamily, backgroundColor, color } = getComputedStyle(document.body);
  return {
    // `data-moved` says that a page took another's place (lib/planet/space/space.ts), which is the point here.
    // `data-globe`: the light has taken over from the still tree, when it is ready or not at all.
    html: attributes(document.documentElement, ['style', 'data-moved', 'data-globe']),
    ground: ['--own-h', '--own-c'].map((name) => document.documentElement.style.getPropertyValue(name)).join(),
    body: attributes(document.body, ['style']),
    look: {
      fontFamily,
      backgroundColor,
      color,
      root: getComputedStyle(document.documentElement).backgroundColor,
    },
    head: head.sort(),
    sheets: [...new Set(sheets)].sort(),
    outline: outline(document.querySelector('main')),
    islands: [...document.querySelectorAll('leptos-island')].map((el) => el.dataset.component).join(),
  };
};

async function same([from, to]) {
  // The second visit, so that the stylesheets come as files, as they do for the page that is moved to.
  const loaded = await visitor();
  await loaded.goto(base + from);
  await loaded.waitForTimeout(500);
  await loaded.goto(base + to);
  await ready(loaded);
  await settled(loaded, to);
  const b = await loaded.evaluate(state);
  await loaded.context().close();

  const moved = await visitor();
  await moved.goto(base + from);
  await ready(moved);
  await moved.evaluate(() => (window.stayed = document.querySelector('.globe-nav__water--rest')));
  await press(moved, to);
  await settled(moved, to);
  const kept = await moved.evaluate(() => {
    const canvas = document.querySelector('.globe-nav__water--rest');
    return {
      document: Boolean(window.stayed),
      canvas: canvas === window.stayed,
    };
  });
  check(`${from} > ${to}: the document stays`, kept.document);
  check(`${from} > ${to}: the canvas stays`, kept.canvas);
  const a = await moved.evaluate(state);
  for (const part of Object.keys(b)) {
    const [x, y] = [JSON.stringify(a[part]), JSON.stringify(b[part])];
    let at = 0;
    while (x !== y && x[at] === y[at]) at++;
    check(
      `${from} > ${to}: same ${part}`,
      x === y,
      x === y ? '' : `…${x.slice(Math.max(0, at - 60), at + 90)} | ${y.slice(Math.max(0, at - 20), at + 90)}`,
    );
  }
  check(`${from} > ${to}: no error`, moved.errors.length === 0, moved.errors[0] ?? '');
  await moved.context().close();
}

async function back() {
  const page = await visitor();
  await page.goto(`${base}/games`);
  await ready(page);
  await page.evaluate(() => (window.stayed = 1));
  const field = page.locator('main input:visible').first();
  await field.fill('al');
  await page.evaluate(() => scrollTo({ top: 260, behavior: 'instant' }));
  await page.waitForTimeout(300);
  const at = await page.evaluate(() => scrollY);
  await press(page, '/library');
  await settled(page, '/library');
  check('a new page starts at its top', (await page.evaluate(() => scrollY)) === 0);
  check('the keyboard is on the new page', await page.evaluate(() => document.activeElement?.localName === 'main'));
  await press(page, '/news');
  await settled(page, '/news');
  await page.goBack();
  await settled(page, '/library');
  await page.goBack();
  await settled(page, '/games');
  const was = await page.evaluate(() => ({
    top: scrollY,
    stayed: window.stayed === 1,
    title: document.title,
  }));
  check('Back twice, without a load', was.stayed);
  check('Back stands where the page was left', Math.abs(was.top - at) < 2, `${was.top} of ${at}`);
  check('Back has what was typed', (await field.inputValue()) === 'al');
  await field.fill('altair');
  await page.waitForTimeout(400);
  check('the page that came back works', (await page.locator('main a[href$="/altair"]:visible').count()) > 0);
  await page.goForward();
  await settled(page, '/library');
  check('Forward', (await page.evaluate(() => window.stayed)) === 1);
  // Five pages on, the first is gone: Back makes it anew, where it stood.
  for (const to of ['/services', '/news', '/communities', '/tools', '/credits']) {
    await press(page, to);
    await settled(page, to);
  }
  await page.evaluate(() => history.go(-5));
  await settled(page, '/library');
  check(
    'a page too old to be kept is drawn again',
    await page.evaluate(() => Boolean(document.querySelector('main h1'))),
  );
  check('back and on: no error', page.errors.length === 0, page.errors[0] ?? '');
  await page.context().close();
}

async function others() {
  const page = await visitor();
  await page.goto(`${base}/library`);
  await ready(page);
  await page.evaluate(() => (window.stayed = 1));
  await press(page, '/altair');
  await page.waitForFunction(() => location.pathname.startsWith('/altair') && !window.stayed);
  check('a game loads as ever', true);
  await page.goBack();
  await page.waitForFunction(() => location.pathname === '/library' && document.querySelector('main h1'));
  check('and Back is the page', true);
  await page.context().close();
}

/** Left pages are let go: thirty moves cost no more than the pages that are kept. */
async function memory() {
  if (kind !== 'chromium') return;
  const page = await visitor();
  await page.goto(`${base}/services`);
  await ready(page);
  const client = await page.context().newCDPSession(page);
  const count = async () => {
    for (let i = 0; i < 3; i++) await client.send('HeapProfiler.collectGarbage');
    const { nodes, jsEventListeners, documents } = await client.send('Memory.getDOMCounters');
    return { nodes, listeners: jsEventListeners, documents };
  };
  const round = async (times) => {
    for (let i = 0; i < times; i++)
      for (const to of ['/credits', '/tools', '/services']) {
        await press(page, to);
        await page.waitForFunction((at) => location.pathname === at, to);
        await page.waitForTimeout(350);
      }
  };
  await round(2);
  const before = await count();
  await round(6);
  const flat = (now) => now.nodes < before.nodes * 1.25 && now.listeners < before.listeners * 1.25;
  // Chromium's list of links to fetch ahead holds pages that were left until it is made anew, which more moves have it do;
  // and on a busy machine the last page can still be on its way out. A leak only grows with every round.
  let after = await count();
  for (let i = 0; i < 5 && !flat(after); i++) {
    await round(1);
    await page.waitForTimeout(500);
    after = await count();
  }
  check('eighteen moves leave nothing behind', flat(after), JSON.stringify({ before, after }));
  await page.context().close();
}

try {
  const only = arg('--only');
  const [part, parts] = arg('--part', '1/1').split('/').map(Number);
  const work = PAGES.filter(([, to]) => !only || to === only).map((pair) => [pair.join(' > '), () => same(pair)]);
  if (!only) work.push(['back', back], ['others', others], ['memory', memory]);
  for (const [i, [name, run]] of work.entries())
    if (i % parts === part - 1) await run().catch((error) => check(name, false, String(error).split('\n')[0]));
} finally {
  await browser.close();
}
console.log(
  failures.length ? `\n${failures.length} of ${oks + failures.length} failed` : `\nevery check passed (${oks})`,
);
process.exit(failures.length ? 1 : 0);
