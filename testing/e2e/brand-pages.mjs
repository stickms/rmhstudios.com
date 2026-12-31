// ─────────────────────────────────────────────────────────────────────────────
// The brand sites in Rust (web-rs/sites/, docs/web-rs.md), in Chromium and Firefox. rust-pages.mjs covers the site's
// own pages; these are whole documents of their own, each with its site's script.
//
//   BASE_URL=http://localhost:7005 node testing/e2e/brand-pages.mjs
//   … --browser firefox          # one browser; both by default
//   … --site cars,fashion        # some sites; all of SITES by default
//   CHROMIUM_PATH=… FIREFOX_PATH=…
//
// Each page at 1280 and at 390: answered 200, one visible h1, its site's script loaded, no script or console error, no
// failed request, no broken picture, nothing wider than the window. Then per site: the menu takes focus, holds the page
// behind it and gives focus back on Escape; and what draws with WebGL draws.
//
// Exits 1 if anything failed, after running everything.
// ─────────────────────────────────────────────────────────────────────────────
import { parseArgs } from 'node:util';
import playwright from 'playwright';

/** `pages` under `root`; a `:first` part is the first link to a page under its parent. */
const SITES = {
  cars: {
    root: '/rmh-cars',
    pages: ['', '/models', '/models/:first', '/rideshare', '/fares', '/safety', '/ownership', '/heritage'],
    menu: ['.rmhc-nav-toggle', '#rmhc-menu'],
    canvas: ['/models', '.rmhcar-stage canvas'],
  },
  fashion: {
    root: '/rmh-fashion',
    pages: ['', '/maison', '/collections', '/collections/:first', '/atelier', '/studio', '/lookbook', '/appointments'],
    menu: ['.fx-toggle', '#rmhf-menu'],
    canvas: ['/atelier', '.vfx-mom-stage canvas'],
  },
  rebar: {
    root: '/rebar-rutabaga',
    pages: ['', '/menu', '/menu/:first', '/kitchen', '/rooms', '/private-dining', '/cellar', '/house', '/visit', '/reservations'],
    menu: ['.rrx-toggle', '#rrx-menu'],
    canvas: ['', '.rp-hall-live canvas'],
  },
};

const { values: args } = parseArgs({ options: { browser: { type: 'string' }, site: { type: 'string' } } });
const BASE = (process.env.BASE_URL ?? 'http://localhost:7005').replace(/\/$/, '');
const EXECUTABLE = { chromium: process.env.CHROMIUM_PATH, firefox: process.env.FIREFOX_PATH };
const failures = [];
const check = (ok, what) => {
  if (!ok) failures.push(what);
};

async function open(browser, path, width) {
  const context = await browser.newContext({ viewport: { width, height: 844 } });
  const page = await context.newPage();
  const errors = [];
  const scripts = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => message.type() === 'error' && errors.push(message.text()));
  page.on('requestfailed', (request) => errors.push(`failed: ${request.url()}`));
  page.on('response', (response) => {
    if (response.status() >= 400) errors.push(`${response.status()} ${response.url()}`);
    if (response.url().includes('/assets/rs/sites/')) scripts.push(response.url());
  });
  const answer = await page.goto(BASE + path, { waitUntil: 'load' });
  await page.waitForLoadState('networkidle');
  return { context, page, errors, scripts, status: answer.status() };
}

async function address(path) {
  if (!path.endsWith('/:first')) return path;
  const parent = path.slice(0, -'/:first'.length);
  const html = await (await fetch(BASE + parent)).text();
  const found = new RegExp(`href="(${parent}/[^"#?]+)"`).exec(html);
  if (!found) throw new Error(`no link under ${parent}`);
  return found[1];
}

async function lookAt(browser, site, id, path, width, label) {
  const { context, page, errors, scripts, status } = await open(browser, path, width);
  // Everything that waits to be seen.
  const height = await page.evaluate(() => document.documentElement.scrollHeight);
  for (let y = 0; y < height; y += 600) {
    await page.evaluate((to) => window.scrollTo(0, to), y);
    await page.waitForTimeout(60);
  }
  const seen = await page.evaluate(() => ({
    h1: [...document.querySelectorAll('h1')].filter((h) => h.getClientRects().length).length,
    wide: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    broken: [...document.images].filter((i) => i.complete && !i.naturalWidth && i.currentSrc).map((i) => i.src),
  }));
  check(status === 200, `${label}: answered ${status}`);
  check(seen.h1 === 1, `${label}: ${seen.h1} visible h1`);
  check(seen.wide <= 0, `${label}: ${seen.wide}px wider than the window`);
  check(!seen.broken.length, `${label}: broken pictures ${seen.broken.join(' ')}`);
  check(scripts.some((url) => url.includes(`/sites/${id}-`)), `${label}: the site's script was not loaded`);
  check(!errors.length, `${label}: ${[...new Set(errors)].slice(0, 3).join(' | ')}`);
  await context.close();
}

async function menu(browser, site, label) {
  const [toggle, panel] = site.menu;
  const { context, page } = await open(browser, site.root, 390);
  await page.click(toggle);
  const open_ = await page.evaluate(
    (selector) => ({
      focus: Boolean(document.activeElement?.closest(selector)),
      inert: Boolean(document.querySelector('main[inert]')),
    }),
    panel,
  );
  check(await page.locator(panel).isVisible(), `${label}: the menu did not open`);
  check(open_.focus && open_.inert, `${label}: the open menu has no focus or does not hold the page behind`);
  await page.keyboard.press('Escape');
  check(!(await page.locator(panel).isVisible()), `${label}: Escape did not close the menu`);
  const back = await page.evaluate((selector) => document.activeElement?.matches(selector), toggle);
  check(back, `${label}: focus did not come back to the menu button`);
  await context.close();
}

async function draws(browser, site, label) {
  const [path, canvas] = site.canvas;
  const { context, page, errors } = await open(browser, site.root + path, 1280);
  const height = await page.evaluate(() => document.documentElement.scrollHeight);
  for (let y = 0; y < height && !(await page.locator(canvas).count()); y += 500) {
    await page.evaluate((to) => window.scrollTo(0, to), y);
    await page.waitForTimeout(150);
  }
  check((await page.locator(canvas).count()) === 1, `${label}: no ${canvas}`);
  check(!errors.length, `${label}: ${errors.slice(0, 3).join(' | ')}`);
  await context.close();
}

const ids = args.site ? args.site.split(',') : Object.keys(SITES);
for (const name of args.browser ? [args.browser] : ['chromium', 'firefox']) {
  const browser = await playwright[name].launch({
    executablePath: EXECUTABLE[name] || undefined,
    // Firefox has WebGL only with a display.
    headless: name !== 'firefox' || !process.env.DISPLAY,
    args: name === 'chromium' ? ['--use-gl=swiftshader', '--enable-unsafe-swiftshader'] : [],
  });
  for (const id of ids) {
    const site = SITES[id];
    if (!site) throw new Error(`no such site: ${id}`);
    for (const page of site.pages) {
      const path = await address(site.root + page);
      for (const width of [1280, 390]) await lookAt(browser, site, id, path, width, `${name} ${path} ${width}`);
    }
    await menu(browser, site, `${name} ${site.root} menu`);
    await draws(browser, site, `${name} ${site.root}${site.canvas[0]}`);
    console.log(`${name} ${id}: looked at`);
  }
  await browser.close();
}
for (const failure of failures) console.log(`FAIL ${failure}`);
console.log(failures.length ? `${failures.length} failed` : 'all passed');
process.exit(failures.length ? 1 : 0);
