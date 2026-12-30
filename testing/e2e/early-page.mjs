// A page whose lists are slow: its frame, title and controls are on screen while they are on their way, still blocks
// hold the lists' places, and the page takes over without a trace (`Page::early`, docs/web-rs.md "A page before its
// lists"). It puts its own Rust server in front of the running site, with every list 3 s late, and then never.
//
//   BASE_URL=http://127.0.0.1:7411 node testing/e2e/early-page.mjs [--browser firefox] [--shots <folder>]
//
// The site has to be a production build with web-rs/target/release/rmh-web in it.
import { spawn } from 'node:child_process';
import http from 'node:http';
import { parseArgs } from 'node:util';
import playwright from 'playwright';

const { values: args } = parseArgs({ options: { browser: { type: 'string' }, shots: { type: 'string' } } });
const site = new URL(process.env.BASE_URL ?? 'http://127.0.0.1:7411');
const LATE = 3000;
/** Pages whose lists only a member has: visited with a session. */
const MEMBERS = [
  '/messages',
  '/groups',
  '/messages?tab=notifications',
  '/settings',
  '/settings/appearance',
  '/settings/themes',
  '/settings/notifications',
  '/settings/content',
  '/settings/keyboard',
  '/trash',
  '/settings/blocked',
  '/settings/feedback',
  '/settings/game-assists',
  '/settings/replays',
  '/settings/cloud-saves',
  '/analytics',
  '/create/earnings',
  '/create/builds/manage',
  '/create/builds/submit',
  '/drafts',
];
const PAGES = [
  '/',
  '/news',
  '/library',
  '/communities',
  '/store',
  '/predictions',
  '/create',
  '/create/builds',
  '/create/personas',
  '/follows',
  '/explore',
  '/explore?q=type',
  '/tag/rmh',
  ...MEMBERS,
];
const VIEWS = [
  { width: 390, height: 844, style: 'daylight' },
  { width: 1440, height: 900, style: 'graphite' },
];

let broken = false;
const app = http.createServer((request, response) => {
  const list = request.url.startsWith('/api/') && !request.url.startsWith('/api/viewer');
  setTimeout(
    () => {
      if (list && broken) return response.destroy();
      const { hostname: host, port } = site;
      const { url: path, method, headers } = request;
      const onward = http.request({ host, port, path, method, headers }, (answer) => {
        response.writeHead(answer.statusCode, answer.headers);
        answer.pipe(response);
      });
      onward.on('error', () => response.destroy());
      request.pipe(onward);
    },
    list ? LATE : 0,
  );
});
await new Promise((done) => app.listen(0, '127.0.0.1', done));
/** One nobody has: a second run, or a server left behind, must not be the one that answers. */
const PORT = await new Promise((done) => {
  const spot = http.createServer().listen(0, '127.0.0.1', () => {
    const { port } = spot.address();
    spot.close(() => done(port));
  });
});
let front;
/** A new Rust server for each visit: Home and News keep their answers for everyone once they have them. */
async function serve() {
  front?.kill();
  front = spawn('web-rs/target/release/rmh-web', {
    stdio: ['ignore', 'pipe', 'ignore'],
    env: { ...process.env, PORT: String(PORT), APP_PORT: String(app.address().port), WEB_RS_MEMBERS: '1' },
  });
  await new Promise((done, fail) => {
    front.stdout.once('data', done);
    front.once('error', fail);
    front.once('exit', (code) => fail(new Error(`rmh-web ended as it started (${code})`)));
  });
}

/** A member of this site's own database, made on the first run. */
async function signIn() {
  const account = { name: 'Rust early', email: 'rust-early@example.test', password: 'rust-pages-local-only' };
  const api = await playwright.request.newContext();
  try {
    for (const way of ['sign-up', 'sign-in']) {
      const answer = await api.post(new URL(`/api/auth/${way}/email`, site).href, { data: account });
      const { cookies } = await api.storageState();
      if (answer.ok() && cookies.length) return cookies;
    }
  } finally {
    await api.dispose();
  }
  throw new Error('could not sign in; the site has to allow sign-up with an email address');
}
const session = await signIn();

const problems = [];
const check = (where, ok, what) => ok || problems.push(`${where}: ${what}`);
const base = `http://127.0.0.1:${PORT}`;

async function visit(browser, path, view) {
  await serve();
  const { style, ...viewport } = view;
  const context = await browser.newContext({ viewport });
  // Spanish by cookie: the English page is Cloudflare's to keep, and is sent whole.
  await context.addCookies(
    Object.entries({ 'rmh-lang': 'es', 'rmh-style': style }).map(([name, value]) => ({ name, value, url: base })),
  );
  await context.addInitScript(
    (kept) => Object.entries(kept).forEach(([key, value]) => localStorage.setItem(key, value)),
    {
      'rmh-lang': 'es',
      'rmh-style': style,
      'rmh-cookie-consent': 'essential',
      'rmh-lang-picked-v1': '1',
      'rmh-whatsnew-seen-calls-and-packs-v1': '1',
    },
  );
  if (MEMBERS.includes(path)) await context.addCookies(session);
  const page = await context.newPage();
  const said = [];
  page.on('pageerror', (error) => said.push(error.message));
  const started = Date.now();
  const response = await page.goto(base + path, { waitUntil: 'commit' });
  return { context, page, said, started, response };
}

const seen = () => {
  const shown = (element) => element?.checkVisibility() && element.getBoundingClientRect().height > 0;
  const main = document.querySelector('main');
  return {
    title: [...document.querySelectorAll('h1')].filter(shown).length,
    blocks: [...document.querySelectorAll('.wait')].filter(shown).length,
    busy: shown(document.querySelector('.page-wait[aria-busy]')),
    planet: Boolean(document.querySelector('.globe-nav')),
    wide: document.documentElement.scrollWidth > innerWidth,
    top: main?.querySelector('h1')?.getBoundingClientRect().top,
    left: Boolean(document.querySelector('.page-wait *')),
    arriving: document
      .getAnimations()
      .filter(
        (a) =>
          // A picture's fade as it loads is a transition, and belongs.
          a.animationName &&
          a.playState === 'running' &&
          a.effect?.target?.closest?.('.page-wait + *') &&
          Number.isFinite(a.effect.getComputedTiming().endTime),
      )
      .map((a) => `${a.animationName} on ${a.effect.target.className}`),
  };
};

for (const name of args.browser ? [args.browser] : ['chromium', 'firefox']) {
  const executablePath = process.env[`${name.toUpperCase()}_PATH`];
  const browser = await playwright[name].launch(
    // The whole browser: the shell cut down for tests has no app-icon badge, and dies on a member's.
    name === 'chromium' && !executablePath ? { channel: 'chromium' } : { executablePath },
  );
  for (const path of PAGES) {
    for (const view of VIEWS) {
      const where = `${name} ${path} ${view.width}`;
      broken = false;
      const { context, page, said, started } = await visit(browser, path, view);
      check(where, Date.now() - started < LATE, 'nothing came before the lists');
      await page
        .waitForFunction(() => document.querySelector('.wait')?.getBoundingClientRect().height > 0, null, {
          timeout: LATE,
        })
        .catch(() => {});
      const early = await page.evaluate(seen);
      check(where, early.title === 1, `${early.title} titles before the lists`);
      check(where, early.blocks > 0 && early.busy, 'no still blocks before the lists');
      check(where, early.planet, 'no navigation before the lists');
      check(where, !early.wide, 'the early page is wider than the window');
      if (args.shots)
        await page.screenshot({ path: `${args.shots}/${name}-${path.slice(1) || 'home'}-${view.width}-early.png` });
      await page.waitForLoadState('load');
      await page
        .waitForFunction(() => !document.querySelector('.page-wait *'), null, { timeout: 5000 })
        .catch(() => {});
      const late = await page.evaluate(seen);
      check(where, late.title === 1 && !late.blocks && !late.left, `the early page stayed: ${JSON.stringify(late)}`);
      check(where, Math.abs(late.top - early.top) < 2, `the title moved ${late.top - early.top}px`);
      check(where, !late.arriving.length, `ran again: ${late.arriving.join(', ')}`);
      check(where, !said.length, said.join('; '));
      await context.close();
    }
    broken = true;
    const { context, page } = await visit(browser, path, VIEWS[0]);
    await page.waitForLoadState('load');
    const again = page.locator('main a[data-slot=button]:visible').last();
    check(
      `${name} ${path} broken`,
      (await again.getAttribute('href').catch(() => null))?.replace('/es', '').replace(/^$/, '/') === path,
      'no way to try again',
    );
    check(`${name} ${path} broken`, !(await page.evaluate(seen)).blocks, 'the still blocks stayed');
    await context.close();
  }
  await browser.close();
}
front.kill();
app.close();
console.log(problems.length ? problems.join('\n') : 'every check passed');
process.exit(problems.length ? 1 : 0);
