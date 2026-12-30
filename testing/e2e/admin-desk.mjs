#!/usr/bin/env node
/**
 * The admin area in a real browser against a built server:
 *
 *   node testing/e2e/admin-desk.mjs [--url http://127.0.0.1:7431] [--browser chromium|firefox] [--shots <folder>]
 *
 *  - no admin address gives a visitor or a member anything of the desk, and Rust answers them none of it;
 *  - an admin gets every page Rust draws: no errors, nothing wider than the window, at both widths and editions.
 *
 * `DATABASE_URL` is the site's own database, where the admin's account is made one. Exits 1 when anything differs.
 */
import { readdirSync, readFileSync } from "node:fs";
import pg from "pg";
import playwright from "playwright";

const arg = (name, or) =>
  process.argv.includes(name)
    ? process.argv[process.argv.indexOf(name) + 1]
    : or;
const BASE = arg("--url", "http://127.0.0.1:7431");
const kind = arg("--browser", "chromium");
const shots = arg("--shots");
const only = arg("--only");
/** The current release notes' "seen" mark: their dialog would stand over the page. */
const NOTES_SEEN = /WHATS_NEW_SEEN: &str = "([^"]+)"/.exec(
  readFileSync("web-rs/crates/ui/src/browser/mod.rs", "utf8"),
)?.[1];

/** Every admin address React knows, a parameter filled with a word nothing has. */
const files = readdirSync("app/routes/_site/admin", { recursive: true }).filter(
  (f) => f.endsWith(".tsx"),
);
const ALL = files
  .filter((f) => f !== "route.tsx")
  .map((f) =>
    `/admin/${f
      .replace(/\.tsx$/, "")
      .replace(/(^|\/)index$/, "")
      .replace(/\$\w+/g, "x")}`.replace(/\/$/, ""),
  );
const RUST = [
  ...readFileSync("web-rs/crates/ui/src/pages/mod.rs", "utf8").matchAll(
    /path: "(\/admin[^"]*)"/g,
  ),
]
  .map((m) => m[1])
  .filter((path) => !path.includes(":") && (!only || path === only));

async function signIn(who, admin) {
  const account = {
    name: `Desk ${who}`,
    email: `desk-${who}@example.test`,
    password: "rust-pages-local-only",
  };
  const site = await playwright.request.newContext();
  try {
    for (const way of ["sign-up", "sign-in"]) {
      const answer = await site.post(`${BASE}/api/auth/${way}/email`, {
        data: account,
      });
      if (!answer.ok() || !(await site.storageState()).cookies.length) continue;
      if (admin) {
        const db = new pg.Client({
          connectionString: process.env.DATABASE_URL,
        });
        await db.connect();
        await db.query('update "user" set "isAdmin" = true where email = $1', [
          account.email,
        ]);
        await db.end();
      }
      // Signed in again, so that the session is read with what the account now is.
      await site.post(`${BASE}/api/auth/sign-in/email`, { data: account });
      return (await site.storageState()).cookies;
    }
  } finally {
    await site.dispose();
  }
  throw new Error("could not sign in");
}

const failures = [];
const fail = (what) => (failures.push(what), console.log(`FAIL ${what}`));

const admin = await signIn("admin", true);
const member = await signIn("member", false);

for (const [who, cookies] of [
  ["a visitor", []],
  ["a member", member],
]) {
  const site = await playwright.request.newContext({
    storageState: { cookies, origins: [] },
  });
  for (const path of ALL) {
    const answer = await site.get(BASE + path, { maxRedirects: 0 });
    const text = await answer.text();
    if ((answer.headers()["server-timing"] ?? "").includes("rust"))
      fail(`${path}: Rust answered ${who}`);
    if (/data-desk=|class="dk[ "-]/.test(text))
      fail(`${path}: ${who} got the desk`);
    if (answer.status() === 200 && /Waiting for you|All admin pages/.test(text))
      fail(`${path}: ${who} read admin words`);
  }
  await site.dispose();
  console.log(`${ALL.length} admin addresses refuse ${who}`);
}

const executablePath =
  process.env.BROWSER_PATH ??
  (kind === "firefox" ? process.env.FIREFOX_PATH : undefined);
const browser = await playwright[kind].launch({
  ...(executablePath && { executablePath }),
});
const VIEWS = [
  { width: 1280, height: 800, style: "default", locale: "en" },
  { width: 390, height: 844, style: "graphite", locale: "en" },
  { width: 1280, height: 800, style: "graphite", locale: "en" },
  { width: 390, height: 844, style: "default", locale: "ar" },
];
for (const view of VIEWS) {
  // A signed-in reader's edition is the account's.
  {
    const site = await playwright.request.newContext({
      storageState: { cookies: admin, origins: [] },
    });
    await site.put(`${BASE}/api/preferences/appearance`, {
      data: { style: view.style },
      headers: { origin: BASE },
    });
    await site.dispose();
  }
  const context = await browser.newContext({
    viewport: view,
    serviceWorkers: "block",
    reducedMotion: "reduce",
  });
  await context.addCookies([
    ...admin,
    ...Object.entries({ "rmh-style": view.style, "rmh-lang": view.locale }).map(
      ([name, value]) => ({ name, value, url: BASE }),
    ),
  ]);
  await context.addInitScript((seen) => {
    if (seen) localStorage.setItem(seen, "1");
    for (const [k, v] of Object.entries({
      "rmh-lang-picked-v1": "1",
      "rmh-welcome-seen-v1": "1",
      "rmh-cookie-consent": "essential",
    }))
      localStorage.setItem(k, v);
  }, NOTES_SEEN);
  const page = await context.newPage();
  let errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on(
    "console",
    (m) =>
      m.type() === "error" &&
      !/rum|socket\.io|status|ERR_|favicon|Skipped ViewTransition/.test(
        m.text(),
      ) &&
      errors.push(m.text()),
  );
  for (const path of RUST) {
    errors = [];
    const at = `${path} at ${view.width} ${view.style} ${view.locale}`;
    const answer = await page.goto(BASE + path, { waitUntil: "load" });
    if (answer.status() !== 200) fail(`${at}: ${answer.status()}`);
    if (!(answer.headers()["server-timing"] ?? "").includes("rust"))
      fail(`${at}: React drew it`);
    await page.waitForTimeout(700);
    if (!(await page.locator("[data-desk]").count())) fail(`${at}: no desk`);
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    if (wide > 1) fail(`${at}: ${wide}px wider than the window`);
    if (await page.locator(".dk-empty[role=alert]").count())
      fail(`${at}: an answer did not load`);
    if (errors.length) fail(`${at}: ${errors.join(" | ").slice(0, 400)}`);
    if (shots) {
      const name = `${path.slice(1).replace(/\//g, "-")}-${view.width}-${view.style}-${view.locale}.png`;
      await page.screenshot({ path: `${shots}/${name}` });
    }
  }
  await context.close();
}
// ── Every control of the desk, pressed once ──
{
  const db = new pg.Client({ connectionString: process.env.DATABASE_URL });
  await db.connect();
  const id = `desk-${Date.now()}`;
  await db.query(
    `insert into user_strike (id, "userId", "adminId", reason, "appealStatus", "appealText", "appealedAt")
     select $1, m.id, a.id, 'desk check', 'PENDING', 'please look again', now() from "user" m, "user" a
     where m.email = 'desk-member@example.test' and a.email = 'desk-admin@example.test'`,
    [id],
  );
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    serviceWorkers: "block",
  });
  await context.addCookies(admin);
  await context.addInitScript((seen) => {
    if (seen) localStorage.setItem(seen, "1");
    for (const k of ["rmh-lang-picked-v1", "rmh-welcome-seen-v1"])
      localStorage.setItem(k, "1");
    localStorage.setItem("rmh-cookie-consent", "essential");
  }, NOTES_SEEN);
  const page = await context.newPage();
  const loads = [];
  page.on(
    "request",
    (r) => r.resourceType() === "document" && loads.push(r.url()),
  );
  const see = async (what, run) => {
    try {
      await run();
      console.log(`ok   ${what}`);
    } catch (error) {
      fail(`${what}: ${error.message.split("\n")[0]}`);
    }
  };
  await page.goto(`${BASE}/admin`);
  await page.waitForTimeout(800);
  await see('"." goes to the index search, which sifts it', async () => {
    await page.locator("body").press(".");
    await page.keyboard.type("audit");
    await page
      .locator(".dk-groups li:not([hidden])")
      .first()
      .waitFor({ timeout: 3000 });
    if ((await page.locator(".dk-groups li:not([hidden])").count()) !== 1)
      throw new Error("not one page left");
  });
  await see(
    "Enter opens the page found, without loading a document",
    async () => {
      const had = loads.length;
      if (process.env.DEBUG_DESK) {
        await page.evaluate(() =>
          window.addEventListener("keydown", (e) =>
            console.log(
              "KEY",
              e.key,
              e.defaultPrevented,
              document.activeElement?.outerHTML?.slice(0, 80),
              document
                .querySelector(".dk-groups li:not([hidden]) a")
                ?.getAttribute("href"),
            ),
          ),
        );
        page.on("console", (m) => console.log(m.text()));
      }
      await page.keyboard.press("Enter");
      await page.waitForURL(`${BASE}/admin/audit`, { timeout: 5000 });
      await page
        .locator('.dk h1:has-text("Audit Log")')
        .waitFor({ timeout: 5000 });
      if (loads.length !== had) throw new Error("a document was loaded");
    },
  );
  await see("a filter is the address", async () => {
    await page.locator("input[name=action]").fill("nothing.at.all");
    await page.locator(".dk-filters button[type=submit]").click();
    await page.waitForURL(/action=nothing/, { timeout: 5000 });
    await page.locator(".dk-empty").waitFor({ timeout: 5000 });
  });
  await see(
    "an appeal is upheld with its note, and leaves the queue",
    async () => {
      await page.goto(`${BASE}/admin/appeals`);
      await page.waitForTimeout(1200);
      const row = page
        .locator(".dk-rows > li")
        .filter({ hasText: "desk check" })
        .first();
      await row.locator("textarea").fill("seen by the desk check");
      await row.getByRole("button", { name: "Uphold strike" }).click();
      await page.getByText("Strike upheld.").waitFor({ timeout: 8000 });
      await row.waitFor({ state: "detached", timeout: 8000 });
      const { rows } = await db.query(
        'select "appealStatus", "appealNote" from user_strike where id = $1',
        [id],
      );
      if (
        rows[0]?.appealStatus !== "UPHELD" ||
        rows[0]?.appealNote !== "seen by the desk check"
      )
        throw new Error("not saved");
    },
  );
  await see("a tab is a link, and the decided appeal is under it", async () => {
    await page.locator('.dk-tabs a:has-text("Upheld")').click();
    await page.waitForURL(/view=UPHELD/, { timeout: 5000 });
    await page.getByText("seen by the desk check").waitFor({ timeout: 5000 });
  });
  await see("the audit log names it, and its table sorts", async () => {
    await page.goto(`${BASE}/admin/audit`);
    await page.waitForTimeout(1200);
    await page.locator('.dk-table th button:has-text("Action")').click();
    await page.locator("th[aria-sort=ascending]").waitFor({ timeout: 3000 });
  });
  await db.query("delete from user_strike where id = $1", [id]);
  await db.end();
  await context.close();
}
await browser.close();
console.log(
  failures.length
    ? `${failures.length} failures`
    : `${RUST.length} desk pages are whole`,
);
process.exit(failures.length ? 1 : 0);
