/** What only a browser can say of RMH Strategies (testing/e2e/rust-games.mjs). The member it is given is signed in. */

const PAGES = [
  ['/strategies', 'Coalition Dashboard', 'RMH Strategies | RMH Studios'],
  ['/strategies/puzzles', "Today's Puzzles", 'Puzzles | RMH Strategies'],
  ['/strategies/puzzles/archive', 'Puzzle Archive', 'Puzzle Archive'],
  ['/strategies/puzzles/leaderboard', 'Leaderboards', 'Puzzle Leaderboard'],
  ['/strategies/safehouse', 'The Safehouse', 'Safehouse'],
  ['/strategies/safehouse/drops', 'Controlled Disclosures', 'Safehouse Drops'],
  ['/strategies/safehouse/recruit', 'Asset Recruitment', 'Safehouse Recruiting'],
  ['/strategies/incidents', 'Incident Feed', 'Incidents'],
  ['/strategies/sahur', 'Sahur', 'Sahur'],
  ['/strategies/profile', 'Profile', 'Strategies Profile'],
  ['/strategies/profile/reputation', 'Reputation Leaderboard', 'Strategies Reputation'],
  ['/strategies/profile/xp', 'XP breakdown', 'Strategies XP Breakdown'],
  ['/strategies/profile/settings', 'Settings', 'Strategies Settings'],
];

export default {
  async 'every address is Rust, with its own title'({ page, wrong, started, base }) {
    for (const [path, heading, title] of PAGES) {
      const answer = await page.goto(base + path);
      if (!answer.headers()['server-timing']?.startsWith('rust')) wrong.push(`React answered ${path}`);
      await started(page);
      await page.waitForLoadState('networkidle');
      const h1 = await page.locator('main h1').first().textContent();
      if (!h1.includes(heading)) wrong.push(`${path}: the heading is ${h1}`);
      if (!(await page.title()).includes(title)) wrong.push(`${path}: the title is ${await page.title()}`);
      const over = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      if (over > 0) wrong.push(`${path}: ${over}px wider than the window`);
    }
  },

  async 'a puzzle is solved or refused by the server'({ page, wrong, started, base }) {
    for (const mode of ['alibi', 'spectrum', 'outcast', 'chainlink', 'impostor']) {
      await page.goto(`${base}/strategies/puzzles/${mode}`);
      await started(page);
      const submit = page.getByRole('button', { name: 'SUBMIT' });
      if (mode === 'spectrum') {
        // Dragged by the mouse, the first word to the last place.
        const rows = page.locator('[data-down]');
        await rows.first().waitFor();
        const first = await rows.first().locator('span').first().textContent();
        const from = await rows.first().boundingBox();
        const to = await rows.last().boundingBox();
        // Off the row and on again: Firefox loses a first move to where the last page had the mouse.
        await page.mouse.move(1, 1);
        await rows.first().hover({ position: { x: 40, y: from.height / 2 } });
        await page.mouse.down();
        await page.mouse.move(to.x + 40, to.y + to.height / 2, { steps: 12 });
        await page.mouse.up();
        const last = await rows.last().locator('span').first().textContent();
        if (first !== last) wrong.push(`the word dragged is not last: ${first}, ${last}`);
      } else if (mode !== 'chainlink') {
        await page.locator('button[aria-pressed]').first().click();
      }
      // Solved, refused as done already, or wrong: the page says which.
      await submit.click();
      await page.waitForFunction(() => !document.body.textContent.includes('Submitting...'));
    }
    // Run again, the day's puzzles are done already: that refusal is an answer too.
    wrong.splice(0, wrong.length, ...wrong.filter((line) => !/\b409\b/.test(line)));
  },

  async 'the language is chosen in the settings'({ page, wrong, context, started, base }) {
    await page.goto(`${base}/strategies/profile/settings`);
    await started(page);
    await Promise.all([page.waitForNavigation(), page.selectOption('#strategies-language', 'ar')]);
    await started(page);
    if ((await page.evaluate(() => document.documentElement.dir)) !== 'rtl') wrong.push('not right to left');
    const cookie = (await context.cookies()).find((c) => c.name === 'rmh-lang');
    if (cookie?.value !== 'ar') wrong.push(`the cookie is ${cookie?.value}`);
  },
};
