/** What only a browser can say of Cursed Logic (`testing/e2e/rust-games.mjs`). */

const SAVE = 'rmh:cursed-logic:run';

/** Presses what a player could, on Rust's page or React's: the classes are the same. */
const step = (page) =>
  page.evaluate(() => {
    const press = (selector) => {
      const found = [...document.querySelectorAll(selector)].find((el) => !el.disabled);
      found?.click();
      return Boolean(found);
    };
    if ([...document.querySelectorAll('.cl-window-title')].some((el) => el.textContent === 'RUN SUMMARY')) return 'end';
    if (document.querySelector('.cl-action'))
      return document.querySelector('.cl-card[aria-pressed=true]')
        ? press('.cl-action') && 'command'
        : press('.cl-card') && 'stance';
    return press('.cl-card, .cl-cmd-primary') && 'between';
  });

const without = async (page) => page.getByRole('checkbox', { name: /Clash minigames/ }).uncheck();
const round = (page) => page.getByText(/^Round \d+$/).innerText();
const kept = (page) => page.evaluate((key) => JSON.parse(localStorage.getItem(key)), SAVE);

export default {
  async 'a whole run, scored'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await without(page);
    const scored = page.waitForResponse((answer) => answer.url().endsWith('/api/cursed-logic/score'), {
      timeout: 60_000,
    });
    scored.catch(() => {});
    await page.getByRole('button', { name: /Start run|New run/ }).click();
    for (let i = 0; (await step(page)) !== 'end'; i++) {
      if (i > 600) throw new Error('the run never ends');
      await page.waitForTimeout(80);
    }
    const answer = await scored;
    if (!answer.ok()) wrong.push(`the score was answered ${answer.status()} ${await answer.text()}`);
    await page.getByText(/New personal best|First run logged|Run logged/).waitFor();
    if (await kept(page)) wrong.push('a run that is over is still kept');
  },

  /** A run is kept on the device, and either page goes on with it. */
  async 'a run goes on in both'({ page, started, base, react, game, wrong }) {
    if (!react) return;
    await page.goto(react + game.path);
    await without(page);
    await page.getByRole('button', { name: /Start run|New run/ }).click();
    await page.locator('.cl-card').first().click();
    let was = JSON.stringify(await kept(page));
    // The two are other origins here, so the run is carried over as the one origin would keep it.
    const go = async (url) => {
      const save = await page.evaluate((key) => localStorage.getItem(key), SAVE);
      await page.goto(url);
      await page.evaluate(([key, save]) => localStorage.setItem(key, save), [SAVE, save]);
      await page.reload();
      await page.getByRole('button', { name: /Resume run/ }).click();
    };
    await go(base + game.path);
    await started(page);
    if (JSON.stringify(await kept(page)) !== was) wrong.push('Rust writes another run than React left');
    await page.keyboard.press('s');
    await page.waitForFunction((key) => JSON.parse(localStorage.getItem(key))?.run.duel.round === 2, SAVE);
    was = JSON.stringify(await kept(page));
    await go(react + game.path);
    if ((await round(page)) !== 'Round 2') wrong.push('React does not go on where Rust left');
    await page.keyboard.press('1');
    const now = await kept(page);
    now.run.duel.stance = null;
    if (JSON.stringify(now) !== was) wrong.push('React reads another run than Rust left');
  },

  async 'the keyboard alone'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('button', { name: /raining/ }).focus();
    await page.keyboard.press('Enter');
    await page.waitForTimeout(60);
    // What it waits for has the keyboard.
    await page.keyboard.press('Enter');
    for (const key of ['1', 's', '2', 'a', '1', 'f', '2', 'd', '1', 'a']) {
      await page.keyboard.press(key);
      await page.waitForTimeout(key > '9' ? 2150 : 60);
    }
    await page.waitForTimeout(500);
    await page.keyboard.press('Enter');
    await page.getByRole('button', { name: 'Replay training' }).waitFor();
    await page.keyboard.press('Tab');
    await page.getByRole('button', { name: 'How to play' }).last().focus();
    await page.keyboard.press('Enter');
    await page.getByRole('dialog').waitFor();
    for (let i = 0; i < 4; i++) await page.keyboard.press('Tab');
    if (!(await page.evaluate(() => document.activeElement?.closest('[role=dialog]'))))
      wrong.push('Tab leaves the manual');
    await page.keyboard.press('Escape');
    await page.getByRole('dialog').waitFor({ state: 'detached' });
  },

  /** The hold, with one finger down and a second that braces. */
  async 'two fingers hold and brace'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('button', { name: /Start run|New run/ }).click();
    // A round whose clash is a Strike into a Block: the hold.
    await page.evaluate((key) => {
      const save = JSON.parse(localStorage.getItem(key));
      Object.assign(save.run.duel, {
        intended: 'Block',
        stance: 'Commit',
        stanceOffer: ['Commit', 'Guard', 'Read'],
        lockedRounds: 2,
        modifier: null,
      });
      localStorage.setItem(key, JSON.stringify(save));
    }, SAVE);
    await page.reload();
    await started(page);
    await page.getByRole('button', { name: /Resume run/ }).click();
    await page.keyboard.press('a');
    const hold = page.locator('.cl-mini button').first();
    await hold.waitFor();
    const said = await page.evaluate(async () => {
      const finger = (kind, on, pointerId) =>
        on.dispatchEvent(new PointerEvent(kind, { bubbles: true, pointerId, pointerType: 'touch' }));
      const [hold, brace] = document.querySelectorAll('.cl-mini button');
      const text = () => document.querySelector('.cl-mini')?.textContent ?? '';
      finger('pointerdown', hold, 5);
      finger('pointerdown', brace, 6);
      finger('pointerup', brace, 6);
      const held = text();
      finger('pointerup', hold, 5);
      return [held, text()];
    });
    if (!/Holding.*Brace \(2\)/.test(said[0])) wrong.push(`the second finger ends the hold: ${said[0]}`);
    if (!/Lost grip/.test(said[1])) wrong.push(`the first finger does not: ${said[1]}`);
  },
};
