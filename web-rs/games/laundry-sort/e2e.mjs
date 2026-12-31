/** What only a browser can say of Laundry Sort (`testing/e2e/rust-games.mjs`). */

const SHORT = '?seed=77&v=frantic-60';
const start = (page) => page.getByRole('button', { name: 'Start solo run' });
const room = (page) => page.locator('canvas[data-canvas]').boundingBox();
/** The numbers at the end of a round: sorted, wrong bin, missed, best combo. */
const counts = async (page) => (await page.locator('dl dd').allInnerTexts()).map(Number);
/** Software draws a minute of cloth in several. */
const ROUND = 280_000;

/** Another window of the same member: a tab behind this one would not move. */
async function beside(page) {
  const context = await page
    .context()
    .browser()
    .newContext({
      storageState: await page.context().storageState(),
      viewport: page.viewportSize(),
      serviceWorkers: 'block',
    });
  await context.addInitScript(() => {
    for (const key of ['rmh-lang-picked-v1', 'rmh-welcome-seen-v1']) localStorage.setItem(key, '1');
    localStorage.setItem('rmh-cookie-consent', 'essential');
  });
  const other = await context.newPage();
  return { other, close: () => context.close() };
}

export default {
  async 'a round with the mouse, scored'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path + SHORT);
    await started(page);
    const scored = page.waitForResponse((answer) => answer.url().endsWith('/api/laundry-sort/score'), {
      timeout: ROUND,
    });
    const filed = page.waitForResponse((answer) => answer.url().endsWith('/api/arcade/runs'), { timeout: ROUND });
    for (const one of [scored, filed]) one.catch(() => {});
    await start(page).click();
    await page.locator('.ls-legend').waitFor({ state: 'attached' });
    const { x, y, width, height } = await room(page);
    const move = (to, up, steps) => page.mouse.move(x + width * to, y + height * up, { steps });
    let over = false;
    scored.then(
      () => (over = true),
      () => (over = true),
    );
    // Sweeps up whatever falls, over the edge of the room and back, and drops it over a bin.
    for (let i = 0; !over; i++) {
      await move(0.1, 0.35, 2);
      await page.mouse.down();
      await move(0.95, 0.3, 12);
      if (i === 0) await page.mouse.move(x + width - 1, y + 5, { steps: 2 });
      await move(0.16 + (i % 4) * 0.23, 0.5, 6);
      await page.waitForTimeout(250);
      await page.mouse.up();
    }
    const answer = await scored;
    if (!answer.ok()) wrong.push(`the score was answered ${answer.status()} ${await answer.text()}`);
    const seeds = await filed;
    if (!seeds.ok()) wrong.push(`the seed's board answered ${seeds.status()}`);
    await page.getByText('Score saved').waitFor();
    const [sorted, bad, missed] = await counts(page);
    if (sorted + bad < 5 || !missed)
      wrong.push(`${sorted} sorted, ${bad} wrong, ${missed} missed: the hand holds nothing`);
    await page.getByText('Rust games').waitFor();
    await page.getByRole('button', { name: 'Back to menu' }).click();
    await start(page).waitFor();
  },

  /** One seed is one laundry: nobody touches it, and both pages count the same. */
  async 'the same laundry as the React page'({ page, started, base, react, game, wrong }) {
    if (!react) return;
    const { other, close } = await beside(page);
    await Promise.all([page.goto(base + game.path + SHORT), other.goto(react + game.path + SHORT)]);
    await started(page);
    const said = await Promise.all(
      [page, other].map(async (one) => {
        await start(one).click();
        await one.locator('dl').waitFor({ timeout: ROUND });
        return (await counts(one)).join();
      }),
    );
    await close();
    if (said[0] !== said[1]) wrong.push(`Rust counts ${said[0]}, React ${said[1]}`);
  },

  async 'the keyboard alone'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    // A tab strip: the arrows go round it, and the Tab key passes it by.
    const on = () =>
      page.evaluate(() => [document.activeElement.textContent, document.activeElement.ariaSelected].join());
    const strip = page.getByRole('tablist').last().getByRole('tab');
    await strip.and(page.locator('[aria-selected=true]')).focus();
    const before = await on();
    await page.keyboard.press('ArrowRight');
    const after = await on();
    if (after === before || !after.endsWith('true')) wrong.push(`an arrow went from ${before} to ${after}`);
    await page.keyboard.press('ArrowLeft');
    if ((await on()) !== before) wrong.push(`and did not come back to ${before}`);
    await start(page).focus();
    await page.keyboard.press('Enter');
    await page.locator('.ls-legend').waitFor({ state: 'attached' });
    const picture = async () => (await page.locator('canvas').screenshot()).toString('base64');
    await page.keyboard.down('ArrowLeft');
    await page.waitForTimeout(500);
    await page.keyboard.up('ArrowLeft');
    await page.keyboard.press('Space');
    await page.keyboard.down('KeyD');
    const one = await picture();
    await page.waitForTimeout(500);
    await page.keyboard.up('KeyD');
    if ((await picture()) === one) wrong.push('nothing moves');
    if (await page.evaluate(() => scrollX + scrollY)) wrong.push('the arrows scroll the page');
  },

  /** A finger on the room has it until it lifts, and a second one gets nothing. */
  async fingers({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await start(page).click();
    await page.locator('.ls-legend').waitFor({ state: 'attached' });
    const kept = await page.evaluate(async () => {
      const room = document.querySelector('canvas[data-canvas]');
      const at = room.getBoundingClientRect();
      const finger = (kind, pointerId, x) => {
        const event = new PointerEvent(kind, {
          bubbles: true,
          cancelable: true,
          pointerId,
          pointerType: 'touch',
          clientX: at.left + x,
          clientY: at.top + 60,
        });
        room.dispatchEvent(event);
        return event.defaultPrevented;
      };
      const held = [finger('pointerdown', 5, 50), finger('pointerdown', 6, 90)];
      for (let x = 50; x < 400; x += 25) {
        finger('pointermove', 5, x);
        finger('pointermove', 6, 500 - x);
        await new Promise(requestAnimationFrame);
      }
      finger('pointerup', 6, 100);
      finger('pointercancel', 5, 400);
      return held.every(Boolean) && getComputedStyle(room).touchAction === 'none';
    });
    if (!kept) wrong.push('a finger on the room scrolls the page');
  },

  async 'without a clock'({ page, started, base, game, wrong }) {
    const settings = `${base}/api/settings/game-assists`;
    // As the settings page asks: a request of the page, with its origin.
    const set = (data) =>
      page.evaluate(
        async ([url, body]) =>
          (await fetch(url, { method: 'POST', headers: { 'content-type': 'application/json' }, body })).status,
        [settings, JSON.stringify(data)],
      );
    await page.goto(base + game.path);
    await started(page);
    const status = await set({ noTimedInput: true, colorSafe: true });
    if (status !== 200) return void wrong.push(`the settings answered ${status}`);
    try {
      await page.reload();
      await started(page);
      await page.getByTestId('assist-start-notice').waitFor();
      await start(page).click();
      await page.getByTestId('laundry-untimed').waitFor();
      await page.waitForTimeout(1500);
      await page.getByRole('button', { name: 'Finish' }).click();
      await page.getByText('Assisted, not ranked').waitFor();
      if (await page.getByText('New personal best').count()) wrong.push('an assisted round is a personal best');
    } finally {
      await set({ noTimedInput: false, colorSafe: false });
    }
  },

  async 'without WebGL, and when the graphics card goes away'({ page, open, started, base, game, wrong }) {
    const bare = await open();
    await bare.addInitScript(() => {
      const had = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
        return kind.startsWith('webgl') ? null : had.call(this, kind, ...rest);
      };
    });
    await bare.goto(base + game.path);
    await started(bare);
    await bare.getByText('3D graphics are not available').waitFor({ state: 'attached' });
    await bare.close();
    await page.goto(base + game.path);
    await started(page);
    await start(page).click();
    await page.locator('.ls-legend').waitFor({ state: 'attached' });
    await page.evaluate(() => {
      window.__card = document.querySelector('canvas').getContext('webgl2').getExtension('WEBGL_lose_context');
      window.__card.loseContext();
    });
    const said = page.getByText('The browser reset this page’s graphics.');
    await said.waitFor();
    await page.evaluate(() => window.__card.restoreContext());
    await said.waitFor({ state: 'detached' }).catch(() => wrong.push('the room does not come back'));
  },

  /** With a hub (a build with `VITE_SOCKET_URL`): two members race, from one lobby to the standings. */
  async 'a race'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    const hub = await page.evaluate(() => JSON.parse(document.getElementById('play-seed').textContent).hub);
    if (!hub) return;
    await page.getByRole('tab', { name: '60s' }).click();
    await page.getByRole('button', { name: 'Create lobby' }).click();
    const code = await page.locator('.ls-numeric.text-2xl').innerText({ timeout: 20_000 });
    const { other, close } = await beside(page);
    await other.goto(`${base}${game.path}?lobby=${code}`);
    await started(other);
    await other.getByRole('button', { name: 'Ready up' }).click({ timeout: 20_000 });
    if (new URL(other.url()).search) wrong.push('the invitation stays in the address');
    await page.getByRole('button', { name: 'Start race' }).click();
    for (const one of [page, other]) await one.getByText('Race', { exact: true }).waitFor({ timeout: 20_000 });
    for (const one of [page, other]) await one.getByText('Race over').waitFor({ timeout: ROUND });
    await page.getByRole('button', { name: 'Rematch' }).click();
    await page.getByText(code).first().waitFor();
    await page.getByRole('button', { name: 'Leave', exact: true }).click();
    await start(page).waitFor();
    await close();
  },
};
