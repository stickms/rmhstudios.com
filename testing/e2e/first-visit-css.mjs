// A first visit gets only the styles its page can use (docs/critical-css.md). Opens pages twice, once with no more than
// those and once with the whole stylesheets, and compares the computed style of every element.
//
//   BASE_URL=http://127.0.0.1:7431 node testing/e2e/first-visit-css.mjs             # a few of each kind
//   … --page /library
import { chromium } from "playwright";

const BASE = process.env.BASE_URL ?? "http://127.0.0.1:7431";
const only = process.argv.includes("--page")
  ? [process.argv[process.argv.indexOf("--page") + 1]]
  : null;
const PAGES = only ?? [
  ...[
    "/",
    "/library",
    "/login",
    "/games",
    "/news",
    "/blog",
    "/apps",
    "/roadmap",
    "/services",
    "/ventures",
    "/search",
  ],
  ...[
    "/toolbox",
    "/communities",
    "/leaderboards",
    "/about",
    "/privacy",
    "/quotes",
    "/signup",
    "/store",
    "/ar/library",
  ],
];

/** Every element's computed style, and that of what CSS puts before and after it. */
const styles = () => {
  // A lazy picture may or may not have been tried yet (`lib/media-reveal.ts`).
  for (const img of document.images) img.setAttribute("data-loaded", "");
  // One page may have finished a movement that the other is still in. Cancelled, neither shows it. That the steps of each
  // are there is asked below.
  for (const animation of document.getAnimations()) animation.cancel();
  const steps = new Set();
  const read = (rules) => {
    for (const rule of rules) {
      if (rule instanceof CSSKeyframesRule) steps.add(rule.name);
      else if (rule.cssRules?.length) read(rule.cssRules);
    }
  };
  for (const sheet of document.styleSheets) {
    if (sheet.media.mediaText === "print") continue;
    try {
      read(sheet.cssRules);
    } catch {
      // A sheet this check refused can't be read.
    }
  }
  return [...document.querySelectorAll("html, body, body *")]
    .filter((el) => !el.matches("script, style, template"))
    .map((el) => {
      const of = [null, "::before", "::after"].map((part) => {
        const style = getComputedStyle(el, part);
        if (part && style.content === "none") return "";
        const moves = style.animationName
          .split(", ")
          .filter((name) => name !== "none");
        return [...style]
          .map((name) => `${name}:${style.getPropertyValue(name)}`)
          .concat(moves.map((name) => `@keyframes ${name}:${steps.has(name)}`))
          .sort()
          .join("\n");
      });
      return {
        el: `${el.localName}.${el.getAttribute("class") ?? ""}`.slice(0, 120),
        of,
      };
    });
};

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || undefined,
});
let failed = 0;

async function open(path, whole, view) {
  const context = await browser.newContext({
    ...view,
    reducedMotion: "reduce",
  });
  const page = await context.newPage();
  // No script but the page's own inline ones: what is compared is the document as it first paints.
  await page.route(/\/(assets|islands)\/.*\.(js|wasm)(\?|$)/, (route) =>
    route.abort(),
  );
  // A picture changes its own style when it comes in.
  await page.route("**/*", (route) =>
    ["image", "media"].includes(route.request().resourceType())
      ? route.abort()
      : route.fallback(),
  );
  let sheets = 0;
  if (!whole) await page.route(/\/assets\/.*\.css$/, (route) => route.abort());
  else {
    // The same document, with its deferred sheets in place of its parts.
    await page.route(`${BASE}${path}`, async (route) => {
      const answer = await route.fetch();
      const html = (await answer.text()).replace(
        /<style data-rmh-css="([^"]+)">[\s\S]*?<\/style><link media="print" data-rmh-defer=""(?: data-rmh-part="")? /g,
        () => (sheets++, "<link "),
      );
      await route.fulfill({ response: answer, body: html });
    });
  }
  await page.goto(BASE + path, { waitUntil: "load" });
  // Every face, asked for or not: a line of text has another height until its own one is in.
  await page.evaluate(() =>
    Promise.allSettled([...document.fonts].map((face) => face.load())),
  );
  const parts = whole
    ? sheets
    : await page.locator("link[data-rmh-part]").count();
  const all = await page.evaluate(styles);
  await context.close();
  return { all, parts };
}

async function compare(path, view) {
  const [part, whole] = await Promise.all([
    open(path, false, view),
    open(path, true, view),
  ]);
  const wrong = [];
  if (part.all.length !== whole.all.length)
    wrong.push(`${part.all.length} elements against ${whole.all.length}`);
  part.all.forEach((one, i) => {
    const other = whole.all[i];
    if (!other || one.of.join() === other.of.join()) return;
    const [a, b] = [one, other].map((side) => side.of.join("\n").split("\n"));
    const [mine, theirs] = [
      a.filter((rule) => !b.includes(rule)),
      b.filter((rule) => !a.includes(rule)),
    ];
    wrong.push(`${one.el}: ${mine.slice(0, 3)} against ${theirs.slice(0, 3)}`);
  });
  return { part, wrong };
}

async function check(path) {
  for (const view of [
    { viewport: { width: 390, height: 844 }, colorScheme: "light" },
    { viewport: { width: 1280, height: 800 }, colorScheme: "dark" },
  ]) {
    let found = await compare(path, view);
    // Chromium gives the same page's line of DM Mono 13px on one load and 14px on the next. What a missing rule changes
    // is there every time.
    for (let again = 0; found.wrong.length && again < 3; again++)
      found = await compare(path, view);
    const { part, wrong } = found;
    if (!part.parts) {
      console.log(`--   ${path}  no script, so its stylesheets are linked`);
      return;
    }
    if (wrong.length) failed++;
    console.log(
      `${wrong.length ? "FAIL" : "ok  "} ${path} ${view.viewport.width}  ${part.all.length} elements`,
    );
    for (const line of wrong.slice(0, 6)) console.log(`    ${line}`);
  }
}

const waiting = [...PAGES];
await Promise.all(
  Array.from({ length: 3 }, async () => {
    while (waiting.length) await check(waiting.shift());
  }),
);
await browser.close();
console.log(failed ? `${failed} check(s) failed` : "every check passed");
process.exit(failed ? 1 : 0);
