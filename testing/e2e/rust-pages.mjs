// ─────────────────────────────────────────────────────────────────────────────
// Every page drawn by Rust, in Chromium and Firefox (owner, 2026-12-28: "tested and confirmed to be working across
// chromium and firefox at a minimum"). The parity test (testing/integration/web-rs-parity.test.ts) proves the markup;
// this proves what only a browser can: the page paints, its script starts, and it answers a reader.
//
//   pnpm build:frontend && pnpm web-rs:build        # docs/web-rs.md, "Run it"
//   BASE_URL=http://localhost:7005 node testing/e2e/rust-pages.mjs
//   … --browser firefox                             # one browser; both by default
//   … --page /news                                  # one page
//   … --member                                     # signed in
//   … --part 1/3                                   # a third of the pages, to run three at once
//   CHROMIUM_PATH=… FIREFOX_PATH=…                  # a specific browser
//
// The pages come from web-rs/crates/pages/registry/src/lib.rs, so a page is covered as soon as it is in PAGES. One with a part
// that varies (`/news/:slug`) is opened through a link to it on its parent (`PARENT`), and passed over with a note if there is none.
//
// For each page at 1280 px in Night and at 390 px in Day:
//   drawn     answered 200 by the Rust server, with one visible h1 (React may answer one behind WEB_RS_UNFINISHED)
//   sound     no script error, console error or failed request of the site's own; no broken picture
//   fits      nothing wider than the window
//   themed    the ground is dark in Night and light in Day, and is the page's own; every ink that stands on it holds
//             4.5:1 on each of its tones (not in a full-screen app, which has its own). In bought themes too
//   alive     Ctrl+K opens the palette (at 390 a tap opens the globe) and Escape closes it: the page's
//             WebAssembly runs. On a page with no WebAssembly the globe is what opens, at both widths
// Then once per browser: an extension that darkens pages leaves the page whole, the cookie notice stays answered on the
// next page, the report form names what is missing, and a link followed and the back button bring both pages back whole.
//
// Exits 1 if anything failed, after running everything.
// ─────────────────────────────────────────────────────────────────────────────
import { readFileSync } from 'node:fs';
import { parseArgs } from 'node:util';
import playwright from 'playwright';
import { areaFiles } from '../../scripts/web-rs/crates.mjs';
import { darken } from './darken.mjs';

const { values: args } = parseArgs({
  options: {
    browser: { type: 'string' },
    page: { type: 'string' },
    part: { type: 'string' },
    member: { type: 'boolean' },
  },
});
const BASE = (process.env.BASE_URL ?? 'http://localhost:7005').replace(/\/$/, '');
const EXECUTABLE = {
  chromium: process.env.CHROMIUM_PATH,
  firefox: process.env.FIREFOX_PATH,
};
const VIEWS = [
  {
    name: '1280 Night',
    width: 1280,
    height: 800,
    style: 'graphite',
    dark: true,
  },
  { name: '390 Day', width: 390, height: 844, style: 'daylight', dark: false },
];
/** Bought themes as their owners have them on: a dark one, a light one and one on black. */
const THEMES = JSON.parse(
  readFileSync(new URL('../../web-rs/crates/ui/src/calc/theme_cases.json', import.meta.url), 'utf8'),
)
  .filter(({ issues }) => issues.length === 0)
  .map(({ vars }) => vars);
/** Pages open at a time in one browser. */
const LANES = 4;

const [source] = readFileSync(new URL('../../web-rs/crates/pages/registry/src/lib.rs', import.meta.url), 'utf8').split(
  'pub static PARTS',
);
// An admin's pages are drawn for an admin alone, which nobody here is: `admin-desk.mjs` opens them.
const all = [...source.matchAll(/^ {4}Page \{\n([\s\S]*?)^ {4}\},/gm)]
  .filter(([, page]) => !page.includes('..admin::ADMIN'))
  .map(([, page]) => /path: "([^"]+)"/.exec(page)[1]);
const files = areaFiles('pages');
/** Pages still behind WEB_RS_UNFINISHED=1, or for a member not drawn yet: React may answer these. */
const UNFINISHED = new Set(
  [...source.matchAll(/^ {4}Page \{\n([\s\S]*?)^ {4}\},/gm)]
    .filter(([, page]) => {
      const [, module] = /: (\w+)::/.exec(page) ?? [];
      const file = files.find(({ name }) => name === `${module}.rs`);
      const text = file ? readFileSync(new URL(`../../${file.path}`, import.meta.url), 'utf8') : '';
      return (
        /if !unfinished\(\)/.test(text) ||
        (args.member && /A member's page is React's/.test(text)) ||
        (args.member && /if use_user\(\)\.is_some\(\) \{\s*return None/.test(text))
      );
    })
    .map(([, page]) => /path: "([^"]+)"/.exec(page)[1]),
);
/** The current release notes' "seen" mark. */
const NOTES_SEEN = /WHATS_NEW_SEEN: &str = "([^"]+)"/.exec(
  readFileSync(new URL('../../web-rs/crates/ui/src/browser/mod.rs', import.meta.url), 'utf8'),
)[1];
/** A tab that is a page of its own to look at. */
const TABS = ['/messages?tab=notifications'];
/** `--part 2/3`: every third page, from the second. Several can run at once. */
const [part, parts] = (args.part ?? '1/1').split('/').map(Number);
const paths = args.page ? [args.page] : [...all, ...TABS].filter((_, i) => i % parts === part - 1);
/** A page that needs a query to be one. */
const QUERY = {
  '/out': '?url=https%3A%2F%2Fexample.com%2F',
};
/** A member opening these is sent on at once, as React sends them: there is nothing of theirs to look at. */
const SENDS_ON = ['/login', '/account/connect'];
/** Where a page with a part that varies is linked from, when that is not the page above it. */
const PARENT = {
  // A match is linked from the stack's feed and a player's record, both React's: passed over.
  '/deadlock/match/:matchId': '/deadlock/stack',
  '/library/albums/:albumId': '/library?view=albums',
  '/blog/:slug': '/library',
  '/tag/:tag': '/',
  '/u/:userid/post/:postid': '/',
  '/c/:slug': '/communities',
  '/jams/:slug': '/jams',
  '/lights-out/b/:id': '/lights-out/boards',
  '/wager/:id': '/compete?tab=wagers',
  '/tournaments/:id': '/compete?tab=tournaments',
  '/store/:userid': '/store?tab=market',
  '/lists/:id': '/feeds?tab=lists',
  '/connections/u/:id': '/connections/mine',
  '/spaces/:id': '/communities?tab=spaces',
  '/builds/:slug': '/create/builds',
  '/rmexchange/trade/:id': '/',
};

/**
 * Errors that say something about the machine the site runs on here (its hubs, its uploads), not about the page. This
 * suite is one address opening every page at once, which is over the limit of the timings each page reports.
 */
const OUTSIDE =
  /\/api\/rum|\/api\/feed\/image\/|\/socket\.io\/|status-ws|\/api\/status|ERR_NAME_NOT_RESOLVED|ERR_INTERNET_DISCONNECTED/;

/** A member of this site's own database, made on the first run: one for each edition, since a theme is the account's. */
async function signIn(who) {
  const account = {
    name: `Rust ${who}`,
    email: `rust-${who}@example.test`,
    password: 'rust-pages-local-only',
  };
  // Not `fetch`: Node's says what kind of request it is, and the site then asks for a browser's origin.
  const site = await playwright.request.newContext();
  try {
    for (const way of ['sign-up', 'sign-in']) {
      const answer = await site.post(`${BASE}/api/auth/${way}/email`, {
        data: account,
      });
      const { cookies } = await site.storageState();
      if (!answer.ok() || !cookies.length) continue;
      // Whatever an earlier visit left on the account, this one is in its own edition.
      const style = who === 'daylight' ? 'default' : who;
      await site.put(`${BASE}/api/preferences/appearance`, {
        data: { style },
        headers: { origin: BASE },
      });
      return cookies;
    }
  } finally {
    await site.dispose();
  }
  throw new Error('could not sign in; the site has to allow sign-up with an email address');
}

const sessions = new Map();
if (args.member) for (const { style } of VIEWS) sessions.set(style, await signIn(style));

async function open(browser, view, answered = true) {
  const context = await browser.newContext({
    viewport: { width: view.width, height: view.height },
    serviceWorkers: 'block',
  });
  const cookies = { 'rmh-style': view.style, 'rmh-lang': 'en' };
  await context.addCookies([
    ...(sessions.get(view.style) ?? []),
    ...Object.entries(cookies).map(([name, value]) => ({
      name,
      value,
      url: BASE,
    })),
  ]);
  // A returning visitor: the theme set, the language question, the welcome tour and the release notes seen, and the cookie notice answered.
  const stored = {
    'rmh-style': view.style,
    'rmh-lang-picked-v1': '1',
    'rmh-welcome-seen-v1': '1',
    [NOTES_SEEN]: '1',
  };
  if (answered) stored['rmh-cookie-consent'] = 'essential';
  await context.addInitScript((entries) => {
    for (const [key, value] of entries) if (localStorage.getItem(key) === null) localStorage.setItem(key, value);
  }, Object.entries(stored));
  const page = await context.newPage();
  const wrong = [];
  page.on('pageerror', (error) => wrong.push(`script error: ${error.message}`));
  page.on('console', (message) => {
    const text = `${message.text()} ${message.location().url}`;
    if (message.type() === 'error' && !OUTSIDE.test(text)) wrong.push(`console: ${text.slice(0, 240)}`);
  });
  page.on('response', (response) => {
    const url = response.url();
    if (url.startsWith(BASE) && response.status() >= 400 && !OUTSIDE.test(url))
      wrong.push(`${response.status()} ${url}`);
  });
  return { context, page, wrong };
}

/** What is wrong with a page, or null when there is nothing here to open. */
async function check(browser, path, view) {
  if (args.member && SENDS_ON.includes(path)) return null;
  const { context, page, wrong } = await open(browser, view);
  try {
    const parent = PARENT[path] ?? (path.replace(/\/:.*$/, '') || '/');
    let answer = await page.goto(BASE + (path.includes(':') ? parent : path) + (QUERY[path] ?? ''));
    if (path.includes(':')) {
      const shape = `^${path.replace(/:\w+/g, '[^/]+')}$`;
      const others = all.filter((other) => !other.includes(':'));
      const href = await page.evaluate(
        ([shape, not]) =>
          [...document.querySelectorAll('a[href]')]
            .map((a) => new URL(a.href).pathname)
            .find((to) => new RegExp(shape).test(to) && !not.includes(to)),
        [shape, others],
      );
      if (!href) return null;
      answer = await page.goto(BASE + href, { waitUntil: 'commit' });
      // The parent has its own check. What it was still fetching is dropped as it is left, which Firefox reports.
      wrong.length = 0;
    }
    if (!answer.headers()['server-timing']?.startsWith('rust'))
      return UNFINISHED.has(path) ? null : [`${answer.status()}, not drawn by Rust`];
    if (answer.status() !== 200) wrong.push(`answered ${answer.status()}`);
    await page.waitForLoadState('load');
    if (args.member && !(await page.locator('.site-shell[data-member], [data-arcade][data-member]').count()))
      wrong.push('drawn for a visitor');

    const seen = await page.evaluate(async (themes) => {
      await document.fonts.ready;
      const rgba = (color) => {
        const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
        canvas.fillStyle = color;
        canvas.fillRect(0, 0, 1, 1);
        return canvas.getImageData(0, 0, 1, 1).data;
      };
      const luma = (color) => {
        const [r, g, b, a] = rgba(color);
        return a === 0 ? null : (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
      };
      // Everything that is written straight on the ground, on each of its three tones (sheets/ground.css).
      const probe = document.body.appendChild(document.createElement('i'));
      const token = (name) => {
        probe.style.color = `var(${name})`;
        const [r, g, b] = [...rgba(getComputedStyle(probe).color)].map((v) =>
          v <= 10.3 ? v / 3294.6 : ((v / 255 + 0.055) / 1.055) ** 2.4,
        );
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      const contrast = (a, b) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      const set = document.documentElement.dataset.set;
      const pale = (where) =>
        !set
          ? []
          : ['text', 'text-muted', 'accent', 'danger', 'success', 'warning'].flatMap((ink) =>
              ['', '-1', '-2']
                .map((tone) => [ink, tone, contrast(token(`--site-${ink}`), token(`--ground${tone}`))])
                .filter(([, , ratio]) => ratio < 4.5)
                .map(([name, tone, ratio]) => `${name} on ground${tone} is ${ratio.toFixed(2)}:1${where}`),
            );
      const faint = pale('');
      // The page's own ground: the body has the sky's colour while Explore's first screen is in sight (`--bar`).
      const behind = document.createElement('i');
      behind.style.backgroundColor = 'var(--ground)';
      document.body.append(behind);
      const ground = [behind, document.body, document.documentElement].map((el) =>
        luma(getComputedStyle(el).backgroundColor),
      );
      behind.remove();
      const html = document.documentElement;
      const night = html.classList.contains('style-graphite');
      const [mine, worn] = [html.getAttribute('style'), html.getAttribute('data-user-theme')];
      for (const vars of set ? themes : []) {
        for (const [name, value] of Object.entries(vars)) html.style.setProperty(name, value);
        html.dataset.userTheme = 'official';
        // A theme has the edition its own ground is nearer to (lib/prepaint/theme.ts).
        const [r, g, b] = rgba(vars['--site-bg']);
        html.classList.toggle('style-graphite', r + g + b < 384);
        faint.push(...pale(` in the theme on ${vars['--site-bg']}`));
      }
      html.classList.toggle('style-graphite', night);
      if (mine === null) html.removeAttribute('style');
      else html.setAttribute('style', mine);
      if (worn === null) html.removeAttribute('data-user-theme');
      else html.setAttribute('data-user-theme', worn);
      probe.remove();
      return {
        headings: [...document.querySelectorAll('h1')].filter((h1) => h1.getClientRects().length > 0).length,
        ownFrame: document.documentElement.classList.contains('app-route'),
        faint,
        set,
        over: document.documentElement.scrollWidth - document.documentElement.clientWidth,
        ground: ground.find((light) => light !== null) ?? 1,
        broken: [...document.images]
          .filter((img) => img.complete && !img.naturalWidth && img.currentSrc)
          .map((img) => img.currentSrc),
      };
    }, THEMES);
    if (seen.headings !== 1) wrong.push(`${seen.headings} visible h1`);
    if (seen.over > 0) wrong.push(`${seen.over}px wider than the window`);
    if (!seen.ownFrame && view.dark !== seen.ground < 0.5)
      wrong.push(`the ground has a lightness of ${seen.ground.toFixed(2)}`);
    if (!seen.ownFrame && !seen.set) wrong.push('it has no ground of its own');
    wrong.push(...seen.faint);
    for (const src of seen.broken) if (!OUTSIDE.test(src)) wrong.push(`broken picture ${src}`);

    // The planet runs on every page. One with nothing else to operate loads no site script, so it has no palette.
    const scripted = await page.locator('script[type="module"][src*="/rs/"]').count();

    // The script starts when the page is idle, so the first press can come before it.
    // A chat takes the docked globe off a phone (`data-shell-globe="off"`): there the key is what answers.
    const undocked = await page.locator('[data-shell-globe="off"]').count();
    const wide = scripted && (view.width > 1000 || seen.ownFrame || undocked > 0);
    const globe = page.locator('[data-globe-button]').first();
    const palette = page.locator('[role="dialog"] input').first();
    // A wide window's globe is always out: it is there once the planet has taken it over.
    const always = !scripted && view.width > 1000 && !seen.ownFrame;
    // A page whose foot is a field takes the globe off a phone: its palette answers the key instead.
    const keys = wide || (!always && !(await globe.isVisible()));
    const press = () => (always ? null : keys ? page.keyboard.press('Control+k') : globe.click({ timeout: 1500 }));
    const isOpen = async () =>
      always
        ? await page.evaluate(() => {
            const globe = document.querySelector('.site-sidebar .globe-nav, .globe-nav');
            if (document.documentElement.hasAttribute('data-globe')) return true;
            // Where frames are too dear the light gives up for good and takes its canvases with it: the still tree stands.
            return Boolean(
              globe?.hasAttribute('data-live') &&
              !document.querySelector('.site-sidebar canvas, .globe-nav canvas') &&
              document.querySelector('.globe-nav__still svg')?.checkVisibility(),
            );
          })
        : keys
          ? palette.isVisible()
          : (await globe.getAttribute('aria-expanded')) === 'true';
    const becomes = async (state) => {
      // The key shuts what it opened, so it is not pressed again while the palette's script is still on its way.
      for (let wait = 0; wait < 60; wait++) {
        if ((await isOpen()) === state) return true;
        await page.waitForTimeout(100);
      }
      return false;
    };
    let on = false;
    for (let tries = 0; !on && tries < 4; tries++) {
      await press()?.catch(() => {});
      on = await becomes(true);
    }
    // /share opens the composer over the page: the script runs, and the globe and the palette are rightly shut out.
    const covered = !on && (await page.locator('dialog[open], [role=dialog]:visible').count()) > 0;
    if (!on && !covered)
      wrong.push(`${wide ? 'Ctrl+K opened no palette' : 'the globe did not open'}: is the page script running?`);
    else if (!always) {
      await page.keyboard.press('Escape');
      if (!(await becomes(false))) wrong.push('Escape did not close it');
    }
    return wrong;
  } catch (error) {
    return [...wrong, error.message.split('\n')[0]];
  } finally {
    await context.close();
  }
}

/** What a reader does across pages. Each returns what is wrong. */
const STORIES = {
  async 'an answered cookie notice stays answered'(browser) {
    const { context, page, wrong } = await open(browser, VIEWS[0], false);
    try {
      await page.goto(`${BASE}/news`);
      const button = page.getByRole('button', { name: 'Essential only' });
      await button.click();
      await button.waitFor({ state: 'hidden', timeout: 5000 });
      await page.goto(`${BASE}/terms`);
      await page.waitForTimeout(1500);
      if (await button.isVisible()) wrong.push('it came back on the next page');
      return wrong;
    } finally {
      await context.close();
    }
  },
  async 'the report form says what is missing'(browser) {
    const { context, page, wrong } = await open(browser, VIEWS[0]);
    try {
      await page.goto(`${BASE}/security`);
      // The form's own script comes when the page is idle.
      const said = page.getByText('Please add a title');
      for (let tries = 0; tries < 5 && !(await said.isVisible()); tries++) {
        await page.locator('form button[type="submit"]').first().click();
        await said.waitFor({ timeout: 1500 }).catch(() => {});
      }
      if (!(await said.isVisible())) wrong.push('it said nothing');
      return wrong;
    } finally {
      await context.close();
    }
  },
  async 'the title of an Arabic Home is not back to front'(browser) {
    const { context, page, wrong } = await open(browser, VIEWS[0]);
    try {
      await page.goto(`${BASE}/ar`);
      const lines = await page.locator('.home-title__line').evaluateAll((all) =>
        all.map((line) => {
          const letters = [...line.children].map((el) => [el.offsetLeft, el.textContent]);
          return {
            written: letters.map(([, text]) => text),
            seen: letters.sort((a, b) => a[0] - b[0]).map(([, text]) => text),
          };
        }),
      );
      if (!lines.length) wrong.push('there is no title');
      for (const { written, seen } of lines)
        if (written.join('') !== seen.join('')) wrong.push(`"${written.join('')}" reads "${seen.join('')}"`);
      return wrong;
    } finally {
      await context.close();
    }
  },

  async 'a reader with an extension that darkens pages gets our Night, whole'(browser) {
    const { context, page, wrong } = await open(browser, VIEWS[1]);
    try {
      await context.addInitScript(darken);
      const now = () =>
        page.evaluate(() => {
          const html = document.documentElement;
          const [root, body] = [html, document.body].map((el) => getComputedStyle(el).backgroundColor);
          return {
            night: html.classList.contains('style-graphite'),
            whole: root === body && ![...document.querySelectorAll('.an-extension')].some((el) => !el.sheet.disabled),
            saved: localStorage.getItem('rmh-style'),
          };
        });
      const story = async (when, night) => {
        const seen = await now();
        if (seen.night !== night) wrong.push(`${when}: ${seen.night ? 'Night' : 'Day'}`);
        if (!seen.whole) wrong.push(`${when}: the extension's colours are still in the page`);
        if (seen.saved === 'graphite') wrong.push(`${when}: Night was saved as the reader's choice`);
      };
      await page.goto(`${BASE}/predictions`);
      await page.waitForFunction(() => document.documentElement.classList.contains('style-graphite')).catch(() => {});
      await story('after it came', true);
      // A page's script is let in before the page is left: Firefox reports one that is cut off as an error.
      await page.waitForLoadState('networkidle').catch(() => {});
      // From the first paint on the next page, so there is nothing left to darken.
      await page.goto(`${BASE}/library`, { waitUntil: 'commit' });
      await page.waitForSelector('h1');
      await story('on the next page', true);
      await page.waitForLoadState('networkidle').catch(() => {});
      // Day by hand is Day, and as we drew it.
      await page.evaluate(() => localStorage.setItem('rmh-appearance-night', String(-Date.now() - 6e4)));
      await page.goto(`${BASE}/library`);
      await page.waitForTimeout(1500);
      await story('once Day is picked by hand', false);
      return wrong;
    } finally {
      await context.close();
    }
  },

  async 'a link followed, then back'(browser) {
    const { context, page, wrong } = await open(browser, VIEWS[0]);
    try {
      await page.goto(`${BASE}/services`);
      // Firefox logs an error for each of the script's parts still on its way when a page is left.
      await page.waitForLoadState('networkidle');
      const title = await page.title();
      await page.locator('a[href="/news"]').first().click();
      await page.waitForURL('**/news', { waitUntil: 'commit' });
      await page.locator('h1').first().waitFor();
      await page.waitForLoadState('networkidle');
      await page.goBack({ waitUntil: 'commit' });
      await page.waitForURL('**/services', { waitUntil: 'commit' });
      // The page that is left goes first, and the one before it comes then.
      await page
        .waitForFunction((was) => document.title === was, title, {
          timeout: 3000,
        })
        .catch(() => {});
      if ((await page.title()) !== title) wrong.push(`the title is now ${await page.title()}`);
      return wrong;
    } finally {
      await context.close();
    }
  },
};

let failed = 0;
const say = (name, wrong) => {
  if (wrong?.length) failed++;
  console.log(`${wrong ? (wrong.length ? '✗' : '✓') : '·'} ${name}${wrong ? '' : ': nothing to open here'}`);
  for (const line of new Set(wrong ?? [])) console.log(`    ${line}`);
};

for (const name of args.browser ? [args.browser] : ['chromium', 'firefox']) {
  const browser = await playwright[name].launch(
    // The whole browser, not the shell cut down for tests: that one has no app-icon badge, and dies on a member's.
    name === 'chromium' && !EXECUTABLE[name] ? { channel: 'chromium' } : { executablePath: EXECUTABLE[name] },
  );
  const jobs = paths.flatMap((path) => VIEWS.map((view) => ({ path, view })));
  await Promise.all(
    Array.from({ length: LANES }, async () => {
      for (let job = jobs.shift(); job; job = jobs.shift())
        say(`${name} ${job.view.name} ${job.path}`, await check(browser, job.path, job.view));
    }),
  );
  if (!args.page)
    for (const [title, story] of Object.entries(STORIES))
      say(`${name} ${title}`, await story(browser).catch((error) => [error.message.split('\n')[0]]));
  await browser.close();
}
console.log(failed ? `\n${failed} check(s) failed` : '\nevery check passed');
process.exit(failed ? 1 : 0);
