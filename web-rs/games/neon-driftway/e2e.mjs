/** What only a browser can say of Neon Driftway (`testing/e2e/rust-games.mjs`): its canvas, its keys, its pictures. */

const button = (page, name) => page.getByRole('button', { name, exact: true });
/** The metres driven, as the panel says them. */
const metres = async (page) => Number((await page.getByText(/^[\d,]+ m$/).innerText()).replace(/\D/g, ''));

/** How many colours the middle of the road has, so that a black or a flat canvas is told apart from a picture. */
async function colours(page) {
  const picture = (await page.locator('canvas[data-canvas]').screenshot()).toString('base64');
  return page.evaluate(async (picture) => {
    const image = new Image();
    image.src = `data:image/png;base64,${picture}`;
    await image.decode();
    const flat = new OffscreenCanvas(64, 40).getContext('2d');
    flat.drawImage(image, 0, 0, image.width, image.height, 0, 0, 64, 40);
    const { data } = flat.getImageData(0, 0, 64, 40);
    return new Set(
      Array.from({ length: 64 * 40 }, (_, i) => `${data[i * 4] >> 4},${data[i * 4 + 1] >> 4},${data[i * 4 + 2] >> 4}`),
    ).size;
  }, picture);
}

async function drive(page, base, game) {
  await page.goto(base + game.path);
  await button(page, 'Play').click();
  await page.getByRole('button', { name: /Sunset Freeway/ }).click();
  await page.getByText('BOOST', { exact: true }).waitFor({ timeout: 30_000 });
}

export default {
  async 'a run is driven with the keys, and waits when the window is left'({ page, base, game, wrong }) {
    await drive(page, base, game);
    await page.keyboard.down('w');
    await page.waitForFunction(
      () => [...document.querySelectorAll('[data-key=hud] div')].some((el) => /^[1-9][\d,]* m$/.test(el.textContent)),
      null,
      { timeout: 60_000 },
    );
    await page.keyboard.up('w');
    if (!((await metres(page)) > 0)) wrong.push('it does not move');
    await page.keyboard.press('Escape');
    await page.getByText('PAUSED').waitFor();
    await page.getByText('Press P for photo mode').waitFor();
    await page.keyboard.press('Escape');
    await page.getByText('PAUSED').waitFor({ state: 'detached' });
    // Another window takes the reader: the page stays visible, so only the focus tells.
    await page.evaluate(() => (document.hasFocus = () => false));
    await page.getByText('PAUSED').waitFor({ timeout: 10_000 });
    await page.evaluate(() => delete document.hasFocus);
  },

  async 'photo mode takes a picture with a look'({ page, base, game, wrong }) {
    await drive(page, base, game);
    await page.keyboard.press('p');
    const panel = page.getByRole('dialog', { name: 'Photo mode' });
    await panel.waitFor();
    if (await page.locator('[data-key=hud]').count()) wrong.push('the panel of the car is still there');
    await panel.getByRole('slider', { name: 'Turn' }).fill('40');
    await panel.getByRole('radio', { name: 'Noir' }).click();
    await button(page, 'Take photo').click();
    const taken = page.getByRole('img', { name: 'Captured photo' });
    await taken.waitFor({ timeout: 30_000 });
    const picture = await taken.evaluate(async (image) => {
      await image.decode();
      const flat = new OffscreenCanvas(64, 40).getContext('2d');
      flat.drawImage(image, 0, 0, 64, 40);
      const { data } = flat.getImageData(0, 0, 64, 40);
      const pixels = Array.from({ length: 64 * 40 }, (_, i) => [data[i * 4], data[i * 4 + 1], data[i * 4 + 2]]);
      return {
        width: image.naturalWidth,
        height: image.naturalHeight,
        coloured: pixels.filter(([r, g, b]) => Math.max(r, g, b) - Math.min(r, g, b) > 8).length,
        shades: new Set(pixels.map(([r]) => r >> 4)).size,
      };
    });
    const size = page.viewportSize();
    if (picture.width < size.width || picture.height < size.height)
      wrong.push(`the picture is ${picture.width} by ${picture.height}`);
    if (picture.shades < 4) wrong.push(`the picture has ${picture.shades} shades`);
    if (picture.coloured > 20) wrong.push(`Noir left ${picture.coloured} coloured pixels`);
    const link = page.getByRole('link', { name: 'Download' });
    const [name, address] = [await link.getAttribute('download'), await link.getAttribute('href')];
    if (!/^neon-driftway-\d+\.(webp|png)$/.test(name) || !address.startsWith('blob:'))
      wrong.push(`it is saved as ${name} from ${address}`);
    // The test's Firefox never ends a press on a blob's download link, on any page: only Chromium follows it.
    if (page.context().browser().browserType().name() === 'chromium') {
      const saved = page.waitForEvent('download');
      await link.click();
      if ((await saved).suggestedFilename() !== name) wrong.push('it is saved under another name');
    }
    await button(page, 'Again').click();
    await button(page, 'Take photo').waitFor();
    await page.keyboard.press('Escape');
    await panel.waitFor({ state: 'detached' });
    // The run stays paused.
    await page.getByText('PAUSED').waitFor();
  },

  async 'there is a picture, and one again after the card was lost'({ page, base, game, wrong }) {
    await drive(page, base, game);
    await page.waitForTimeout(1500);
    const first = await colours(page);
    if (first < 12) wrong.push(`the road has ${first} colours`);
    await page.evaluate(() => {
      window.lost = document.querySelector('canvas').getContext('webgl2').getExtension('WEBGL_lose_context');
      window.lost.loseContext();
    });
    await page.getByText('The browser reset the graphics.').waitFor({ timeout: 10_000 });
    await button(page, 'Reload').waitFor();
    await page.evaluate(() => window.lost.restoreContext());
    await page.getByText('The browser reset the graphics.').waitFor({ state: 'detached', timeout: 20_000 });
    await page.getByText('PAUSED').waitFor();
    await page.waitForTimeout(1500);
    const again = await colours(page);
    if (again < 12) wrong.push(`after the loss it has ${again}`);
  },
};
