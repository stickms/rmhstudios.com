/** What only a browser can say of House Always Wins (`testing/e2e/rust-games.mjs`). The member is one for all checks. */

const SAVE = 'haw-save-v2';
const STAMP = 'haw-save-v2::meta';
const ROW = '/api/game-saves/house-always-wins';

const run = (over = {}) =>
  JSON.stringify({
    state: {
      debt: 40,
      chips: 30,
      keys: 0,
      abilities: { doubleJump: false, dash: false, wallGrip: false },
      flags: { talkedDealer: true },
      introSeen: true,
      checkpointRoom: 'lobby',
      checkpointId: 'spawn',
      deaths: 0,
      visitedRooms: { lobby: true },
      ...over,
    },
    version: 2,
  });

const kept = (page, key = SAVE) => page.evaluate((key) => JSON.parse(localStorage.getItem(key)), key);
const row = async (page, base) => (await (await page.request.get(base + ROW)).json()).saveData;

/**
 * The page, with this run on the device. It is put there from a page of the same origin with no game on it: a game that
 * is left sends what the keys hold, as React's does.
 */
async function at(page, url, save) {
  await page.goto(new URL('/robots.txt', url).href);
  await page.evaluate(
    ([key, stamp, save]) => {
      localStorage.removeItem(stamp);
      if (save) localStorage.setItem(key, save);
      else localStorage.removeItem(key);
    },
    [SAVE, STAMP, save],
  );
  await page.goto(url);
}

/** The account is emptied from a page with no game on it, so that nothing writes it again. */
const forget = async (page, base) => {
  await page.goto(new URL('/robots.txt', page.url().startsWith('http') ? page.url() : base).href);
  await page.request.delete(base + ROW);
};

const play = (page) => page.getByRole('button', { name: /^(Play|Continue)$/ }).click();

/** Holds a key until the page says something. */
async function walk(page, code, words) {
  await page.keyboard.down(code);
  try {
    // Looked for on every frame: at a run a prompt is up for less than half a second.
    await page.waitForFunction((words) => document.body.textContent.includes(words), words, {
      polling: 'raf',
      timeout: 15_000,
    });
  } finally {
    await page.keyboard.up(code);
  }
}

/** Waits for what the account should come to hold. */
async function until(page, what) {
  for (let i = 0; i < 50; i++) {
    if (await what()) return true;
    await page.waitForTimeout(100);
  }
  return false;
}

/** What a browser says that is no fault of the game: the page with nothing on it has no icon. */
const quiet = (wrong) => {
  for (let i = wrong.length - 1; i >= 0; i--)
    if (/favicon\.ico|Realtime URL is not configured/.test(wrong[i])) wrong.splice(i, 1);
};

export default {
  async 'the opening, the casino and its account'({ page, started, base, game, wrong }) {
    await forget(page, base);
    await at(page, base + game.path, null);
    await started(page);
    const music = [];
    page.on('request', (request) => request.url().includes('/music/HAW/') && music.push(request.url()));
    await play(page);
    for (let i = 0; i < 40 && !(await page.getByText('THE LOBBY', { exact: false }).count()); i++) {
      await page.keyboard.press('Space');
      await page.waitForTimeout(500);
    }
    await page.getByText('Find the Dealer').waitFor();
    if (!music.some((url) => url.endsWith('lobby.mp3'))) wrong.push(`no music: ${music.join(' ')}`);
    await walk(page, 'KeyD', 'Press E — talk to the Dealer');
    await page.keyboard.press('KeyE');
    await page.getByText('Heads you wake, tails you remember', { exact: false }).waitFor();
    for (let i = 0; i < 3; i++) {
      await page.keyboard.press('KeyE');
      await page.waitForTimeout(150);
    }
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    if (!(await until(page, async () => (await kept(page))?.state.flags.talkedDealer)))
      wrong.push('the Dealer was not heard out');
    if (!(await until(page, async () => (await row(page, base))?.main?.state.introSeen)))
      wrong.push('the account has no run');
    await page.keyboard.press('KeyM');
    await page.getByRole('button', { name: 'Main menu' }).click();
    await page.getByText('Saved to your account').waitFor();
    quiet(wrong);
  },

  /** A run is one: React's goes on in Rust, and what Rust saves React reads. */
  async 'a run goes on in both'({ page, started, base, react, game, wrong }) {
    if (!react) return;
    await forget(page, base);
    await at(page, react + game.path, run());
    await play(page);
    // Saved at the point beside where the run begins, by the TypeScript.
    await walk(page, 'KeyD', 'Press E — save your progress');
    await page.keyboard.press('KeyE');
    await until(page, async () => (await kept(page)).state.checkpointId === 'lobbySave');
    const left = await page.evaluate((key) => localStorage.getItem(key), SAVE);
    await forget(page, base);
    await at(page, base + game.path, left);
    await started(page);
    await play(page);
    await page.getByText('THE LOBBY', { exact: false }).first().waitFor();
    const read = await page.evaluate((key) => localStorage.getItem(key), SAVE);
    if (read !== left) wrong.push(`React left ${left}, Rust keeps ${read}`);
    await walk(page, 'KeyA', 'Press E — read');
    await walk(page, 'KeyD', 'Press E — save your progress');
    await page.keyboard.press('KeyE');
    await page.getByText('Progress saved.').waitFor();
    const written = await page.evaluate((key) => localStorage.getItem(key), SAVE);
    await forget(page, base);
    await at(page, react + game.path, written);
    await play(page);
    await page.getByText('THE LOBBY', { exact: false }).first().waitFor();
    const again = await kept(page);
    if (again.state.checkpointId !== 'lobbySave' || again.state.chips !== JSON.parse(written).state.chips)
      wrong.push(`React reads another run than Rust left: ${JSON.stringify(again)}`);
    quiet(wrong);
  },

  async 'two runs that each moved on'({ page, started, base, game, wrong }) {
    await forget(page, base);
    const theirs = { main: JSON.parse(run({ keys: 2 })), ngplus: null, meta: null, savedAt: Date.now(), resets: 0 };
    const sent = await page.request.post(base + ROW, { data: { saveData: theirs } });
    if (!sent.ok()) wrong.push(`the account did not take a run: ${sent.status()}`);
    await at(page, base + game.path, run({ visitedRooms: { lobby: true, vault: true, pokerHall: true } }));
    await started(page);
    await page.getByRole('dialog', { name: 'You have two saves' }).waitFor();
    await page.keyboard.press('Escape');
    await page.getByText('Rooms visited: 3').waitFor();
    await page.getByRole('button', { name: 'Keep this one' }).first().click();
    await page.getByRole('button', { name: 'Continue' }).waitFor();
    if ((await kept(page)).state.keys !== 2) wrong.push('the chosen run is not on the device');
    quiet(wrong);
  },

  /** As a phone: the pad's buttons are held, each by its own finger. */
  async 'the touch pad'({ page, started, base, game, wrong }) {
    await forget(page, base);
    await page.addInitScript(() => Object.defineProperty(navigator, 'maxTouchPoints', { get: () => 5 }));
    await page.setViewportSize({ width: 390, height: 844 });
    await at(page, base + game.path, run());
    await started(page);
    await play(page);
    const pad = (name) => page.getByRole('button', { name, exact: true });
    const finger = (name, type, id) => pad(name).dispatchEvent(type, { pointerId: id, isPrimary: id === 11, bubbles: true });
    await finger('Move right', 'pointerdown', 11);
    await finger('Jump', 'pointerdown', 12);
    await finger('Jump', 'pointerup', 12);
    await page.getByText('talk to the Dealer').first().waitFor().catch(() => wrong.push('the right arrow does not run'));
    await finger('Move right', 'pointerup', 11);
    await finger('Interact', 'pointerdown', 13);
    await finger('Interact', 'pointerup', 13);
    await page.getByRole('button', { name: /Step away|Continue|Where to next/ }).first().waitFor();
    if (await pad('Jump').count()) wrong.push('the pad is over a dialogue');
    quiet(wrong);
  },

  /** Marlow's table: chips and tab are the run's own, and a hand settles once. */
  async 'a hand of poker'({ page, started, base, game, wrong }) {
    await forget(page, base);
    await at(page, base + game.path, run({ checkpointRoom: 'pokerHall', checkpointId: 'fromLobby' }));
    await started(page);
    await play(page);
    await walk(page, 'KeyA', 'sit down for five-card draw');
    await page.keyboard.press('KeyE');
    await page.getByText('Pick a stake to deal.').waitFor();
    await page.keyboard.press('1');
    await page.keyboard.press('2');
    await page.getByText('HELD').waitFor();
    await page.keyboard.press('Enter');
    await page.getByRole('button', { name: /Deal Again/ }).waitFor();
    const after = (await kept(page)).state;
    const net = after.chips - after.debt - (30 - 40);
    if (![10, 0, -10].includes(net)) wrong.push(`a stake of 10 moved ${net}`);
    await page.keyboard.press('Enter');
    await page.keyboard.press('Escape');
    await page.getByText('Pick a stake to deal.').waitFor({ state: 'detached' });
    // What was won or lost is there after the page is left.
    await page.reload();
    await started(page);
    if ((await kept(page)).state.chips !== after.chips) wrong.push('the chips are not kept');
    quiet(wrong);
  },
};
