/** What only a browser can say of RMexcHange (`testing/e2e/rust-games.mjs`), against an exchange made up in the page. */
import { fake } from './fake.mjs';

const wait = (ms) => new Promise((done) => setTimeout(done, ms));

export default {
  async 'an order is sent once, however often it is pressed'({ page, started, base, game, wrong }) {
    await page.setViewportSize({ width: 1280, height: 800 });
    const { sent } = await fake(page);
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('button', { name: /Use 180.02/ }).click();
    await page.getByLabel('Quantity').fill('3');
    await page.getByLabel('Quantity').press('Enter');
    await page.locator('[data-rmx-ticket] button[type=submit]').click({ force: true });
    await page.keyboard.press('Enter');
    await page.getByText('Order placed').waitFor();
    const posts = sent.filter((s) => s.method === 'POST');
    if (posts.length !== 1) wrong.push(`${posts.length} orders were sent`);
    const body = JSON.stringify(posts[0]?.body);
    const want = '{"symbol":"PEAR","side":"buy","type":"limit","qty":"3","price":"180.02","tif":"gtc"}';
    if (body !== want) wrong.push(`sent ${body}`);
    // A closing order, pressed twice.
    const close = page.getByRole('button', { name: 'Cover' }).last();
    await close.click();
    await close.click({ force: true });
    await wait(900);
    const covers = sent.filter((s) => s.method === 'POST').slice(1);
    if (covers.length !== 1) wrong.push(`${covers.length} covering orders were sent`);
    // A price off the tick and a quantity with places a stock has not.
    await page.getByLabel('Quantity').fill('1.5');
    await page.getByText('Whole shares only.').waitFor();
    if (!(await page.locator('[data-rmx-ticket] button[type=submit]').isDisabled())) wrong.push('it may be sent');
  },

  async 'escape asks, then cancels once'({ page, started, base, game, wrong }) {
    await page.setViewportSize({ width: 1280, height: 800 });
    const { sent } = await fake(page);
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('tab', { name: /Open orders/ }).click();
    await page.getByRole('cell', { name: 'gtc' }).waitFor();
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Keep them' }).click();
    if (sent.length) wrong.push('it cancelled without a yes');
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Cancel all' }).click();
    await page.getByText(/Cancelled 1 orders/).waitFor();
    if (sent.length !== 1 || sent[0].path !== '/orders?symbol=PEAR') wrong.push(JSON.stringify(sent));
  },

  async 'the preferences are kept as React keeps them'({ page, started, base, game, wrong }) {
    await page.setViewportSize({ width: 1280, height: 800 });
    await fake(page);
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('button', { name: '5m', exact: true }).click();
    await page.getByRole('button', { name: /Indicators/ }).click();
    await page.getByRole('checkbox', { name: 'Relative' }).or(page.getByRole('checkbox', { name: 'RSI (14)' })).check();
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Horizontal line' }).click();
    const box = await page.locator('canvas[data-canvas]').boundingBox();
    await page.mouse.click(box.x + box.width / 2, box.y + 60);
    const kept = await page.evaluate(() => ['rmexchange.chartInterval', 'rmexchange.indicators', 'rmexchange.drawings.PEAR'].map((k) => localStorage.getItem(k)));
    if (kept[0] !== '5m') wrong.push(`interval ${kept[0]}`);
    if (JSON.parse(kept[1])?.rsi?.on !== true) wrong.push(`indicators ${kept[1]}`);
    if (JSON.parse(kept[2])?.drawings?.[0]?.kind !== 'hline') wrong.push(`drawings ${kept[2]}`);
    await page.keyboard.press('Delete');
    if (await page.evaluate(() => localStorage.getItem('rmexchange.drawings.PEAR'))) wrong.push('the deleted line is kept');
  },

  async 'the pages keep the stream, and back goes back'({ page, started, base, game, wrong }) {
    await page.setViewportSize({ width: 1280, height: 800 });
    const { sockets } = await fake(page);
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('link', { name: 'Leaderboard' }).click();
    await page.getByRole('cell', { name: /^Member 1\s*@member1$/ }).waitFor();
    if (!page.url().endsWith('/rmexchange/leaderboard')) wrong.push(page.url());
    await page.getByRole('link', { name: 'Street' }).click();
    await page.getByText('Citadelle').waitFor();
    await page.getByRole('link', { name: 'Account' }).click();
    await page.getByText(/Season 3 runs/).waitFor();
    await page.goBack();
    await page.getByText('Citadelle').waitFor();
    if (sockets.length !== 1) wrong.push(`${sockets.length} sockets were opened`);
    const direct = await page.goto(`${base}/rmexchange/api`);
    if (!direct.headers()['server-timing']?.startsWith('rust')) wrong.push('React answered the API page');
    await started(page);
    await page.getByRole('heading', { name: 'API' }).waitFor();
  },

  async 'offline says so, and a phone has its sheet'({ page, started, base, game, wrong }) {
    await page.setViewportSize({ width: 390, height: 844 });
    await fake(page, { offline: true });
    await page.goto(base + game.path);
    await started(page);
    await page.getByText(/Exchange offline/).waitFor();
    await page.unrouteAll();
    await fake(page);
    await page.reload();
    await started(page);
    await page.getByRole('button', { name: 'Buy', exact: true }).first().click();
    await page.getByRole('dialog', { name: 'Order ticket' }).waitFor();
    const over = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    if (over > 0) wrong.push(`${over}px wider than the window`);
    await page.keyboard.press('Escape');
    if (await page.getByRole('dialog').count()) wrong.push('escape left the sheet');
  },
};
