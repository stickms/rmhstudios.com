/** What only a browser can say of the studio (`testing/e2e/rust-games.mjs`). The pages are a member's. */

const soon = (page, is, wrong, else_) => page.waitForFunction(is, null, { timeout: 5000 }).catch(() => wrong.push(else_));
const project = (page) => page.getByRole('button', { name: /^Projects/ });

export default {
  async 'a clip and a note are made, heard and kept'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('button', { name: 'MIDI Track' }).click();
    await page.locator('button[title^="Draw"]').click();
    const lane = page.locator('[data-pad^="lane:"]');
    await lane.click({ position: { x: 20, y: 40 } });
    const clip = page.locator('[data-clip]');
    await clip.waitFor();
    await lane.dblclick({ position: { x: 30, y: 40 } });
    const grid = page.locator('[data-pad="grid"]');
    await grid.waitFor();
    await page.locator('[data-roll]').evaluate((el) => (el.scrollTop = 900));
    await grid.click({ position: { x: 10, y: 1000 } });
    await soon(page, () => document.querySelectorAll('[data-note]').length === 1, wrong, 'a press made no note');
    await grid.focus();
    await page.keyboard.press('Enter');
    await soon(page, () => document.querySelectorAll('[data-note]').length === 2, wrong, 'Enter made no note');
    // The letter shortcuts (Ctrl+Z, Ctrl+S) match nothing, here as in React: the buttons are pressed.
    await page.getByRole('button', { name: /^Undo / }).click();
    await soon(page, () => document.querySelectorAll('[data-note]').length < 2, wrong, 'Undo undid nothing');
    await project(page).click();
    await page.getByRole('menuitem', { name: /^Save Ctrl/ }).click();
    await page.getByText('Saved', { exact: true }).waitFor();
    await page.locator('button[title="Play/Pause"]').click();
    await soon(page, () => document.querySelector('.font-mono').textContent !== '1.1.00', wrong, 'the playhead does not move');
    await page.locator('button[aria-label="Stop"]').click();
    if (!(await page.getByText('Audio Ready').count())) wrong.push('the audio never came up');

    await page.reload();
    await started(page);
    await project(page).click();
    await page.getByRole('menuitem', { name: 'Open…' }).click();
    await page.getByRole('list', { name: 'Projects on this device' }).getByRole('button').first().click();
    await page.locator('[data-clip]').waitFor();
  },

  async 'the views, the mixer and the dialogs'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('button', { name: 'MIDI Track' }).click();
    const fader = page.locator('[data-pad="fader:master"]');
    const before = await fader.getAttribute('aria-valuenow');
    const box = await fader.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + 10);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height - 20);
    await page.mouse.up();
    await page.waitForTimeout(200);
    const after = await fader.getAttribute('aria-valuenow');
    if (before === after) wrong.push('the master fader does not follow the pointer');
    await fader.focus();
    await page.keyboard.press('ArrowUp');
    await page.waitForTimeout(200);
    if ((await fader.getAttribute('aria-valuenow')) === after) wrong.push(`the master fader does not follow the keys: ${after}`);
    await page.locator('button[title^="Pattern"]').click();
    await page.getByRole('button', { name: 'Create Pattern' }).click();
    await page.getByRole('button', { name: 'Kick 1', exact: true }).click();
    if (!(await page.getByRole('button', { name: 'Kick 1', exact: true, pressed: true }).count()))
      wrong.push('a step is not set');
    await project(page).click();
    await page.getByRole('menuitem', { name: /Export mix/ }).click();
    await page.getByRole('dialog').waitFor();
    await page.keyboard.press('Escape');
    await page.getByRole('dialog').waitFor({ state: 'detached' });
    await page.getByRole('button', { name: 'Sample Browser' }).click();
    await page.getByRole('tab', { name: 'Packs' }).click();
    await page.getByText('808 Drum Kit').waitFor();
    await page.getByRole('button', { name: 'Settings & Keybinds' }).click();
    await page.getByText('Keyboard Shortcuts').waitFor();
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: 'Arrange', exact: true }).waitFor();
    const over = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    if (over > 0) wrong.push(`${over}px wider than a phone`);
  },
};
