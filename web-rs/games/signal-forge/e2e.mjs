/** What only a browser can say of Signal Forge (`testing/e2e/rust-games.mjs`). The member is one for all checks. */

/** What a player would press next, on Rust's page or React's: the classes are the same. */
async function step(page) {
  return page.evaluate(() => {
    const press = (selector) => {
      const all = [...document.querySelectorAll(selector)].filter((el) => !el.disabled && !el.ariaDisabled);
      all[0]?.click();
      return Boolean(all[0]);
    };
    if (document.querySelector('.sf-end')) return 'end';
    if (document.querySelector('.sf-combat')) {
      if (!press('.sf-hand .is-on-phrase:not(.is-disabled)') && !press('.sf-hand button:not(.is-disabled)'))
        press('.sf-endturn');
      return 'combat';
    }
    if (document.querySelector('.sf-map')) return press('.sf-chip.is-reachable') && 'map';
    if (press('.sf-reward-gold') || press('.sf-card-grid button.sf-card:not(.is-disabled)')) return 'reward';
    // Before the way on: a boss's relic has to be taken first, and then its row is gone.
    return press('.sf-choice, .sf-event-choice, .sf-panel-foot .sf-btn-hot, .sf-relic-row .sf-btn') && 'panel';
  });
}

const floor = (page) => page.locator('.sf-hud-floor').innerText();
const hud = async (page) => [await page.locator('.sf-hud-hp').innerText(), await floor(page)].join(' ');

async function play(page, until, pace = 8) {
  for (let i = 0; i < 1500; i++) {
    const at = await step(page);
    await page.waitForTimeout(pace);
    if (!at) throw new Error('no way on');
    if (await until(at)) return;
  }
  throw new Error('it never came to that');
}

const settled = (page) =>
  Promise.all([
    page.waitForResponse((answer) => answer.url().endsWith('/api/signal-forge/save') && answer.ok(), {
      timeout: 20_000,
    }),
  ]);

export default {
  async 'a whole run, scored'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('radio', { name: 'Timed' }).click();
    await page.getByRole('button', { name: 'New run' }).click();
    const scored = page.waitForResponse((answer) => answer.url().endsWith('/api/signal-forge/score'), {
      timeout: 60_000,
    });
    scored.catch(() => {});
    // The site takes no score of a run of under three seconds.
    await play(page, (at) => at === 'end', 45);
    if (!(await scored).ok())
      wrong.push(`the score was answered ${(await scored).status()} ${await (await scored).text()}`);
    await page.getByText('Score recorded.').waitFor();
    await page.getByRole('button', { name: 'Main menu' }).click();
    await page.locator('.sf-lb li').first().waitFor();
  },

  /** The save is one: a run goes from React to Rust and back. */
  async 'a run goes on in both'({ page, started, base, react, game, wrong }) {
    if (!react) return;
    const menu = page.locator('.sf-menu');
    const go = async (url) => {
      await page.goto(url);
      await menu.waitFor();
      await page.getByRole('button', { name: /^Continue/ }).click();
    };
    await page.goto(react + game.path);
    await menu.waitFor();
    await page.getByRole('button', { name: 'New run' }).click();
    await play(page, () => page.locator('.sf-combat').isVisible());
    // The next turn is saved.
    let saved = settled(page);
    await page.keyboard.press('e');
    await saved;
    const inReact = await hud(page);
    await go(base + game.path);
    await started(page);
    if ((await hud(page)) !== inReact) wrong.push(`React left ${inReact}, Rust goes on with ${await hud(page)}`);
    await page.locator('.sf-combat').waitFor();
    saved = settled(page);
    await page.keyboard.press('e');
    await saved;
    const inRust = await hud(page);
    await go(react + game.path);
    await page.locator('.sf-hud').waitFor();
    if ((await hud(page)) !== inRust) wrong.push(`Rust left ${inRust}, React goes on with ${await hud(page)}`);
  },

  async 'the keyboard alone'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    const tab = async (name) => {
      for (let i = 0; i < 20; i++) {
        await page.keyboard.press('Tab');
        if (await page.evaluate((name) => document.activeElement?.textContent.includes(name), name)) return;
      }
      wrong.push(`Tab never comes to ${name}`);
    };
    await tab('How to play');
    await page.keyboard.press('Enter');
    await page.getByRole('dialog').waitFor();
    for (let i = 0; i < 6; i++) await page.keyboard.press('Tab');
    if (!(await page.evaluate(() => document.activeElement?.closest('[role=dialog]'))))
      wrong.push('Tab leaves the dialog');
    await page.keyboard.press('Escape');
    await page.getByRole('dialog').waitFor({ state: 'detached' });
    if (!(await page.evaluate(() => document.activeElement?.textContent.includes('How to play'))))
      wrong.push('the keyboard is lost when the dialog closes');
    // The tutorial, by its own keys.
    await page.getByRole('button', { name: /Tutorial/ }).focus();
    await page.keyboard.press('Enter');
    for (const key of ['Enter', 'Enter', 'Enter', '1', '1', '1', 'Enter', 'Enter', '1', 'v', 'e', 'Enter', 'Enter']) {
      await page.waitForTimeout(60);
      await page.keyboard.press(key);
    }
    await page.locator('.sf-menu').waitFor({ timeout: 3000 });
  },
};
