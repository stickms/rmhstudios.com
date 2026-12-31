/** What only a browser can say of Nightrail (`testing/e2e/rust-games.mjs`). The member is one for all checks. */

const rail = (page) => page.locator('[data-hud="speed"]').innerText();

async function ride(page, line = 1) {
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await page.getByRole('button', { name: new RegExp(`Line ${line}:`) }).click();
  await page.locator('[data-hud="speed"]').waitFor();
}

export default {
  async 'a line is ridden to its end and scored'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await ride(page);
    await page.locator('[data-hud="countdown"]').waitFor({ state: 'detached', timeout: 10_000 });
    if (!(Number(await rail(page)) > 0)) wrong.push('the train stands still');
    if (await page.getByRole('alert').count()) wrong.push('the graphics are said to be gone');

    await page.keyboard.press('Escape', { delay: 80 });
    await page.getByText('PAUSED').waitFor();
    await page.keyboard.press('Escape', { delay: 80 });
    await page.getByText('PAUSED').waitFor({ state: 'detached' });

    await page.keyboard.press('p');
    await page.getByRole('button', { name: 'Take photo' }).click();
    await page.getByRole('img', { name: 'Captured photo' }).waitFor();
    await page.getByRole('button', { name: 'Leave photo mode' }).click();
    await page.mouse.click(400, 300);

    // Nobody steers: the line ends in a delivery or a wreck, and either is a score.
    const scored = page.waitForResponse((answer) => answer.url().endsWith('/api/games/nightrail/score'), {
      timeout: 180_000,
    });
    const answer = await scored;
    if (!answer.ok()) wrong.push(`the score was answered ${answer.status()} ${await answer.text()}`);
    await page.getByText('Score submitted!').waitFor();
    await page.getByRole('button', { name: 'Line Select' }).click();
    await page.getByRole('button', { name: /Line 1:/ }).waitFor();
  },

  /** The unlocked lines are one save: what React holds on its own origin goes to the account, and is open here. */
  async 'lines opened in React are open here'({ page, started, base, react, game, wrong }) {
    if (!react) return;
    await page.goto(react + game.path);
    await page.evaluate(() => {
      localStorage.setItem('nightrail.unlocks', '[1,2,3]');
      localStorage.removeItem('nightrail.unlocks::meta');
    });
    // React writes only what the account does not have yet.
    const written = page
      .waitForResponse((a) => a.url().endsWith('/api/game-saves/nightrail') && a.request().method() === 'POST', {
        timeout: 15_000,
      })
      .catch(() => null);
    await page.reload();
    await written;
    await page.goto(base + game.path);
    await started(page);
    await page.evaluate(() => {
      localStorage.removeItem('nightrail.unlocks');
      localStorage.removeItem('nightrail.unlocks::meta');
    });
    const read = page.waitForResponse((a) => a.url().endsWith('/api/game-saves/nightrail'));
    await page.reload();
    await started(page);
    await read;
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    if (await page.getByRole('button', { name: /Line 3:/ }).isDisabled()) wrong.push('line 3 is shut');
  },

  async 'two thumbs at once'({ page, started, base, game, wrong }) {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(base + game.path);
    await started(page);
    await ride(page);
    for (const name of [
      'Drift',
      'Switch to the left rail',
      'Boost',
      'Jump — hold to charge',
      'Trick pad — flick a direction to trick',
    ]) {
      const box = await page.getByRole('button', { name }).boundingBox();
      if (!box || box.width < 44 || box.height < 43.5) wrong.push(`${name} is ${box?.width} by ${box?.height}`);
    }
  },
};
