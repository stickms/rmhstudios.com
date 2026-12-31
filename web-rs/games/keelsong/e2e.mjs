/** What only a browser can say of Keelsong (`testing/e2e/rust-games.mjs`): its canvas, its keys and its mouse. */

const button = (page, name) => page.getByRole('button', { name, exact: true });
/** How far the outpost is, as the compass says it. */
const home = async (page) => Number(await page.locator('[data-key=home]').innerText());

export default {
  async 'an expedition begins, walks and stops'({ page, base, game, wrong }) {
    await page.goto(base + game.path);
    await button(page, 'Play alone').click();
    await page.getByText('Lantern fuel').waitFor();
    // The canvas has the page's keys: a key goes to the game and not to a button.
    if (!(await page.evaluate(() => document.activeElement?.tagName === 'CANVAS')))
      wrong.push('the canvas has not the keyboard');
    const before = await home(page);
    await page.keyboard.down('w');
    await page.waitForFunction(
      (was) => Math.abs(Number(document.querySelector('[data-key=home]').textContent) - was) > 5,
      before,
      { timeout: 30_000 },
    );
    await page.keyboard.up('w');
    await page.keyboard.press('b');
    await page.getByText('Bell buoys: 1').waitFor();
    await button(page, 'Menu').click();
    await page.getByRole('dialog').waitFor();
    const shot = () => page.locator('canvas').evaluate((canvas) => canvas.toDataURL().length);
    await shot();
    await button(page, 'Resume').click();
    await page.getByRole('dialog').waitFor({ state: 'detached' });
    await page.keyboard.press('Escape');
    await button(page, 'Leave expedition').click();
    await button(page, 'Play alone').waitFor();
  },

  /** Software draws this page slowly, so only that there is a picture is asked here: `games-gl.mjs` holds it to three.js. */
  async 'there is a picture, and one again after the card was lost'({ page, base, game, wrong }) {
    await page.goto(base + game.path);
    await button(page, 'Play alone').waitFor();
    const colours = async () => {
      const picture = (await page.locator('canvas').screenshot()).toString('base64');
      return page.evaluate(async (picture) => {
        const image = new Image();
        image.src = `data:image/png;base64,${picture}`;
        await image.decode();
        const flat = new OffscreenCanvas(64, 40).getContext('2d');
        flat.drawImage(image, 0, 0, image.width, image.height / 3, 0, 0, 64, 40);
        const { data } = flat.getImageData(0, 0, 64, 40);
        return new Set(
          Array.from(
            { length: 64 * 40 },
            (_, i) => `${data[i * 4] >> 3},${data[i * 4 + 1] >> 3},${data[i * 4 + 2] >> 3}`,
          ),
        ).size;
      }, picture);
    };
    await page.waitForTimeout(1500);
    const first = await colours();
    if (first < 20) wrong.push(`the sky has ${first} colours`);
    await page.evaluate(() => {
      window.lost = document.querySelector('canvas').getContext('webgl2').getExtension('WEBGL_lose_context');
      window.lost.loseContext();
    });
    await page.waitForTimeout(500);
    await page.evaluate(() => window.lost.restoreContext());
    await page.waitForTimeout(2500);
    const again = await colours();
    if (again < 20) wrong.push(`after the loss it has ${again}`);
  },

  async 'every model of the field guide'({ page, base, game, wrong }) {
    await page.goto(base + game.path);
    await button(page, 'Field guide').click();
    for (const name of ['Mothwing', 'Rake', 'Salt diver', 'Salt bloom', 'Bell buoy', 'Keelback']) {
      await button(page, name).click();
      const said = page.getByRole('heading', { name });
      await said.waitFor();
    }
    if (!(await button(page, 'Keelback').getAttribute('aria-pressed'))) wrong.push('it does not say which is shown');
    await button(page, 'Back').click();
    await button(page, 'Play alone').waitFor();
  },
};
