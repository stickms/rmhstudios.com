/** What only a browser can say of Kowloon Knockout (`testing/e2e/rust-games.mjs`): its pictures, its keys, its card. */

const button = (page, name) => page.getByRole('button', { name, exact: true });

/** How many colours the picture of the canvas has: one that was never drawn has one or two. */
async function colours(page) {
  const picture = (await page.locator('canvas').screenshot()).toString('base64');
  return page.evaluate(async (picture) => {
    const image = new Image();
    image.src = `data:image/png;base64,${picture}`;
    await image.decode();
    const flat = new OffscreenCanvas(64, 40).getContext('2d');
    flat.drawImage(image, 0, 0, 64, 40);
    const { data } = flat.getImageData(0, 0, 64, 40);
    return new Set(
      Array.from({ length: 64 * 40 }, (_, i) => `${data[i * 4] >> 3},${data[i * 4 + 1] >> 3},${data[i * 4 + 2] >> 3}`),
    ).size;
  }, picture);
}

export default {
  async 'the menu, the choosing screen and a match are drawn, and nameplates stand over the fighters'({
    page,
    base,
    game,
    wrong,
  }) {
    await page.goto(base + game.path);
    await button(page, 'FIGHT').waitFor();
    await page.locator('canvas[data-ready=true]').waitFor();
    await button(page, 'FIGHT').click();
    await page.locator('.kk-model-preview canvas').waitFor();
    await button(page, 'FIGHT!').click();
    await page.locator('.kk-nameplate').nth(1).waitFor({ timeout: 30_000 });
    await page.keyboard.press('j');
    await page.waitForTimeout(2000);
    const seen = await colours(page);
    if (seen < 12) wrong.push(`the ring has ${seen} colours`);
  },

  async 'the card is lost in a match, it says so, and the picture comes back'({ page, base, game, wrong }) {
    await page.goto(base + game.path);
    await button(page, 'TRAINING').click();
    await page.locator('.kk-nameplate').first().waitFor({ timeout: 30_000 });
    await page.evaluate(() => {
      window.lost = document.querySelector('canvas').getContext('webgl2').getExtension('WEBGL_lose_context');
      window.lost.loseContext();
    });
    await page.getByRole('alert').waitFor({ timeout: 30_000 });
    await page.evaluate(() => window.lost.restoreContext());
    await page.getByRole('alert').waitFor({ state: 'detached', timeout: 30_000 });
    await page.waitForTimeout(2000);
    const seen = await colours(page);
    if (seen < 12) wrong.push(`after the loss it has ${seen} colours`);
    await button(page, 'Exit').click();
    await button(page, 'FIGHT').waitFor();
  },

  async 'without WebGL 2 a match says that nothing can be drawn'({ page, base, game }) {
    await page.addInitScript(() => {
      const get = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
        return kind === 'webgl2' ? null : get.call(this, kind, ...rest);
      };
    });
    await page.goto(base + game.path);
    await button(page, 'TRAINING').click();
    await page.getByText('3D graphics could not start on this device.').waitFor({ timeout: 30_000 });
    await button(page, 'Back to menu').click();
    await button(page, 'FIGHT').waitFor();
  },
};
