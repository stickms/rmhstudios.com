/** What only a browser can say of the daily hub (`testing/e2e/rust-games.mjs`). */

const STORE = 'rmh-daily-puzzles';

/** Leaving for a page without the fade's opt-in (React's) is said as an error; it says nothing of the page. */
const onward = (wrong) => {
  const real = wrong.filter((line) => !/ViewTransition/.test(line));
  wrong.splice(0, wrong.length, ...real);
};

/** Today in New York, as both pages key a day. */
const today = () => new Date().toLocaleDateString('en-CA', { timeZone: 'America/New_York' });

export default {
  async 'what React wrote, filtered, shared and left by the keyboard'({ page, context, started, base, wrong }) {
    const day = today();
    const run = { puzzleDate: day, score: 150, timeSeconds: 40, resultJson: {}, completedAt: new Date().toISOString() };
    const kept = JSON.stringify({ version: 1, results: { alibi: { [day]: run } } });
    await context.addInitScript(([key, value]) => localStorage.setItem(key, value), [STORE, kept]);
    await page.goto(`${base}/daily`);
    await started(page);
    await page.getByText('1/7').or(page.getByText('2/7')).first().waitFor();
    await page.getByRole('tab', { name: /Done/ }).click();
    // The member may have runs of earlier checks on the server: whatever is open is gone.
    if (await page.locator('a[aria-label$="— Play"]').count()) wrong.push('the filter kept an open puzzle');
    await context.grantPermissions(['clipboard-read', 'clipboard-write']).catch(() => {});
    await page.getByRole('button', { name: 'Share today' }).click();
    await page
      .getByRole('status')
      .filter({ hasText: /Copied|Could not copy/ })
      .waitFor();
    await page.keyboard.press('3');
    await page.waitForURL('**/daily/spectrum');
    onward(wrong);
  },

  async 'the tabs: the mutator and Connections here'({ page, started, base, wrong }) {
    await page.goto(`${base}/daily`);
    await started(page);
    await page.getByRole('tab', { name: 'Mutator' }).click();
    await page.waitForURL('**/daily?tab=mutator');
    await started(page);
    await page.getByRole('heading', { name: 'Daily mutator' }).waitFor();
    await page.getByRole('heading', { name: /leaderboard/ }).waitFor();
    await page.getByRole('tab', { name: 'Connections' }).click();
    await page.waitForURL('**/daily?tab=connections');
    await started(page);
    await page.getByRole('heading', { name: 'Connections grids' }).waitFor();
    await page.getByRole('link', { name: 'Make a grid' }).waitFor();
    await page.locator('[aria-busy="true"]').waitFor({ state: 'detached' });
    onward(wrong);
  },

  async "a member's run from the server, on the hub and in the statistics"({ page, started, base, wrong }) {
    const day = today();
    const posted = await page.request.post(`${base}/api/daily-puzzles/score`, {
      data: { gameMode: 'spectrum', dateKey: day, score: 100, timeSeconds: null, resultJson: null },
    });
    if (!posted.ok()) wrong.push(`the score was answered ${posted.status()}`);
    await page.goto(`${base}/daily`);
    await started(page);
    await page.locator('a[href="/daily/spectrum"]').getByText('100 pts').first().waitFor();
    const kept = await page.evaluate(
      ([key, date]) => JSON.parse(localStorage.getItem(key))?.results.spectrum?.[date],
      [STORE, day],
    );
    if (kept?.score !== 100) wrong.push(`the server's run is not kept: ${JSON.stringify(kept)}`);
    await page.getByRole('link', { name: 'Statistics' }).click();
    await page.waitForURL('**/daily/stats');
    await started(page);
    await page.getByRole('heading', { name: 'Calendar' }).waitFor();
    await page.locator('select').selectOption('spectrum');
    await page
      .getByRole('cell', { name: /1 puzzle solved/ })
      .first()
      .waitFor();
    onward(wrong);
  },
};
