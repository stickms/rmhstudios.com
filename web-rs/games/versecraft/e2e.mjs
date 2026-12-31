/** What only a browser can say of Versecraft (`testing/e2e/rust-games.mjs`). The member is one for all checks. */

const SAVE = '/api/versecraft/save';
/** A generated world is waited for this long before the game makes its own. */
const WRITER = 70_000;

const stored = (page) =>
  page.waitForResponse((a) => a.url().endsWith(SAVE) && a.request().method() === 'POST' && a.ok(), {
    timeout: WRITER,
  });

/** The dialogue box, which has the same classes on both pages, once its line is written. */
async function line(page) {
  const box = page.locator('.cursor-pointer .max-w-4xl.rounded-lg').first();
  await box.waitFor({ timeout: WRITER });
  await page.waitForFunction(() => !document.querySelector('.cursor-pointer .max-w-4xl.rounded-lg .animate-pulse'));
  return (await box.innerText()).replace(/\s+/g, ' ').replace('▸ Click to continue', '').trim();
}

/** Reads on until a choice has been made, and until the account has the story as it then is. */
async function choose(page) {
  const choices = page.getByRole('button', { name: /▸(?!\s*Click)/ });
  for (let i = 0; i < 200; i++) {
    await line(page);
    // They come a moment after the line.
    await page.waitForTimeout(500);
    if (await choices.count()) {
      const saved = stored(page);
      await choices.first().click();
      await saved;
      return;
    }
    await page.keyboard.press('Space');
  }
  throw new Error('no choice ever came');
}

/** React's page: the site loads a whole document for a move to `?s=` (lib/worlds.ts takes the query for part of the
 *  path), which drops a story that is not yet stored. During a call moves stay in the document, so say there is one. */
async function visit(page, url, react) {
  await page.goto(url);
  if (react && url.startsWith(react)) {
    await page.waitForLoadState('networkidle');
    await page.evaluate(() => document.documentElement.setAttribute('data-on-call', ''));
  }
}

async function resume(page, url, react) {
  await visit(page, url, react);
  await page
    .getByRole('button', { name: /^Continue$/ })
    .first()
    .click();
}

/** Some places a generated scene names have no picture, on either page: the colour behind it stands there. */
const unpainted = (line) => /sprites\/versecraft\/backgrounds\/|status of 404/.test(line);

export default {
  /** The account's save is one: a story goes from React to Rust and back. */
  async 'a story goes on in both'({ page, started, base, react, game, wrong }) {
    if (!react) return;
    await visit(page, react + game.path, react);
    await page.getByRole('button', { name: /New Story/ }).click();
    const begun = stored(page);
    await page.getByRole('button', { name: /Begin/ }).click();
    await begun;
    await choose(page);
    const inReact = await line(page);
    await resume(page, base + game.path, react);
    await started(page);
    const taken = await line(page);
    if (taken !== inReact) wrong.push(`React left "${inReact}", Rust goes on with "${taken}"`);
    await choose(page);
    const inRust = await line(page);
    await resume(page, react + game.path, react);
    const back = await line(page);
    if (back !== inRust) wrong.push(`Rust left "${inRust}", React goes on with "${back}"`);
    wrong.splice(0, wrong.length, ...wrong.filter((line) => !unpainted(line)));
  },

  /** A reload stays on the screen it was on (`?s=`), and the keyboard alone begins a story. */
  async 'the keyboard alone, and a reload'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    const tab = async (name) => {
      for (let i = 0; i < 30; i++) {
        await page.keyboard.press('Tab');
        if (await page.evaluate((name) => document.activeElement?.textContent.includes(name), name)) return;
      }
      wrong.push(`Tab never comes to ${name}`);
    };
    await tab('New Story');
    await page.keyboard.press('Enter');
    await tab('Begin');
    await page.keyboard.press('Enter');
    const first = await line(page);
    if (!page.url().includes('s=dialogue')) wrong.push(`the address is ${page.url()}`);
    await page.reload();
    await started(page);
    const again = await line(page);
    if (again !== first) wrong.push(`a reload shows "${again}" and not "${first}"`);
    wrong.splice(0, wrong.length, ...wrong.filter((line) => !unpainted(line)));
  },
};
