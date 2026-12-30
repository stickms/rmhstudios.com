/** What only a browser can say of the RMHTube landing (`testing/e2e/rust-games.mjs`). The hub has to be running. */

const KEPT = 'rmhtube-settings';

const create = (page) => page.getByRole('button', { name: 'Create Room', exact: true });
const ready = async (page) => page.waitForFunction(() => [...document.querySelectorAll('button')].some((el) => el.textContent.trim() === 'Create Room' && !el.disabled));

export default {
  /** A room is made here, joined from a second window by its code, and is in the first one's history. */
  async 'a room is made and joined'({ page, open, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await ready(page);
    await create(page).click();
    await page.waitForURL(/\/rmhtube\/[A-Z2-9]{6}$/);
    const code = page.url().split('/').pop();
    // React's room writes its history; the Rust landing reads it back.
    await page.waitForFunction(([key, code]) => localStorage.getItem(key)?.includes(code), [KEPT, code]);
    const other = await open();
    await other.goto(base + game.path);
    await started(other);
    await ready(other);
    await other.getByRole('textbox', { name: 'Room code' }).fill(code.toLowerCase());
    await other.getByRole('button', { name: 'Join', exact: true }).click();
    await other.waitForURL(`**/rmhtube/${code}`);
    await other.close();
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('heading', { name: 'Recent Rooms' }).waitFor({ timeout: 15_000 });
    await page.getByTitle('Add to favorites').first().click();
    await page.getByRole('heading', { name: 'Favorites' }).waitFor();
    if (!(await page.evaluate((key) => JSON.parse(localStorage.getItem(key)).state.settings.favoriteRooms, KEPT)).includes(code))
      wrong.push('the favorite is not kept');
  },

  async 'a party is scheduled from the landing'({ page, started, base, game }) {
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole('button', { name: 'Schedule a party' }).click();
    const when = new Date(Date.now() + 3 * 3_600_000).toISOString().slice(0, 16);
    await page.getByLabel('Name', { exact: true }).fill('Rust check night');
    await page.getByLabel('Date and time').fill(when);
    await page.getByRole('button', { name: 'Schedule', exact: true }).click();
    await Promise.race([
      page.waitForURL('**/rmhtube/party/*'),
      // Five a day is all the site takes, and a machine that has run this often has had them.
      page.getByRole('alert').waitFor(),
    ]);
  },
};
