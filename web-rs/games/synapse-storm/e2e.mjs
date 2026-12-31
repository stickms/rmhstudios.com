/** What only a browser can say of Synapse Storm (`testing/e2e/rust-games.mjs`), on Rust's page or React's alike. */

const MUSIC = /\/music\/synapse-storm\//;

const solved = (page) => page.locator('.hud-stat .hud-value').innerText();

/** A training storm of the categories named. */
async function train(page, ...only) {
  await page.getByRole('button', { name: 'CUSTOM STORM (TRAINING)' }).click();
  for (const name of ['Math', 'Pattern', 'Language', 'Spatial', 'Memory', 'Reaction', 'Mini-games', 'Fling']) {
    const box = page.getByRole('checkbox', { name, exact: true });
    if ((await box.isChecked()) !== only.includes(name)) await box.click();
  }
  await page.getByRole('button', { name: 'START TRAINING STORM' }).click();
}

export default {
  async 'a whole run, scored'({ page, started, base, game, wrong }) {
    await page.route(MUSIC, (route) => route.abort());
    await page.goto(base + game.path);
    await started(page);
    const scored = page.waitForResponse((a) => a.url().endsWith('/api/games/synapse-storm/score'), { timeout: 90_000 });
    scored.catch(() => {});
    await page.getByRole('button', { name: 'SOLO NEURAL LINK' }).click();
    // One card is answered, which a score wants; then they run out.
    for (let i = 0; i < 600 && !(await page.locator('.game-over').count()); i++) {
      const option = page.locator('.puzzle-card:not(.expired) .option-btn').first();
      if (await option.count()) await option.click({ timeout: 500 }).catch(() => {});
      else await page.waitForTimeout(200);
    }
    await page.locator('.game-over').waitFor({ timeout: 40_000 });
    const answer = await scored;
    if (!answer.ok()) wrong.push(`the score was answered ${answer.status()} ${await answer.text()}`);
    await page.getByRole('button', { name: 'RETURN TO HUB' }).click();
    await page.locator('.ssm-screen').waitFor();
    // The music is not this test's business.
    wrong.splice(0, wrong.length, ...wrong.filter((line) => !/music|ERR_FAILED/.test(line)));
  },

  async 'a card is thrown, by finger and by keyboard'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await train(page, 'Fling');
    const card = page.locator('.puzzle-card:not(.expired):not(.solve-effect)').first();
    await card.waitFor();
    const way = await card.locator('.card-instruction').innerText();
    const to = {
      '←': [-1, 0],
      '→': [1, 0],
      '↑': [0, -1],
      '↓': [0, 1],
      '↖': [-1, -1],
      '↗': [1, -1],
      '↙': [-1, 1],
      '↘': [1, 1],
    }[way.trim().slice(-1)];
    const box = await card.boundingBox();
    const [x, y] = [box.x + box.width / 2, box.y + 12];
    await page.mouse.move(x, y);
    await page.mouse.down();
    for (let i = 1; i <= 6; i++) {
      await page.mouse.move(x + to[0] * i * 30, y + to[1] * i * 30);
      await page.waitForTimeout(16);
    }
    await page.mouse.up();
    await page.waitForTimeout(600);
    if ((await solved(page)) !== '1') wrong.push(`thrown ${way}, solved says ${await solved(page)}`);
    // The next one by its arrow.
    const next = page.locator('.puzzle-card:not(.expired):not(.solve-effect)').first();
    await next.waitFor();
    const arrow = (await next.locator('.card-instruction').innerText()).trim().slice(-1);
    await next.locator('.ssm-keys button', { hasText: arrow }).first().focus();
    await page.keyboard.press('Enter');
    await page.waitForTimeout(600);
    if ((await solved(page)) !== '2') wrong.push(`thrown by key, solved says ${await solved(page)}`);
  },

  async 'a word is typed and sent with Enter'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await train(page, 'Language');
    for (let i = 0; i < 300; i++) {
      const card = page
        .locator('.puzzle-card:not(.expired):not(.solve-effect)', {
          hasText: /Type this word:|Type backwards:/,
        })
        .first();
      if (await card.count()) {
        const shown = (await card.locator('.puzzle-prompt').innerText()).toLowerCase();
        const back = (await card.innerText()).includes('Type backwards:');
        const word = back ? [...shown].reverse().join('') : shown;
        await card.locator('input').fill(word);
        await card.locator('input').press('Enter');
        await page.waitForTimeout(600);
        if ((await solved(page)) === '0') wrong.push(`${word} typed, and nothing is solved`);
        if (!page.url().endsWith(game.path)) wrong.push(`the form sent the page to ${page.url()}`);
        return;
      }
      // Clear the board of what is not the one looked for.
      const other = page.locator('.puzzle-card:not(.expired) .option-btn').first();
      if (await other.count()) await other.click({ timeout: 500 }).catch(() => {});
      await page.waitForTimeout(300);
      if (await page.locator('.game-over').count())
        await page.getByRole('button', { name: 'REBOOT NEURAL LINK' }).click();
    }
    wrong.push('no word to type came in a minute');
  },

  /** A setting is one: what React kept, Rust reads, and the other way. */
  async 'the settings are React’s'({ page, started, base, react, game, wrong }) {
    if (!react) return;
    const key = 'synapse-storm-settings';
    const set = async (url, value) => {
      await page.goto(url);
      await page.locator('.ssm-toggle').click();
      await page.locator('.ssm-range').first().fill(value);
      return page.evaluate((key) => localStorage.getItem(key), key);
    };
    const inReact = await set(react + game.path, '60');
    // The local React build has no hub, which its page says for the site's calls.
    wrong.splice(0, wrong.length, ...wrong.filter((line) => !line.includes('Realtime URL')));
    await page.goto(base + game.path);
    await started(page);
    await page.evaluate(([key, kept]) => localStorage.setItem(key, kept), [key, inReact]);
    await page.reload();
    await started(page);
    await page.locator('.ssm-toggle').click();
    const read = await page.locator('.ssm-range').first().inputValue();
    if (read !== '60') wrong.push(`React kept ${inReact}, Rust shows ${read}`);
    await page.locator('.ssm-range').first().fill('35');
    const inRust = await page.evaluate((key) => localStorage.getItem(key), key);
    if (inRust !== '{"musicVolume":0.35,"sfxVolume":0.3}') wrong.push(`Rust writes ${inRust}`);
  },

  /** Two players over the hub, on a build that has one. */
  async 'a match of two'({ page, open, started, base, game, wrong }) {
    await page.context().clearCookies();
    const other = await open();
    other.on('pageerror', (error) => wrong.push(`script: ${error}`));
    const enter = async (on, name) => {
      await on.goto(base + game.path);
      await started(on);
      if (!(await on.getByRole('button', { name: 'MULTIPLAYER STORM' }).count())) return false;
      await on.getByRole('button', { name: 'MULTIPLAYER STORM' }).click();
      await on.getByLabel('DISPLAY NAME').fill(name);
      await on.getByLabel('DISPLAY NAME').press('Enter');
      return true;
    };
    if (!(await enter(page, 'Ada'))) return;
    await page.getByRole('button', { name: 'CREATE LOBBY' }).click();
    const code = await page.locator('.ss-lobby-code').innerText();
    await enter(other, 'Bo');
    await other.getByLabel('JOIN BY CODE').fill(code.toLowerCase());
    await other.getByRole('button', { name: 'JOIN', exact: true }).click();
    await other.getByRole('button', { name: 'READY UP' }).click();
    await page.getByRole('button', { name: 'START MATCH' }).click();
    await Promise.all([page, other].map((on) => on.locator('.puzzle-card').first().waitFor({ timeout: 10_000 })));
    const first = (on) =>
      on
        .locator('.puzzle-card')
        .first()
        .evaluate(
          (card) =>
            card.querySelector('.card-category').textContent + card.querySelector('.card-instruction').textContent,
        );
    const [a, b] = [await first(page), await first(other)];
    if (a !== b) wrong.push(`one seed, two puzzles: ${a} and ${b}`);
    await Promise.all([page, other].map((on) => on.locator('.game-over').waitFor({ timeout: 90_000 })));
    await page.locator('.ss-lb-full-row').nth(1).waitFor();
    await page.getByRole('button', { name: 'PLAY AGAIN' }).click();
    await Promise.all([page, other].map((on) => on.getByRole('heading', { name: 'NEURAL LOBBY' }).waitFor()));
    // A hub on this machine is not in the site's policy, which only reports; the live one is.
    wrong.splice(
      0,
      wrong.length,
      ...wrong.filter((line) => !/connect-src\) at ws:\/\/(127\.0\.0\.1|localhost)/.test(line)),
    );
  },
};
