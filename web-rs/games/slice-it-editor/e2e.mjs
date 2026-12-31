/**
 * What only a browser can say of Slice It!'s chart editor (`testing/e2e/rust-games.mjs`). The member is the one for all
 * checks, and the song is theirs: uploaded on the first run.
 */

export const back = '/slice-it';
/** A visitor is told the chart is not theirs: the read of a song they may not open, and the write that seeds its charts. */
export const refused = /\b(401|403|404)\b/;

const TITLE = 'Editor check';

/** Ten seconds of clicks at 120 to the minute. */
function beat() {
  const rate = 8000;
  const data = Buffer.alloc(rate * 10 * 2);
  for (let beat = 0; beat < 20; beat++)
    for (let i = 0; i < 200; i++) data.writeInt16LE(i % 16 < 8 ? 20000 : -20000, (beat * (rate / 2) + i) * 2);
  const head = Buffer.alloc(44);
  head.write('RIFF');
  head.writeUInt32LE(36 + data.length, 4);
  head.write('WAVEfmt ', 8);
  head.writeUInt32LE(16, 16);
  head.writeUInt16LE(1, 20);
  head.writeUInt16LE(1, 22);
  head.writeUInt32LE(rate, 24);
  head.writeUInt32LE(rate * 2, 28);
  head.writeUInt16LE(2, 32);
  head.writeUInt16LE(16, 34);
  head.write('data', 36);
  head.writeUInt32LE(data.length, 40);
  return Buffer.concat([head, data]);
}

/** The editor's address for the member's own song. */
export async function where(request, base) {
  const own = async () => {
    const answer = await request.get(`${base}/api/slice-it/songs`);
    return (await answer.json()).songs.find((song) => song.isOwner);
  };
  let song = await own();
  if (!song) {
    const answer = await request.post(`${base}/api/slice-it/songs/upload`, {
      headers: { origin: base },
      multipart: {
        file: { name: 'check.wav', mimeType: 'audio/wav', buffer: beat() },
        title: TITLE,
        artist: 'Rust',
      },
    });
    if (!answer.ok()) throw new Error(`no song of the member's, and the upload said ${answer.status()}`);
    song = await own();
  }
  return `/slice-it/edit/${song.id}`;
}

const canvas = (page) => page.locator('canvas[role=application]');
const tab = (page) => page.locator('[role=tab][aria-selected=true]');
const said = (page) => page.locator('p[aria-live=polite]').last();
const count = async (page) => Number((await tab(page).innerText()).match(/(\d+)\s*$/)[1]);

async function ready(page, started, url) {
  await page.goto(url);
  await started(page);
  await canvas(page).waitFor();
  // The lint has run, and the accessible list knows the canvas's size.
  await page.getByRole('option').first().waitFor({ state: 'attached' });
  // The miss row's placeholder is gone once its answer is: the canvas then has its height.
  await page.waitForFunction(() => !document.querySelector('#play .slice-skeleton'));
}

export default {
  async 'a note placed by the pointer is saved, is there again, and is taken away'({
    page,
    started,
    base,
    game,
    wrong,
  }) {
    await ready(page, started, base + game.path);
    const before = await count(page);
    // Far up the song, where the check's own notes are the only ones.
    await canvas(page).focus();
    await page.keyboard.press('End');
    const box = await canvas(page).boundingBox();
    // The middle of the second lane: a note is drawn there wherever in the lane it was placed.
    // Below the playhead, somewhere new: a run that failed may have left its note.
    const spot = [box.x + 88 + (box.width - 88) * 0.75, box.y + box.height * (0.82 + Math.random() * 0.16)];
    // With no grid, the note is exactly where the pointer was.
    await page.keyboard.press('s');
    await page.getByRole('button', { name: 'Place', exact: true }).click();
    await page.mouse.click(...spot);
    if ((await count(page)) !== before + 1) wrong.push(`placing made ${(await count(page)) - before} notes`);
    const patch = page.waitForResponse((answer) => answer.request().method() === 'PATCH');
    await canvas(page).focus();
    await page.keyboard.press('Control+s');
    if (!(await patch).ok()) wrong.push('the save was refused');
    await page.getByText('Chart saved').waitFor();
    await ready(page, started, base + game.path);
    if ((await count(page)) !== before + 1) wrong.push('the note is not there again');
    // Select it where it was placed, and delete it.
    await canvas(page).focus();
    await page.keyboard.press('End');
    // A move from page to page covers it until it ends.
    await page.waitForFunction(([x, y]) => document.elementFromPoint(x, y)?.tagName === 'CANVAS', spot);
    await page.mouse.click(...spot);
    await page.keyboard.press('Delete');
    if ((await count(page)) !== before) wrong.push('it is not deleted');
    await page.keyboard.press('Control+s');
    await page.getByText('Chart saved').waitFor();
  },

  async 'the keys: copy and paste, menu, dialogs, tabs'({ page, started, base, game, wrong }) {
    await ready(page, started, base + game.path);
    await canvas(page).focus();
    await page.keyboard.press('Control+a');
    await page.keyboard.press('Control+c');
    if (!/Copied \d+ note/.test(await said(page).innerText())) wrong.push(`copy said ${await said(page).innerText()}`);
    await page.getByRole('button', { name: 'Edit', exact: true }).click();
    // The keyboard goes to the first row once it is drawn.
    await page.waitForFunction(() => document.activeElement?.getAttribute('role') === 'menuitem');
    await page.keyboard.press('ArrowDown');
    const row = await page.evaluate(() => document.activeElement?.getAttribute('role'));
    if (row !== 'menuitem') wrong.push(`the menu's arrows leave the keyboard on ${row}`);
    await page.keyboard.press('Escape');
    await page.keyboard.press('?');
    await page.getByRole('dialog', { name: 'Keyboard shortcuts' }).waitFor();
    await page.keyboard.press('Escape');
    await page.getByRole('dialog').waitFor({ state: 'detached' });
    await tab(page).focus();
    await page.keyboard.press('ArrowRight');
    if (!(await tab(page).innerText()).startsWith('Hard')) wrong.push('the arrows do not move the tabs');
    // Tab walks the difficulties on the timeline and then leaves it.
    await canvas(page).focus();
    await page.keyboard.press('Tab');
    await page.keyboard.press('Tab');
    if (await page.evaluate(() => document.activeElement?.tagName === 'CANVAS')) wrong.push('the timeline holds Tab');
    // A list the keyboard changed shows it.
    await canvas(page).focus();
    await page.keyboard.press('[');
    const snap = await page.locator('#slice-snap').inputValue();
    await page.locator('#slice-snap').selectOption('8');
    await canvas(page).focus();
    await page.keyboard.press('[');
    if ((await page.locator('#slice-snap').inputValue()) !== '6')
      wrong.push(`the snap list shows ${snap}, not the state`);
  },

  async 'leaving with unsaved work asks first'({ page, started, base, game, wrong }) {
    await ready(page, started, base + game.path);
    let asked = 0;
    page.on('dialog', (dialog) => {
      asked += dialog.type() === 'beforeunload' ? 1 : 0;
      void dialog.dismiss();
    });
    await canvas(page).focus();
    await page.keyboard.press('Control+a');
    await page.keyboard.press('ArrowRight');
    if ((await page.getByRole('button', { name: 'Save', exact: true }).count()) !== 1) wrong.push('nothing to save');
    await page.locator('#play a[href="/slice-it"]').first().click();
    await page.waitForTimeout(800);
    if (asked !== 1) wrong.push(`asked ${asked} times`);
    if (!page.url().includes('/slice-it/edit/')) wrong.push('it left');
    await page.keyboard.press('Control+z');
  },

  async 'a playtest runs from the playhead and stops'({ page, started, base, game, wrong }) {
    await ready(page, started, base + game.path);
    // A machine with no sound device has no audio clock, and nothing to move the playhead by.
    const sound = await page.evaluate(async () => {
      const context = new AudioContext();
      await new Promise((done) => setTimeout(done, 500));
      return context.currentTime > 0;
    });
    await canvas(page).focus();
    await page.keyboard.press('Space');
    await page.getByRole('button', { name: 'Stop', exact: true }).waitFor();
    await page.keyboard.press('ArrowLeft');
    const clock = page.locator('span.font-mono.tabular-nums').last();
    // The lead-in comes first.
    if (sound)
      await page
        .waitForFunction(
          () => [...document.querySelectorAll('span.font-mono.tabular-nums')].at(-1).textContent !== '0:00.00',
          undefined,
          { timeout: 7000 },
        )
        .catch(() => wrong.push('the playhead does not move'));
    await page.keyboard.press('Space');
    await page.getByRole('button', { name: 'Playtest', exact: true }).waitFor();
    if (sound && (await clock.innerText()) === '0:00.00') wrong.push('it went back to the start');
  },
};
