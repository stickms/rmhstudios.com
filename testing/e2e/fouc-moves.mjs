// ─────────────────────────────────────────────────────────────────────────────
// Moves between the site and its games and apps: no page is ever seen in the next one's clothes.
//
//   BASE_URL=http://localhost:7005 node testing/e2e/fouc-moves.mjs              # Chromium
//   … fouc-moves.mjs --browser firefox                                          # or Firefox
//   … fouc-moves.mjs --pair '/news>/altair'                                     # chosen moves
//
// `fouc.mjs` asks whether one page loads without a flash. This asks it of the way there (lib/worlds.ts, docs/fouc.md):
//
//  1. a move into another world is a page load, so the browser holds the old page until the next one's styled paint;
//  2. with a call on (`data-on-call`) the move stays in the document, and then the ground may change only once the page
//     that is left is gone.
//
// Exits 1 when a move breaks either rule. Point it at a BUILT server.
// ─────────────────────────────────────────────────────────────────────────────

/* global requestAnimationFrame, performance -- referenced only inside page.evaluate() callbacks. */
import playwright from 'playwright';
import { existsSync } from 'node:fs';

const BASE = (process.env.BASE_URL ?? 'http://localhost:7005').replace(/\/$/, '');
const args = process.argv.slice(2);
const flags = (name) => args.flatMap((arg, i) => (arg === `--${name}` ? [args[i + 1]] : []));
const browserName = flags('browser')[0] ?? 'chromium';
const PAIRS = [
  '/news>/hearthworks',
  '/hearthworks>/news',
  '/news>/games',
  '/games>/news',
  '/services>/rmh-fashion',
  '/rmh-fashion>/services',
  '/tools>/altair',
  '/hearthworks>/altair',
];
const pairs = (flags('pair').length ? flags('pair') : PAIRS).map((pair) => pair.split('>'));

const INSTALLED = '/opt/pw-browsers/chromium';
const browser = await playwright[browserName].launch({
  executablePath:
    process.env.FOUC_MOVES_BROWSER ?? (browserName === 'chromium' && existsSync(INSTALLED) ? INSTALLED : undefined),
});

async function move([from, to], onCall) {
  // A service worker would answer from an earlier run.
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, serviceWorkers: 'block' });
  try {
    const page = await context.newPage();
    const answer = await page.goto(BASE + from, { waitUntil: 'load' });
    // A page the Rust server draws has no client router: every move from it is a page load already.
    if (answer?.headers()['server-timing']?.startsWith('rust')) return null;
    await page.waitForFunction(() => window.__TSR_ROUTER__?.state.status === 'idle', null, { timeout: 20_000 });
    await page.waitForTimeout(1200);
    await page.evaluate(
      ({ to, onCall }) => {
        const root = document.documentElement;
        const ground = () =>
          `${getComputedStyle(root).backgroundColor} / ${getComputedStyle(document.body).backgroundColor}`;
        const left = document.querySelector('main') ?? document.body.querySelector('h1');
        const before = ground();
        const start = performance.now();
        window.__move = { bad: [], seen: 0 };
        const look = () => {
          const at = Math.round(performance.now() - start);
          window.__move.seen++;
          if (left?.isConnected && left.checkVisibility({ opacityProperty: true }) && ground() !== before)
            window.__move.bad.push(`${at} ms: the page that is left stands on ${ground()}, not ${before}`);
          if (at < 6000) requestAnimationFrame(look);
        };
        requestAnimationFrame(look);
        if (onCall) root.setAttribute('data-on-call', '');
        void window.__TSR_ROUTER__.navigate({ to });
      },
      { to, onCall },
    );
    // Asked from out here: in Firefox a wait inside the page is lost with the document it began in.
    const deadline = Date.now() + 20_000;
    while (new URL(page.url()).pathname !== to) {
      if (Date.now() > deadline) return [`never reached ${to}`];
      await new Promise((done) => setTimeout(done, 50));
    }
    await page.waitForLoadState('load');
    await page.waitForTimeout(onCall ? 3000 : 500);
    const watched = await page.evaluate(() => window.__move ?? null);
    if (!onCall) return watched ? ['stayed in the document: the next page has to be loaded'] : [];
    if (!watched) return ['left the document, which would end the call'];
    return watched.seen ? watched.bad.slice(0, 3) : ['no frame was seen'];
  } finally {
    await context.close();
  }
}

let failed = 0;
const jobs = pairs.flatMap((pair) => [false, true].map((onCall) => ({ pair, onCall })));
await Promise.all(
  Array.from({ length: 3 }, async () => {
    for (let job = jobs.shift(); job; job = jobs.shift()) {
      const wrong = await move(job.pair, job.onCall).catch((error) => [String(error.message).split('\n')[0]]);
      if (wrong?.length) failed++;
      console.log(
        `${wrong?.length ? '✗' : wrong ? '✓' : '· drawn by Rust:'} ${job.pair.join(' > ')}${job.onCall ? ' (on a call)' : ''}`,
      );
      for (const line of wrong ?? []) console.log(`    ${line}`);
    }
  }),
);
await browser.close();
console.log(failed ? `\n${failed} move(s) flash (${browserName})` : `\nno move flashes (${browserName})`);
process.exit(failed ? 1 : 0);
