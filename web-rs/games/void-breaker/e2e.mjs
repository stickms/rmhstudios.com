/** What only a browser can say of Void Breaker (`testing/e2e/rust-games.mjs`). Its classes are Rust's; what is asked of
 *  React's page is asked by the words on it. */

const SAVE = 'voidbreaker-save-v2';

const play = (page) => page.getByRole('button', { name: /^(Play|New Game)$/ });
const resumeFrom = (page) => page.getByRole('button', { name: /CONTINUE FROM WAVE/ });

/** Escape until the run is paused: during the countdown it cannot be. React's screen is no dialog to a browser. */
async function pause(page) {
  const quit = page.getByRole('button', { name: /SAVE & QUIT/ });
  for (let i = 0; i < 40 && !(await quit.isVisible()); i++) {
    await page.keyboard.press('Escape');
    await page.waitForTimeout(250);
  }
  await quit.waitFor();
}

async function saveAndQuit(page) {
  await pause(page);
  await page.getByRole('button', { name: /SAVE & QUIT/ }).click();
  await resumeFrom(page).waitFor();
  return page.evaluate((key) => localStorage.getItem(key), SAVE);
}

export default {
  async 'a run played to its end is scored'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await play(page).click();
    const kept = JSON.parse(await saveAndQuit(page));
    // One hit point left, so that the end does not take minutes.
    kept.stateJson.player.hp = 1;
    await page.evaluate(([key, value]) => localStorage.setItem(key, value), [SAVE, JSON.stringify(kept)]);
    await page.reload();
    await started(page);
    const scored = page.waitForResponse((answer) => answer.url().endsWith('/api/void-breaker/score'), {
      timeout: 90_000,
    });
    scored.catch(() => {});
    await resumeFrom(page).click();
    await page.locator('.vb-over').waitFor({ timeout: 90_000 });
    const answer = await scored;
    if (!answer.ok()) wrong.push(`the score was answered ${answer.status()} ${await answer.text()}`);
    await page.locator('.vb-to-menu').click();
    await page.locator('.vb-menu').waitFor();
  },

  /** The saved run is of one shape: it goes from React to Rust and back. The two are two origins here, so the test
   *  carries it across. */
  async 'a run goes on in both'({ page, started, base, react, game, wrong }) {
    if (!react) return;
    const carry = async (url, value) => {
      await page.goto(url);
      await page.evaluate(([key, value]) => localStorage.setItem(key, value), [SAVE, value]);
      await page.reload();
      await resumeFrom(page).waitFor();
    };
    const waveOf = async () => Number(/\d+/.exec(await resumeFrom(page).innerText())[0]);
    await page.goto(react + game.path);
    // React's flat renderer: its 3D one takes seconds a frame on a machine without a graphics card.
    await page.evaluate(() => localStorage.setItem('vb-render-3d', 'false'));
    await page.reload();
    await play(page).click();
    const fromReact = await saveAndQuit(page);
    const inReact = await waveOf();
    await carry(base + game.path, fromReact);
    await started(page);
    if ((await waveOf()) !== inReact) wrong.push(`React left wave ${inReact}, Rust offers ${await waveOf()}`);
    await resumeFrom(page).click();
    const fromRust = await saveAndQuit(page);
    const inRust = await waveOf();
    await carry(react + game.path, fromRust);
    if ((await waveOf()) !== inRust) wrong.push(`Rust left wave ${inRust}, React offers ${await waveOf()}`);
    await resumeFrom(page).click();
    await pause(page);
  },

  /** A shader that does not compile is an error on the console, which fails the check. */
  async 'the arena is drawn in three dimensions'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await play(page).click();
    await page.waitForTimeout(8000);
    if (!(await page.locator('canvas[data-canvas="3d"]').count())) wrong.push('it fell back to the flat renderer');
  },

  async 'the keyboard alone'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await play(page).focus();
    await page.keyboard.press('Enter');
    await page.locator('.vb-hp').waitFor();
    await pause(page);
    for (let i = 0; i < 5; i++) await page.keyboard.press('Tab');
    if (!(await page.evaluate(() => document.activeElement?.closest('[role=dialog]'))))
      wrong.push('Tab leaves the dialog');
    await page.keyboard.press('Escape');
    await page.getByRole('dialog').waitFor({ state: 'detached' });
    await pause(page);
    await page.getByRole('button', { name: /SAVE & QUIT/ }).focus();
    await page.keyboard.press('Enter');
    await page.locator('.vb-menu').waitFor();
  },
};
