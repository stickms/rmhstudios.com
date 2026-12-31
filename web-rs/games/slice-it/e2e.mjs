/** What only a browser can say of Slice It! (`testing/e2e/rust-games.mjs`). The member is one for all checks. */

export default {
  async 'the menu, its places and its settings'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    const nav = (name) => page.locator('.slice-nav__item:visible', { hasText: name });
    for (const name of ['Daily', 'Setlists', 'Library']) await nav(name).click();
    await page.getByRole('button', { name: 'Settings' }).filter({ visible: true }).first().click();
    await page.getByText('System Configuration').waitFor();
    // A range that is not seen works the slider that is.
    const master = page.getByRole('slider', { name: 'Master' });
    await master.focus();
    await page.keyboard.press('ArrowLeft');
    const volume = () => page.evaluate(() => JSON.parse(localStorage.getItem('slice-it-storage')).state.volume);
    if ((await volume()) !== 99) wrong.push(`the master slider left the volume at ${await volume()}`);
    // Space can be bound: the row that waits is no button.
    await page.locator('#si-bind-0').click();
    await page.keyboard.press('Space');
    const lane = await page.evaluate(() => JSON.parse(localStorage.getItem('slice-it-storage')).state.keybinds.lane1);
    if (lane !== 'Space') wrong.push(`the lane was bound to ${lane}, not Space`);
  },

  /** One store: what React writes, Rust reads, and the other way. The two are on two ports here, so it is carried. */
  async 'settings go on in both'({ page, started, base, react, game, wrong }) {
    if (!react) return;
    const flash = () => page.getByRole('button', { name: /Reduced Flash/ });
    const open = async (url, stored) => {
      if (stored) {
        // From a page of the same origin that is not the game: the game writes its settings back as it is left.
        await page.goto(new URL('/privacy', url).href);
        await page.evaluate((text) => localStorage.setItem('slice-it-storage', text), stored);
      }
      await page.goto(url);
      if (url.startsWith(base)) await started(page);
      await page.getByRole('button', { name: 'Settings' }).filter({ visible: true }).first().click();
      await page.getByText('System Configuration').waitFor();
      await page.waitForTimeout(500);
    };
    const stored = () => page.evaluate(() => localStorage.getItem('slice-it-storage'));
    await open(react + game.path);
    await flash().click();
    await open(base + game.path, await stored());
    if ((await flash().getAttribute('aria-pressed')) !== 'true') wrong.push('Rust does not show what React set');
    await flash().click();
    await open(react + game.path, await stored());
    if ((await flash().getAttribute('aria-pressed')) !== 'false') wrong.push('React does not show what Rust set');
    // React's page has no hub on this machine, and says so.
    wrong.splice(0, wrong.length, ...wrong.filter((line) => !line.includes('Realtime URL')));
  },

  async 'calibration taps to a metronome'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('button', { name: 'Settings' }).filter({ visible: true }).first().click();
    await page.getByRole('button', { name: 'Calibrate Synchronization' }).click();
    await page.getByRole('button', { name: 'START', exact: true }).click();
    for (let i = 0; i < 4; i++) {
      await page.waitForTimeout(500);
      await page.keyboard.press('Space');
    }
    await page.getByText(/Average Offset: -?\d+ms/).waitFor({ timeout: 3000 }).catch(() => wrong.push('a tap gives no offset'));
    await page.getByRole('button', { name: 'CANCEL' }).click();
    await page.getByText('AUDIO CALIBRATION').waitFor({ state: 'detached' });
  },
};
