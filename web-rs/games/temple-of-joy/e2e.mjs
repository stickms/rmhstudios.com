/** What only a browser can say of Temple of Joy (`testing/e2e/rust-games.mjs`). The member is one for all checks. */

const SAVE = 'temple_of_joy_save_v2';
const ENDPOINT = '/api/temple-of-joy/save';

const kept = (page) => page.evaluate((key) => JSON.parse(localStorage.getItem(key)), SAVE);
const names = (save) => Object.keys(save).sort().join(' ');

/** Through the title screen, on Rust's page or React's: the classes are the same. */
async function enter(page, url) {
  await page.goto(url);
  await page.locator('.toj-menu-btn-enter').click();
  await page.locator('.toj-frame').waitFor();
  // The night office, when the save is old enough.
  const vigil = page.getByRole('button', { name: 'Come back in' });
  await vigil.click({ timeout: 1000 }).catch(() => {});
}

async function offer(page, times) {
  await page.locator('.toj-globe-key').focus();
  for (let i = 0; i < times; i++) await page.keyboard.press('Enter');
}

const tab = (page, name) => page.locator(`.toj-tab[data-tab="${name}"]`).click();

/** "Save now", and the account has it. */
async function save(page) {
  await tab(page, 'settings');
  const written = page.waitForResponse(
    (answer) => answer.url().endsWith(ENDPOINT) && answer.request().method() === 'POST' && answer.ok(),
    { timeout: 20_000 },
  );
  await page.getByRole('button', { name: 'Save now' }).click();
  await written;
  return kept(page);
}

export default {
  /** The save is one: a temple goes from React to Rust and back. */
  async 'a temple goes on in both'({ page, started, base, react, game, wrong }) {
    if (!react) return;
    await page.request.delete(base + ENDPOINT);
    await enter(page, react + game.path);
    await offer(page, 30);
    await tab(page, 'sources');
    await page.locator('.toj-row[data-affordable="true"]').first().click();
    const left = await save(page);
    if (!left.sources.acolyte) wrong.push('React bought no Acolyte to carry over');

    await enter(page, base + game.path);
    await started(page);
    await offer(page, 5);
    const rust = await save(page);
    if (rust.sources.acolyte !== left.sources.acolyte) wrong.push(`React left ${left.sources.acolyte} Acolytes, Rust has ${rust.sources.acolyte}`);
    if (rust.totalTouches !== left.totalTouches + 5) wrong.push(`touches: ${left.totalTouches} and then ${rust.totalTouches}`);
    if (names(rust) !== names(left)) wrong.push(`Rust writes ${names(rust)}, React ${names(left)}`);

    await enter(page, react + game.path);
    const back = await save(page);
    if (back.totalTouches !== rust.totalTouches || back.sources.acolyte !== rust.sources.acolyte)
      wrong.push('React reads another temple than Rust left');
  },

  async 'the keyboard alone'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await page.locator('.toj-menu-btn-enter').waitFor();
    await page.keyboard.press('Enter');
    await page.locator('.toj-frame').waitFor();
    await page.getByRole('button', { name: 'Come back in' }).click({ timeout: 1000 }).catch(() => {});
    await offer(page, 3);
    await page.locator('.toj-tab[aria-selected="true"]').focus();
    await page.keyboard.press('End');
    await page.getByRole('heading', { name: 'Settings' }).waitFor();
    await page.getByRole('button', { name: 'Empty the temple' }).focus();
    await page.keyboard.press('Enter');
    await page.getByRole('dialog').waitFor();
    for (let i = 0; i < 4; i++) await page.keyboard.press('Tab');
    if (!(await page.evaluate(() => document.activeElement?.closest('[role=dialog]')))) wrong.push('Tab leaves the dialog');
    await page.keyboard.press('Escape');
    await page.getByRole('dialog').waitFor({ state: 'detached' });
  },

  /** The globes are drawn, and a drag spins them without offering. */
  async 'a drag is no offering'({ page, started, base, game, wrong }) {
    await enter(page, base + game.path);
    await started(page);
    const before = (await save(page)).totalTouches;
    // Reading the settings scrolled the temple.
    await page.locator('.toj').evaluate((temple) => (temple.scrollTop = 0));
    const stage = await page.locator('.toj-globes').boundingBox();
    const [x, y] = [stage.x + stage.width / 2, stage.y + stage.height / 2];
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.waitForTimeout(100);
    await page.mouse.move(x + 60, y + 10, { steps: 8 });
    await page.mouse.up();
    await page.mouse.click(x, y);
    await page.waitForTimeout(11_000);
    const after = (await save(page)).totalTouches;
    if (after !== before + 1) wrong.push(`a drag and a click are ${after - before} offerings`);
    const inked = await page.evaluate(() => {
      const canvas = document.querySelector('.toj-globes-cage');
      return canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data.some((v) => v > 0);
    });
    if (!inked) wrong.push('the cage is not drawn');
  },
};
