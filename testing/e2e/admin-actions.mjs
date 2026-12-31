#!/usr/bin/env node
/**
 * Every action of the admin desk, pressed by an admin in Chromium, with the row it changed and the audit log looked at:
 *
 *   node testing/e2e/admin-actions.mjs [area ...] [--url http://127.0.0.1:7431] [--shots <folder>]
 *
 * Each file of `admin-actions/` is an area: it seeds its own rows, presses, checks, and everything it seeded is removed
 * again. Run `admin-desk.mjs` once first (it makes the admin and member accounts). `DATABASE_URL` is the site's own
 * database. Exits 1 when anything differs.
 *
 * `alarms` needs an app that was started (`machine.sh app`) with the address and secret of the watchdog it plays:
 * ONCALL_URL=http://127.0.0.1:7499 ONCALL_SIGNING_SECRET=e2e-oncall-secret-e2e-oncall-secret-0000
 */
import { readdirSync, readFileSync } from 'node:fs';
import pg from 'pg';
import playwright from 'playwright';

const args = process.argv.slice(2);
const flag = (name, or) => (args.includes(name) ? args[args.indexOf(name) + 1] : or);
const BASE = flag('--url', 'http://127.0.0.1:7431');
const SHOTS = flag('--shots');
const wanted = args.filter((a, i) => !a.startsWith('--') && !args[i - 1]?.startsWith('--'));

const NOTES_SEEN = /WHATS_NEW_SEEN: &str = "([^"]+)"/.exec(
  readFileSync('web-rs/crates/ui/src/browser/mod.rs', 'utf8'),
)?.[1];

const db = new pg.Client({ connectionString: process.env.DATABASE_URL });
await db.connect();

const PASSWORD = 'rust-pages-local-only';
async function cookiesOf(email) {
  const site = await playwright.request.newContext();
  const answer = await site.post(`${BASE}/api/auth/sign-in/email`, { data: { email, password: PASSWORD } });
  if (!answer.ok()) throw new Error(`sign-in ${email}: ${answer.status()} ${await answer.text()}`);
  const { cookies } = await site.storageState();
  await site.put(`${BASE}/api/preferences/appearance`, { data: { style: 'default' }, headers: { origin: BASE } });
  await site.dispose();
  return cookies;
}
const idOf = async (email) => (await db.query('select id from "user" where email = $1', [email])).rows[0].id;
const adminId = await idOf('desk-admin@example.test');
const memberId = await idOf('desk-member@example.test');
const cookies = await cookiesOf('desk-admin@example.test');

const browser = await playwright.chromium.launch({
  executablePath: process.env.BROWSER_PATH ?? '/opt/pw-browsers/chromium',
});

const failures = [];
let passed = 0;

async function open(width) {
  const context = await browser.newContext({
    viewport: { width, height: width < 600 ? 844 : 800 },
    serviceWorkers: 'block',
    reducedMotion: 'reduce',
  });
  await context.addCookies(cookies);
  await context.addInitScript((seen) => {
    if (seen) localStorage.setItem(seen, '1');
    for (const k of ['rmh-lang-picked-v1', 'rmh-welcome-seen-v1']) localStorage.setItem(k, '1');
    localStorage.setItem('rmh-style', 'default');
    localStorage.setItem('rmh-cookie-consent', 'essential');
  }, NOTES_SEEN);
  const page = await context.newPage();
  page.setDefaultTimeout(8000);
  return page;
}

function harness(area, page, cleanups) {
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const run = `${area}-${Date.now().toString(36)}`;
  let counter = 0;
  const h = {
    BASE,
    db,
    page,
    adminId,
    memberId,
    /** A name no other area or run uses. */
    id: (what = 'row') => `e2e-${run}-${what}-${++counter}`,
    /** A very long unbroken-and-broken name, to see what it does to a layout. */
    long: (what) => `${what} ${'Verylongunbrokenname'.repeat(4)} and then ${'many ordinary words '.repeat(6)}`.trim(),
    sql: async (text, params) => (await db.query(text, params)).rows,
    one: async (text, params) => (await db.query(text, params)).rows[0],
    /** Run after the area, last first. */
    cleanup: (text, params) => cleanups.push([text, params]),
    async go(path) {
      await page.goto(BASE + path, { waitUntil: 'load' });
      await page.locator('[data-desk]').waitFor();
      // The desk's script is fetched after the page.
      await page.waitForTimeout(900);
    },
    async see(what, fn) {
      errors.length = 0;
      try {
        await fn();
        if (errors.length) throw new Error(`script error: ${errors[0]}`);
        passed++;
        console.log(`ok   ${area}: ${what}`);
      } catch (error) {
        const said = error.message.split('\n').slice(0, 3).join(' ').slice(0, 300);
        failures.push(`${area}: ${what}: ${said}`);
        console.log(`FAIL ${area}: ${what}: ${said}`);
        await page.keyboard.press('Escape').catch(() => {});
      }
    },
    assert(truth, said) {
      if (!truth) throw new Error(said);
    },
    equal(got, wanted, what = 'value') {
      if (JSON.stringify(got) !== JSON.stringify(wanted))
        throw new Error(`${what}: got ${JSON.stringify(got)}, wanted ${JSON.stringify(wanted)}`);
    },
    /** The row, card or list item of the desk that holds `text`. */
    row: (text) => page.locator('.dk-rows > li, .dk-table tbody tr').filter({ hasText: text }).first(),
    button: (name, within = page) => within.getByRole('button', { name, exact: true }),
    /** The open dialog of a question. */
    dialog: () => page.getByRole('dialog').last(),
    /** Agrees to the question that is up, typing `word` first when it asks for one. */
    async yes(word) {
      const dialog = h.dialog();
      await dialog.waitFor();
      if (word !== undefined) await dialog.locator('input').fill(word);
      await dialog.locator('[data-act=yes], button[type=submit], form button').last().click();
      await dialog.waitFor({ state: 'detached' });
    },
    /** A toast saying `text` (a string or a RegExp). */
    async said(text) {
      await page
        .locator('[data-sonner-toast], [data-slot=toast], [role=status], [role=alert]')
        .filter({ hasText: text })
        .first()
        .waitFor();
    },
    /** The admin audit rows since `since` whose action starts with `action`. */
    async audit(action, since) {
      return h.sql(
        'select action, "targetType", "targetId", detail from admin_audit_log where "adminId" = $1 and action like $2 and "createdAt" >= $3 order by "createdAt" desc',
        [adminId, `${action}%`, since],
      );
    },
    /** The database's own clock, for `audit`. */
    now: async () => (await h.one("select (now() at time zone 'utc') - interval '1 second' as at")).at,
    async shot(name, width = 1280) {
      if (!SHOTS) return;
      const was = page.viewportSize();
      await page.setViewportSize({ width, height: width < 600 ? 844 : 800 });
      await page.waitForTimeout(300);
      await page.screenshot({ path: `${SHOTS}/${area}-${name}-${width}.png`, fullPage: true });
      const wide = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
      await page.setViewportSize(was);
      if (wide > 1) throw new Error(`${name} at ${width}: ${wide}px wider than the window`);
    },
  };
  return h;
}

const areas = readdirSync('testing/e2e/admin-actions')
  .filter((f) => f.endsWith('.mjs'))
  .map((f) => f.slice(0, -4))
  .filter((a) => !wanted.length || wanted.includes(a));

for (const area of areas) {
  const page = await open(1280);
  const cleanups = [];
  try {
    const { default: test } = await import(`./admin-actions/${area}.mjs`);
    await test(harness(area, page, cleanups));
  } catch (error) {
    failures.push(`${area}: stopped: ${error.message.slice(0, 300)}`);
    console.log(`FAIL ${area}: stopped: ${error.stack?.slice(0, 600)}`);
  } finally {
    for (const [text, params] of cleanups.reverse()) {
      await db.query(text, params).catch((e) => console.log(`cleanup ${area}: ${e.message}`));
    }
    await page.context().close();
  }
}
await browser.close();
await db.end();
console.log(`${passed} passed, ${failures.length} failed`);
process.exit(failures.length ? 1 : 0);
