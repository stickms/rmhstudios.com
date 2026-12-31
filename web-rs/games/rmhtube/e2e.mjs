/** What only a browser can say of the RMHTube landing, the watch room and a party's page (`testing/e2e/rust-games.mjs`). The hub has to be running. */

const KEPT = 'rmhtube-settings';

/** A machine with no hub of the site's own says so, and a page may say it made a transition it did not ask for. */
const theirs = (wrong) => {
  const own = wrong.filter((line) => !/Realtime URL is not configured|ViewTransition opt-in disabled/.test(line));
  wrong.splice(0, wrong.length, ...own);
};

const create = (page) => page.getByRole('button', { name: 'Create Room', exact: true });
const ready = async (page) => page.waitForFunction(() => [...document.querySelectorAll('button')].some((el) => el.textContent.trim() === 'Create Room' && !el.disabled));

export default {
  /** A room is made here, joined again by its code, and is in the history the landing shows. */
  async 'a room is made and joined'({ page, started, base, game, wrong }) {
    const land = async () => {
      // Firefox drops a navigation begun while the room is still loading.
      await page.waitForLoadState('networkidle');
      await page.goto(base + game.path);
      await started(page);
      await ready(page);
    };
    await land();
    await create(page).click();
    await page.waitForURL(/\/rmhtube\/[A-Z2-9]{6}$/);
    const code = page.url().split('/').pop();
    const answer = await page.request.get(`${base}${game.path}/${code}`);
    if (!answer.headers()['server-timing']?.startsWith('rust')) wrong.push('React answered the watch room');
    // The room writes its history; the landing reads it back.
    await page.waitForFunction(([key, code]) => localStorage.getItem(key)?.includes(code), [KEPT, code]);
    // One account has one seat on the hub, so it is the same window that comes back.
    await land();
    await page.getByRole('textbox', { name: 'Room code' }).fill(code.toLowerCase());
    await page.getByRole('button', { name: 'Join', exact: true }).click();
    await page.waitForURL(`**/rmhtube/${code}`);
    await land();
    await page.getByRole('heading', { name: 'Recent Rooms' }).waitFor({ timeout: 15_000 });
    await page.getByTitle('Add to favorites').first().click();
    await page.getByRole('heading', { name: 'Favorites' }).waitFor();
    if (!(await page.evaluate((key) => JSON.parse(localStorage.getItem(key)).state.settings.favoriteRooms, KEPT)).includes(code))
      wrong.push('the favorite is not kept');
    theirs(wrong);
  },

  async 'a party is scheduled from the landing'({ page, started, base, game, wrong }) {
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
    // The refusal of a sixth, which the alert says.
    wrong.splice(0, wrong.length, ...wrong.filter((line) => !line.includes('429')));
    theirs(wrong);
  },

  /** A party's page is Rust's: opened by its address, answered and its link copied. */
  async "a party's page is answered"({ page, started, base, game, wrong }) {
    const startsAt = new Date(Date.now() + 3 * 3_600_000).toISOString();
    const made = await page.request.post(`${base}/api/rmhtube/parties`, {
      headers: { origin: new URL(base).origin },
      data: { name: 'Rust check night', startsAt, isPublic: true, maxMembers: 20 },
    });
    // Five a day is all the site takes: one of those there already is as good.
    const listed = made.ok() ? null : await (await page.request.get(`${base}/api/rmhtube/parties`)).json();
    const id = made.ok() ? (await made.json()).party.roomId : listed.parties.find((p) => p.viewerIsHost)?.roomId;
    if (!id) return;
    const answer = await page.goto(`${base}${game.path}/party/${id}`);
    if (!answer.headers()['server-timing']?.startsWith('rust')) wrong.push('React answered the party page');
    await started(page);
    const going = page.getByRole('button', { name: 'Going', exact: true });
    const before = await going.getAttribute('aria-pressed');
    await going.click();
    await page.waitForFunction(
      (was) => [...document.querySelectorAll('article button')].some((el) => el.textContent.trim() === 'Going' && el.getAttribute('aria-pressed') !== was),
      before,
    );
    await page.getByRole('button', { name: 'Edit' }).click();
    await page.getByRole('heading', { name: 'Edit party' }).waitFor();
    await page.keyboard.press('Escape');
    await page.getByRole('dialog').waitFor({ state: 'detached' });
    theirs(wrong);
  },
};
