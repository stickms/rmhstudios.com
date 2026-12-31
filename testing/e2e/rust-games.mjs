// ─────────────────────────────────────────────────────────────────────────────
// Every game drawn by Rust (web-rs/games, docs/rust-games.md), in Chromium and Firefox.
//
//   bash scripts/web-rs/machine.sh e2e chromium rust-games.mjs
//   BASE_URL=http://localhost:7005 node testing/e2e/rust-games.mjs [--browser firefox] [--game signal-forge]
//   REACT_URL=http://localhost:17431   the Node app itself, where React draws the same game: saves go both ways
//
// For each game, for a visitor and a member, at 1280 and at 390:
//   drawn     answered by the Rust server, with none of the site's sheets or script on it, and its own ground from the
//             first frame
//   starts    its WebAssembly runs and the loading frame is gone; no error, nothing missing, nothing wider than the window
//   named     every control has a name; the way back leads to /games
// Then once: in Arabic it is right to left; a site page loads nothing of a game; from /games to the game and back, no
// frame shows one with the other's ground; and when its script does not come, or is broken, the page says so.
// Then the game's own check, `web-rs/games/<id>/e2e.mjs`, if it has one.
//
// A page under another (`path` in page.json) says more in its e2e.mjs: `where(request, base)`, the address to open for
// the signed-in member (`request` has their cookies); `back`, where its way back leads if not to /games; `refused`,
// what a visitor's browser may log there.
//
// Exits 1 if anything failed, after running everything.
// ─────────────────────────────────────────────────────────────────────────────
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { parseArgs } from "node:util";
import playwright from "playwright";

const { values: args } = parseArgs({
  options: { browser: { type: "string" }, game: { type: "string" } },
});
const BASE = (process.env.BASE_URL ?? "http://localhost:7005").replace(
  /\/$/,
  "",
);
const EXECUTABLE = {
  chromium: process.env.CHROMIUM_PATH,
  firefox: process.env.FIREFOX_PATH,
};
const GAMES = new URL("../../web-rs/games/", import.meta.url);
const games = readdirSync(GAMES)
  .filter(
    (id) =>
      existsSync(new URL(`${id}/page.json`, GAMES)) &&
      (!args.game || args.game === id),
  )
  .map((id) => {
    const own = JSON.parse(readFileSync(new URL(`${id}/page.json`, GAMES), 'utf8'));
    const manifest = () => readFileSync(new URL(`../../features/${id}/feature.ts`, import.meta.url), 'utf8');
    const path = own.app?.path ?? /basePath: '([^']+)'/.exec(manifest())[1];
    // Its other addresses, but for those that name something. One that waits is React's until then, or is drawn all the
    // same to work on it (`WEB_RS_WAITING=1`, scripts/web-rs/play.ts).
    const waits = (page) => page.waits && process.env.WEB_RS_WAITING !== '1';
    const pages = own.pages ?? [];
    const more = pages.filter((page) => !waits(page) && !page.react && page.path !== path && !page.path.includes('$'));
    return {
      id,
      path,
      more: more.map((page) => page.path),
      // A ground the reader's theme gives is no one colour.
      ground: own.ground.startsWith('#') ? own.ground : null,
      back: own.back ?? own.app?.back ?? '/games',
      members: own.members ?? false,
      waits: pages.some((page) => page.path === path && waits(page)),
    };
  })
  .filter((game) => {
    if (game.waits) console.log(`     ${game.id} waits: WEB_RS_WAITING=1 opens it`);
    return !game.waits;
  });
const SIZES = [
  { width: 1280, height: 800 },
  { width: 390, height: 844 },
];

let failed = 0;
const say = (name, wrong) => {
  if (wrong.length) failed += 1;
  console.log(
    `${wrong.length ? "FAIL" : "ok  "} ${name}${wrong
      .slice(0, 6)
      .map((line) => `\n       ${line}`)
      .join("")}`,
  );
};

/** A member of this site's own database, made on the first run. */
async function signIn(who) {
  const account = {
    name: `Rust ${who}`,
    email: `rust-${who}@example.test`,
    password: "rust-pages-local-only",
  };
  const site = await playwright.request.newContext();
  try {
    for (const way of ["sign-in", "sign-up", "sign-in"]) {
      const answer = await site.post(`${BASE}/api/auth/${way}/email`, {
        data: account,
      });
      const { cookies } = await site.storageState();
      if (answer.ok() && cookies.length) return cookies;
      // Run again and again, this is what the site keeps guessers out with.
      const wait = Number(answer.headers()["x-retry-after"] ?? 0);
      if (answer.status() === 429)
        await new Promise((done) => setTimeout(done, (wait + 1) * 1000));
    }
  } finally {
    await site.dispose();
  }
  throw new Error(
    "could not sign in; the site has to allow sign-up with an email address",
  );
}

/** What says something about this machine and not about a game: the files of Team Fortress 2 itself, its items' pictures
 *  and models among them, are there only after a sync. Firefox also calls it an error that a page it hides makes no
 *  transition, and that what a page still loaded was thrown away with it (NS_BINDING_ABORTED). */
const OUTSIDE =
  /\/api\/rum|\/api\/tf2-hud\/base\/manifest\.json|\/socket\.io\/|status-ws|\/rmh(box|tube)-ws\/|\/api\/status|ERR_NAME_NOT_RESOLVED|\/vendor\/demucs\/|\/api\/client-error|\/images\/_variants\/|Skipped ViewTransition|JSHandle@object|Navigated away from page|status=2152398850|\/api\/tf2-loadout\/(icons|models)\//;

/** `refused` is what the page of a member's thing may log for a visitor. */
async function open(browser, { size = SIZES[0], cookies = [], language = 'en', refused } = {}) {
  const expected = cookies.length ? undefined : refused;
  const context = await browser.newContext({ viewport: size, serviceWorkers: 'block' });
  await context.addCookies([
    ...cookies,
    { name: "rmh-lang", value: language, url: BASE },
    { name: "rmh-style", value: "daylight", url: BASE },
  ]);
  await context.addInitScript(() => {
    localStorage.setItem("rmh-cookie-consent", "essential");
    localStorage.setItem("rmh-lang-picked-v1", "1");
    localStorage.setItem("rmh-welcome-seen-v1", "1");
    // The ground of each of the page's first frames, and what stood on them.
    const frames = (window.__frames = []);
    const look = () => {
      if (document.body) {
        const ground = getComputedStyle(
          document.documentElement,
        ).backgroundColor;
        frames.push({
          ground,
          game: Boolean(document.getElementById("play")),
          at: performance.now(),
        });
      }
      if (performance.now() < 3000) requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  context.setDefaultTimeout(8000);
  const page = await context.newPage();
  const wrong = [];
  page.on('pageerror', (error) => {
    if (!OUTSIDE.test(String(error))) wrong.push(`script: ${error}`);
  });
  page.on('console', (message) => {
    const said = `${message.location().url} ${message.text()}`;
    if (message.type() === 'error' && !OUTSIDE.test(said) && !expected?.test(said))
      wrong.push(`console: ${message.text()} ${message.location().url}`);
  });
  page.on('response', (answer) => {
    const said = `${answer.status()} ${answer.url()}`;
    if (answer.status() >= 400 && answer.url().startsWith(BASE) && !OUTSIDE.test(said) && !expected?.test(said))
      wrong.push(said);
  });
  return { context, page, wrong };
}

const started = (page) => page.waitForSelector('#play[data-started]', { state: 'attached', timeout: 8000 });
const rgb = (hex) => hex && `rgb(${[1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)).join(', ')})`;

async function page(browser, game, size, who, cookies, path = game.path) {
  const { context, page, wrong } = await open(browser, { size, cookies });
  try {
    const answer = await page.goto(BASE + path);
    if (!answer.headers()['server-timing']?.startsWith('rust')) wrong.push('React answered');
    await started(page);
    await page.waitForLoadState('networkidle');
    // A game with a scene builds it first; what is missing is said below.
    await page.waitForSelector(wayOut(game.back), { state: 'attached', timeout: 8000 }).catch(() => {});
    wrong.push(
      ...(await page.evaluate(
        ([ground, back, way]) => {
          const out = [];
          if (document.getElementById('play-wait')) out.push('the loading frame is still there');
          if (document.querySelector('link[rel=stylesheet],[data-rmh-css],[data-rmh-site],[data-rmh-planet]'))
            out.push('something of the site is on the page');
          const other = ground && window.__frames.find((frame) => frame.ground !== ground);
          if (other) out.push(`a frame at ${other.at.toFixed(0)} ms had the ground ${other.ground}`);
          const over = document.documentElement.scrollWidth - innerWidth;
          if (over > 0) out.push(`${over}px wider than the window`);
          for (const control of document.querySelectorAll('button,a[href],input,select')) {
            // A file field that a button presses is nobody's to find.
            if (control.closest('[aria-hidden=true],[hidden]')) continue;
            const says = control.getAttribute('aria-label') || control.textContent.trim() || control.title;
            if (!says && !control.labels?.length) out.push(`no name: ${control.outerHTML.slice(0, 120)}`);
          }
          if (back && !document.querySelector(way)) out.push(`no way back to ${back}`);
          // One with `data-gone` has given its place to something else.
          for (const img of document.images)
            if (img.complete && !img.naturalWidth && !('gone' in img.dataset)) out.push(`broken: ${img.src}`);
          return out;
        },
        [rgb(game.ground), path === game.path && game.back, wayOut(game.back)],
      )),
    );
  } catch (error) {
    wrong.push(String(error).split("\n")[0]);
  } finally {
    await context.close();
  }
  say(`${game.id}${path === game.path ? '' : ` ${path}`}, ${who}, ${size.width}`, wrong);
}

async function arabic(browser, game, cookies) {
  const { context, page, wrong } = await open(browser, { language: 'ar', size: SIZES[1], cookies });
  await page.goto(BASE + game.path);
  await started(page).catch(() => wrong.push("it does not start"));
  const [dir, over] = await page.evaluate(() => [
    document.documentElement.dir,
    document.documentElement.scrollWidth - innerWidth,
  ]);
  if (dir !== "rtl") wrong.push(`dir is ${dir}`);
  if (over > 0) wrong.push(`${over}px wider than the window`);
  await context.close();
  say(`${game.id}, in Arabic`, wrong);
}

/** Node sends a visitor of a page for members to sign in. */
async function turnedAway(browser, game) {
  const { context, page, wrong } = await open(browser);
  await page.goto(BASE + game.path).catch((error) => wrong.push(String(error).split('\n')[0]));
  const { pathname } = new URL(page.url());
  await context.close();
  // The page it leads to is the site's, with its own concerns.
  say(
    `${game.id}, a visitor is asked to sign in`,
    pathname === '/login' ? [] : [`a visitor is at ${pathname}`, ...wrong],
  );
}

/** The way out: a link, or the button of a game whose engine only a new document gives back. */
const wayOut = (back) => `#play a[href="${back}"], #play a[href^="${back}?"], #play [data-leave]`;

/** From the library to the game, back by the browser, and there again by the game's own link. */
async function moves(browser, game, cookies) {
  const { context, page, wrong } = await open(browser, { cookies });
  const asked = [];
  page.on("request", (request) => asked.push(request.url()));
  try {
    await page.goto(`${BASE}/games`);
    await page.waitForTimeout(1500);
    const early = asked.filter(
      (url) =>
        url.includes("/assets/rs/games/") || url.includes("/assets/rs/play/"),
    );
    if (early.length) wrong.push(`/games loads ${early.join(" ")}`);
    // A link as the library writes them.
    await page.evaluate((path) => {
      const link = Object.assign(document.createElement("a"), { href: path });
      document.body.append(link);
      link.click();
    }, game.path);
    await started(page);
    await page.waitForTimeout(400);
    const other = await page.evaluate(
      (ground) => ground && window.__frames.find((f) => f.ground !== ground),
      rgb(game.ground),
    );
    if (other) wrong.push(`on the way in, a frame had the ground ${other.ground}`);
    await page.goBack();
    await page.waitForSelector("main h1");
    if (await page.$("#play")) wrong.push("back shows the game");
    await page.goForward();
    await started(page);
    if (!game.back) return void (await context.close(), say(`${game.id}, to it and back`, wrong));
    await page.locator(wayOut(game.back)).first().click();
    // /apps is a part of the library now, and sends there.
    await page.waitForURL(({ pathname }) => pathname === game.back || pathname === '/games');
    await page.waitForSelector('main h1');
    await page.waitForTimeout(400);
    const dark = await page.evaluate((ground) => window.__frames.find((f) => f.ground === ground), rgb(game.ground));
    // The page above one of the TF2 pages is a game's as well, on the same ground.
    if (dark && !(await page.$('#play'))) wrong.push("on the way out, a frame of the site had the game's ground");
  } catch (error) {
    wrong.push(String(error).split("\n")[0]);
  }
  await context.close();
  say(`${game.id}, to it and back`, wrong);
}

async function failures(browser, game, cookies) {
  const { context, page, wrong } = await open(browser, { cookies });
  // The script never comes: the page says so by itself, with the ways on.
  await page.route("**/assets/rs/games/*.js", () => {});
  await page.goto(BASE + game.path, { waitUntil: "commit" });
  const late = page.locator('.play-late a[href="/games"]');
  await late
    .waitFor({ state: "visible", timeout: 14_000 })
    .catch(() => wrong.push("slow, and it says nothing"));
  await page.unroute("**/assets/rs/games/*.js");
  wrong.length = Math.min(
    wrong.length,
    wrong.filter((line) => line.startsWith("slow")).length,
  );
  // The game is broken.
  await page.route("**/assets/rs/games/*.wasm", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/wasm",
      body: "nothing",
    }),
  );
  await page.goto(BASE + game.path);
  const said = page.locator("[role=alert] a");
  await said
    .first()
    .waitFor({ state: "visible", timeout: 5000 })
    .catch(() => wrong.push("broken, and it says nothing"));
  await context.close();
  say(
    `${game.id}, when it does not come`,
    wrong.filter((line) => /says nothing/.test(line)),
  );
}

for (const name of args.browser ? [args.browser] : ["chromium", "firefox"]) {
  const browser = await playwright[name].launch({
    executablePath: EXECUTABLE[name],
    headless: name === "chromium",
  });
  console.log(`\n${name} ${browser.version()}`);
  const member = await signIn("games");
  for (const game of games) {
    const as = game.members ? member : [];
    const both = (size, path) => [
      ...(game.members ? [] : [page(browser, game, size, 'a visitor', [], path)]),
      page(browser, game, size, 'a member', member, path),
    ];
    await Promise.all([
      ...SIZES.flatMap((size) => both(size)),
      ...(game.members ? [turnedAway(browser, game)] : []),
      arabic(browser, game, as),
    ]);
    for (const path of game.more) await Promise.all(SIZES.flatMap((size) => both(size, path)));
    await Promise.all([moves(browser, game, as), failures(browser, game, as)]);
    const own = new URL(`${game.id}/e2e.mjs`, GAMES);
    if (existsSync(own)) {
      const { default: checks } = await import(own);
      const react = process.env.REACT_URL?.replace(/\/$/, "");
      for (const [what, check] of Object.entries(checks)) {
        const opened = await open(browser, { cookies: member });
        try {
          await check({
            ...opened,
            open: () => opened.context.newPage(),
            started,
            base: BASE,
            react,
            game,
          });
        } catch (error) {
          opened.wrong.push(
            String(error.stack ?? error)
              .split("\n")
              .slice(0, 3)
              .join(" "),
          );
        }
        await opened.context.close();
        say(`${game.id}, ${what}`, opened.wrong);
      }
    }
  }
  await browser.close();
}
console.log(failed ? `\n${failed} failed` : "\nall well");
process.exit(failed ? 1 : 0);
