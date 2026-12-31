/** What only a browser can say of the HUD editor (`testing/e2e/rust-games.mjs`). */

import { strFromU8, unzipSync } from 'fflate';

const EDITOR = '/tf2/hud-editor/editor';
const LAYOUT = 'scripts/hudlayout.res';
const HEALTH = 'resource/ui/hudplayerhealth.res';
/** As an author has them who works on a still picture, with the side panel at the inspector. */
const PREFS = JSON.stringify({
  state: { mode: 'design', rightTab: 'inspector', treeOpen: true, rightOpen: true },
  version: 1,
});
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Until `what` gives something, or the last it gave. */
async function until(what, ms = 8000) {
  const end = Date.now() + ms;
  for (;;) {
    const found = await what();
    if (found || Date.now() > end) return found;
    await sleep(60);
  }
}

/** The drafts this browser keeps, with the bytes of a file as text that can be compared and sent. */
const drafts = (page) =>
  page.evaluate(
    () =>
      new Promise((done, failed) => {
        const open = indexedDB.open('rmh-tf2-hud', 1);
        open.onerror = () => failed(open.error);
        open.onsuccess = () => {
          const all = open.result.transaction('drafts').objectStore('drafts').getAll();
          all.onsuccess = () => {
            open.result.close();
            const plain = (data) => (data instanceof Uint8Array ? { bytes: [...data] } : data);
            done(
              all.result.map((draft) => ({ ...draft, files: draft.files.map(([path, data]) => [path, plain(data)]) })),
            );
          };
        };
      }),
  );

/** Puts a draft where the other editor keeps its own. The store is there once that editor has kept one. */
const bring = (page, draft) =>
  page.evaluate(
    (draft) =>
      new Promise((done, failed) => {
        const open = indexedDB.open('rmh-tf2-hud', 1);
        open.onupgradeneeded = () => {
          open.result.createObjectStore('drafts', { keyPath: 'id' });
          open.result.createObjectStore('tf-assets');
        };
        open.onerror = () => failed(open.error);
        open.onsuccess = () => {
          const files = draft.files.map(([path, data]) => [path, data?.bytes ? new Uint8Array(data.bytes) : data]);
          const all = open.result.transaction('drafts', 'readwrite');
          all.objectStore('drafts').put({ ...draft, files });
          all.oncomplete = () => done(open.result.close());
        };
      }),
    draft,
  );

/** The files of a draft in one order, to be compared. */
const same = (a, b) => {
  const sorted = (files) => JSON.stringify([...(files ?? [])].sort(([x], [y]) => (x < y ? -1 : 1)));
  return sorted(a) === sorted(b);
};
const names = (draft) => draft?.files.map(([path, data]) => `${path}${data === null ? ' (deleted)' : ''}`).join(', ');

/** Opens the editor and waits until the game's own files and the first picture are there. */
async function begin({ page, started }, url) {
  await page.addInitScript(
    (prefs) => localStorage.getItem('rmh-tf2-hud-prefs') ?? localStorage.setItem('rmh-tf2-hud-prefs', prefs),
    PREFS,
  );
  await page.goto(url);
  await started(page);
  await page.getByRole('application').waitFor();
  await page.waitForLoadState('networkidle');
}

const inspector = (page, key) => page.locator(`#set-${key}`);
const value = (page, key) => inspector(page, key).inputValue();
/** Where the picked panel is, as the inspector says it: `[wide, high, x, y]` in pixels of the game's screen. */
const place = async (page) => (await page.getByText(/^\d+×\d+ px at \(/).textContent()).match(/-?\d+/g).map(Number);
const picture = (page) => page.evaluate(() => document.querySelector('canvas[data-canvas]').toDataURL());

/** Shows a panel of the side by its name, through the tabs or the list that they become. */
async function show(page, name) {
  const tab = page.getByRole('tablist', { name: 'Editor tools' }).getByRole('tab', { name, exact: true });
  if (await page.locator('#right').isVisible()) {
    await page.locator('#right').click();
    await page.getByRole('option', { name, exact: true }).click();
  } else {
    await tab.click();
  }
}

async function pick(page, name) {
  await page.getByRole('tab', { name: 'Outline', exact: true }).click();
  await page
    .getByRole('region', { name: 'Outline' })
    .getByRole('button', { name: new RegExp(`^${name} `) })
    .first()
    .click();
  await show(page, 'Inspector');
  await page.getByRole('heading', { name, exact: true }).waitFor();
}

/** The lines of the file that are other than the game's own. */
async function changed(page, base, draft, path) {
  const text = draft?.files.find(([had]) => had === path)?.[1];
  if (typeof text !== 'string') return [`${path} is not in the draft: ${names(draft)}`];
  const own = await page.evaluate((url) => fetch(url).then((answer) => answer.text()), `${base}/tf2-hud/base/${path}`);
  const [a, b] = [own, text].map((all) => all.split('\n'));
  if (a.length !== b.length) return [`${b.length} lines in the place of ${a.length}`];
  return b.filter((line, at) => line !== a[at]).map((line) => line.trim().replace(/\s+/g, ' '));
}

/** A file that is picked in the tree's own dialog, at the place it is given. */
async function upload(page, name, bytes, to) {
  await page.getByRole('tab', { name: 'Files', exact: true }).click();
  await page.locator('#files-upload').setInputFiles({ name, mimeType: '', buffer: Buffer.from(bytes) });
  await page.getByLabel(`Destination for ${name}`).fill(to);
  await page.getByRole('dialog').getByRole('button', { name: 'Add', exact: true }).click();
  await page.getByRole('dialog').waitFor({ state: 'detached' });
}

/** A right click on a file, and one line of the menu. */
async function onFile(page, path, line) {
  const file = path.split('/').pop();
  await page.getByRole('tab', { name: 'Files', exact: true }).click();
  await page.getByRole('searchbox', { name: 'Search files' }).fill(path);
  await page
    .getByRole('region', { name: 'Files' })
    .getByRole('button', { name: new RegExp(`^${file}`) })
    .click({ button: 'right' });
  await page.getByRole('menuitem', { name: line }).click();
}

/** A HUD with a text that was edited, a file that is no text, a new one, and one that was deleted. */
async function mixed(page) {
  await pick(page, 'HudWeaponAmmo');
  await inspector(page, 'xpos').fill('r123');
  await upload(page, 'dot.png', [0x89, 0x50, 0x4e, 0x47, 0, 255, 128, 10, 13], 'materials/vgui/custom/dot.png');
  await upload(page, 'note.txt', '"ünï" "码"\r\n', 'scripts/note.txt');
  await onFile(page, HEALTH, 'Delete');
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  return until(async () => (await drafts(page)).find((draft) => draft.files.length === 4));
}

/** Tab until the keyboard is on something of this name. */
async function tabTo(page, name, most = 80) {
  const here = () =>
    page.evaluate(() => (document.activeElement?.ariaLabel ?? document.activeElement?.textContent ?? '').trim());
  for (let step = 0; step < most; step += 1) {
    if (name.test(await here())) return;
    await page.keyboard.press('Tab');
  }
  throw new Error(`the keyboard does not come to ${name}; it is at "${await here()}"`);
}

/** What is wider than the window, or beside it. */
const outside = (page) =>
  page.evaluate(() => {
    const over = document.documentElement.scrollWidth - innerWidth;
    const out = over > 0 ? [`${over}px wider than the window`] : [];
    for (const el of document.querySelectorAll('[role=dialog],[data-float],[role=tablist]:not([data-strip])')) {
      const { left, right, top, bottom } = el.getBoundingClientRect();
      if (left < -1 || right > innerWidth + 1 || top < -1 || bottom > innerHeight + 1)
        out.push(`${el.ariaLabel ?? el.id} is at ${[left, top, right, bottom].map(Math.round)}`);
    }
    return out;
  });

export default {
  async 'a panel is dragged, and undone'(all) {
    const { page, base, wrong } = all;
    await begin(all, base + EDITOR);
    await onFile(page, HEALTH, 'Preview this file');
    await pick(page, 'PlayerStatusHealthValue');
    const canvas = await page.getByRole('application').boundingBox();
    const by = canvas.width / 1920;
    const middle = async () => {
      const [wide, high, x, y] = await place(page);
      return { x: canvas.x + (x + wide / 2) * by, y: canvas.y + (y + high / 2) * by };
    };
    // A press picks what is on top there, which may be another one.
    const from = await middle();
    await page.mouse.click(from.x, from.y);
    const [xpos, ypos] = [await value(page, 'xpos'), await value(page, 'ypos')];
    const [wide, high, x, y] = await place(page);
    const before = await picture(page);
    // Small as it is, all of it is under its handles while it is picked.
    await page.getByRole('application').focus();
    await page.keyboard.press('Escape');
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x - 30, from.y - 20, { steps: 4 });
    await page.mouse.move(from.x - 90, from.y - 45, { steps: 6 });
    await page.mouse.up();
    // The screen's height is 480 of the file's units. A place from the right or from below grows as the panel goes away.
    const unit = canvas.height / 480;
    const units = (had) => Number(had.replace(/^[a-z]/, ''));
    const far = (had, pixels) => units(had) + (/^r/.test(had) ? pixels : -pixels) / unit;
    const moved = [await value(page, 'xpos'), await value(page, 'ypos')];
    if (Math.abs(far(xpos, 90) - units(moved[0])) > 1 || Math.abs(far(ypos, 45) - units(moved[1])) > 1)
      wrong.push(`from ${xpos}, ${ypos} it came to ${moved}`);
    const shown = await place(page);
    if (Math.abs(x - shown[2] - 90 / by) > 3 || Math.abs(y - shown[3] - 45 / by) > 3)
      wrong.push(`the inspector has it at ${shown}`);
    const after = await until(async () => ((await picture(page)) === before ? '' : picture(page)));
    if (!after) wrong.push('the preview is as it was');
    const draft = await until(async () => (await drafts(page))[0]);
    if (draft.files.length !== 1) wrong.push(`other files changed: ${names(draft)}`);
    const lines = await changed(page, base, draft, HEALTH);
    if (lines.length !== 2 || !moved.every((value) => lines.some((line) => line.includes(`"${value}"`))))
      wrong.push(`in the file: ${lines.join(' / ')}`);

    // All of the drag is one step. The outline's button has the keyboard, and no field.
    await page.keyboard.press('Control+z');
    const back = async () => (await value(page, 'xpos')) === xpos && (await value(page, 'ypos')) === ypos;
    if (!(await until(back, 2000)))
      wrong.push(`undone it is at ${await value(page, 'xpos')}, ${await value(page, 'ypos')}`);
    if (String(await place(page)) !== String([wide, high, x, y]))
      wrong.push(`undone, the inspector has it at ${await place(page)}`);
    if (!(await until(async () => (await picture(page)) === before, 2000)))
      wrong.push('undone, the preview is not as it was');
    await page.keyboard.press('Control+Shift+z');
    if (!(await until(async () => (await value(page, 'xpos')) === moved[0], 2000))) wrong.push('it is not done again');
    if (!(await until(async () => (await picture(page)) === after, 2000)))
      wrong.push('done again, the preview is another');
    // The arrow keys move it by a unit.
    await page.getByRole('application').focus();
    await page.keyboard.press('ArrowLeft');
    const nudged = moved[0].replace(/-?\d+$/, (had) => Number(had) + (/^r/.test(moved[0]) ? 1 : -1));
    if (!(await until(async () => (await value(page, 'xpos')) === nudged, 2000)))
      wrong.push(`an arrow key makes ${moved[0]} ${await value(page, 'xpos')}`);
  },

  async 'typing in a file changes the preview'(all) {
    const { page, base, wrong } = all;
    await begin(all, base + EDITOR);
    await pick(page, 'HudWeaponAmmo');
    const before = await place(page);
    await page.getByRole('button', { name: 'Show in code' }).click();
    const field = page.locator('[data-code-field]');
    await until(async () => (await field.inputValue()).length > 1000);
    await field.evaluate((field) => {
      const at = field.value.indexOf('r95', field.value.indexOf('HudWeaponAmmo'));
      field.focus();
      field.setSelectionRange(at + 1, at + 3);
    });
    await page.keyboard.type('195');
    await show(page, 'Inspector');
    if ((await value(page, 'xpos')) !== 'r195') wrong.push(`the inspector has ${await value(page, 'xpos')}`);
    const now = await until(async () => ((await place(page))[2] === before[2] ? null : place(page)));
    if (Math.abs((now?.[2] ?? 0) - before[2] + 225) > 1) wrong.push(`it went from ${before} to ${now}`);
    const lines = await changed(page, base, await until(async () => (await drafts(page))[0]), LAYOUT);
    if (lines.length !== 1 || !lines[0].includes('"r195"')) wrong.push(`in the file: ${lines.join(' / ')}`);
  },

  /** Both editors keep their drafts in one place. Here they are at two addresses, so the test carries them over. */
  async 'a draft goes to React and back'(all) {
    const { page, base, react, open, wrong } = all;
    if (!react) return;
    await begin(all, base + EDITOR);
    await page.getByRole('textbox', { name: 'HUD name' }).fill('Both ways');
    const ours = await mixed(page);
    if (!ours) return wrong.push(`the draft has ${names((await drafts(page))[0])}`);
    const kept = await page.evaluate(() => ({ ...localStorage }));

    const other = await open();
    await other.goto(`${react}/robots.txt`);
    await other.evaluate((kept) => Object.assign(localStorage, kept), kept);
    await bring(other, ours);
    await other.goto(`${react}${EDITOR}?draft=${ours.id}`);
    const name = other.getByRole('textbox', { name: 'HUD name' });
    await until(async () => (await name.inputValue().catch(() => '')) === 'Both ways', 20_000);
    if (!(await other.getByRole('button', { name: '4 changed files' }).isVisible()))
      wrong.push('React does not count four files');
    // It writes all of the draft anew after an edit, one that Rust made nothing of.
    await name.fill('From React');
    await other.getByRole('button', { name: 'New file' }).first().click();
    await other.getByLabel('Path').fill('resource/ui/react.res');
    await other.keyboard.press('Enter');
    const theirs = await until(async () =>
      (await drafts(other)).find((draft) => draft.meta.name === 'From React' && draft.files.length === 5),
    );
    const without = theirs?.files.filter(([path]) => path !== 'resource/ui/react.res');
    if (!same(without, ours.files)) wrong.push(`React has ${names(theirs)}`);
    if (!theirs) return;

    await bring(page, theirs);
    await page.goto(`${base}${EDITOR}?draft=${ours.id}`);
    const title = page.getByRole('textbox', { name: 'HUD name' });
    if (!(await until(async () => (await title.inputValue().catch(() => '')) === 'From React')))
      wrong.push('Rust does not open what React wrote');
    await title.fill('And back');
    const last = await until(async () => (await drafts(page)).find((draft) => draft.meta.name === 'And back'));
    if (!same(last?.files, theirs.files)) wrong.push(`back in Rust it has ${names(last)}`);
    if (last?.id !== ours.id) wrong.push('it is another draft now');
  },

  async 'a zip out, and in again'(all) {
    const { page, base, wrong } = all;
    await begin(all, base + EDITOR);
    await page.getByRole('textbox', { name: 'HUD name' }).fill('Zip & back');
    const draft = await mixed(page);
    if (!draft) return wrong.push(`the draft has ${names((await drafts(page))[0])}`);
    const zip = async (name) => {
      await page.getByRole('button', { name: 'Download', exact: true }).click();
      await page.getByRole('radio', { name }).check();
      const came = page.waitForEvent('download', { timeout: 60_000 });
      await page.getByRole('button', { name: 'Download zip' }).click();
      const stream = await (await came).createReadStream();
      const parts = [];
      for await (const part of stream) parts.push(part);
      await page.getByRole('dialog').waitFor({ state: 'detached' });
      return Buffer.concat(parts);
    };
    const [whole, part] = [await zip(/^Complete HUD/), await zip(/^Changed files only/)];
    const files = unzipSync(whole);
    const own = await page.evaluate(
      (url) => fetch(url).then((answer) => answer.json()),
      `${base}/tf2-hud/base/manifest.json`,
    );
    // Two that are new, one that is gone, and the three that go with every zip.
    const count = Object.keys(files).length;
    if (count !== own.files.length + 2 - 1 + 3) wrong.push(`${count} files of ${own.files.length}`);
    if (`zip_back/${HEALTH}` in files) wrong.push('a deleted file is in the zip');
    const text = strFromU8(files['zip_back/scripts/note.txt'] ?? new Uint8Array());
    if (text !== '"ünï" "码"\r\n') wrong.push(`the note is ${JSON.stringify(text)}`);

    // What was deleted cannot be told from a zip: React says no more either.
    const there = draft.files.filter(([, data]) => data !== null);
    for (const [what, zip] of [
      ['all of it', whole],
      ['the changes', part],
    ]) {
      await page.locator('#zip').setInputFiles({ name: 'Back.zip', mimeType: 'application/zip', buffer: zip });
      await page.getByRole('dialog').getByRole('button', { name: 'Import' }).click();
      const back = await until(async () => (await drafts(page)).find((draft) => draft.meta.name === 'Back'), 20_000);
      if (!same(back?.files, there)) wrong.push(`${what} came back as ${names(back)}`);
      await page.getByRole('textbox', { name: 'HUD name' }).fill('Seen');
      await until(async () => !(await drafts(page)).some((draft) => draft.meta.name === 'Back'));
    }
  },

  /** Against the site itself: its database, and its files in a folder where it has no other storage. */
  async 'a HUD in an account'(all) {
    const { page, base, started, wrong } = all;
    await begin(all, base + EDITOR);
    const title = `Browser check ${Date.now()}`;
    await page.getByRole('textbox', { name: 'HUD name' }).fill(title);
    await pick(page, 'HudWeaponAmmo');
    await inspector(page, 'xpos').fill('r101');
    await page.getByRole('button', { name: 'Save & share' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Version note (optional)').fill('the first');
    const made = page.waitForResponse(
      (answer) => answer.url().endsWith('/api/tf2-hud/huds') && answer.request().method() === 'POST',
    );
    await dialog.getByRole('button', { name: 'Save to account' }).click();
    const answer = await made;
    if (!answer.ok()) return wrong.push(`it is not saved: ${answer.status()} ${await answer.text()}`);
    const { id } = await answer.json();
    const path = `${base}/api/tf2-hud/huds/${id}`;
    /** What the account has of the file, now. */
    const saved = async () => {
      const hud = await (await page.request.get(path)).json();
      const file = await page.request.get(`${path}/file?path=${encodeURIComponent(LAYOUT)}&v=${hud.latestVersion}`);
      return { ...hud, xpos: /HudWeaponAmmo[^{]*\{[^}]*?"xpos"\s+"([^"]*)"/.exec(await file.text())?.[1] };
    };
    try {
      await dialog.getByRole('button', { name: 'Save new version' }).waitFor();
      const first = await saved();
      if (first.xpos !== 'r101' || first.title !== title || first.visibility !== 'PRIVATE')
        wrong.push(`the account has ${first.xpos} in "${first.title}", ${first.visibility}`);

      // A link that somebody opens who is nobody here.
      await dialog.getByRole('button', { name: 'Create share link' }).click();
      const link = await dialog.getByLabel('Private share link').inputValue();
      const visitor = await page
        .context()
        .browser()
        .newContext({ viewport: { width: 1280, height: 800 } });
      const seen = await visitor.newPage();
      seen.on('pageerror', (error) => wrong.push(`the visitor's script: ${error}`));
      await seen.goto(link);
      await started(seen);
      await seen.getByRole('heading', { name: title }).waitFor();
      await seen.getByRole('application').waitFor();
      if (await seen.getByRole('button', { name: 'Save & share' }).count()) wrong.push('the visitor can save it');
      // Its own page is nobody's while it is private, and anybody's who has the address after that.
      const own = `${base}/tf2/hud-editor/h/${first.slug}`;
      await seen.goto(own);
      await seen.getByText('could not be found').waitFor();
      await dialog.getByRole('button', { name: /^Visibility/ }).click();
      await page.getByRole('option', { name: /^Unlisted/ }).click();
      await dialog.getByRole('button', { name: 'Save new version' }).click();
      await until(async () => (await saved()).visibility === 'UNLISTED');
      for (const [width, language] of [[1280, 'en'], [390, 'en'], [390, 'ar']]) {
        await visitor.addCookies([{ name: 'rmh-lang', value: language, url: base }]);
        await seen.setViewportSize({ width, height: 844 });
        const answer = await seen.goto(own);
        if (!answer.headers()['server-timing']?.startsWith('rust')) wrong.push('React answered for the page of the HUD');
        await started(seen);
        await seen.getByRole('heading', { name: title }).waitFor();
        await seen.getByRole('application').waitFor();
        wrong.push(...(await outside(seen)).map((line) => `its page, ${width}, ${language}: ${line}`));
      }
      await visitor.addCookies([{ name: 'rmh-lang', value: 'en', url: base }]);
      // A copy to go on with.
      await seen.goto(`${base}${EDITOR}?fork=${id}`);
      await started(seen);
      const copy = seen.getByRole('textbox', { name: 'HUD name' });
      if (!(await until(async () => (await copy.inputValue().catch(() => '')) === `${title} (copy)`))) wrong.push('a visitor does not get a copy');
      await dialog.getByRole('button', { name: 'Revoke link' }).click();
      await page.getByText('Link revoked').waitFor();
      await seen.goto(link);
      await seen.getByText('could not be found').waitFor();
      await visitor.close();
      await dialog.getByRole('button', { name: 'Close' }).last().click();

      // An edit while a save is on its way is saved after it.
      let bodies = 0;
      await page.route(path, async (route) => {
        if (route.request().method() === 'PUT' && (bodies += 1) === 1) await sleep(1200);
        await route.continue();
      });
      await inspector(page, 'xpos').fill('r102');
      await page.keyboard.press('Control+s');
      await until(() => bodies);
      await inspector(page, 'xpos').fill('r103');
      if (!(await until(async () => (await saved()).xpos === 'r103', 12_000)))
        wrong.push(`the edit during a save is not saved: ${(await saved()).xpos} after ${bodies}`);
      if (!(await until(() => page.getByText('Saved to account').first().isVisible())))
        wrong.push('it does not say that it is saved');
      if ((await value(page, 'xpos')) !== 'r103') wrong.push(`the field has ${await value(page, 'xpos')}`);

      // The first version again.
      await page.getByRole('button', { name: 'Save & share' }).click();
      await dialog.getByText('the first').waitFor();
      await dialog.getByRole('button', { name: 'Restore v1', exact: true }).click();
      await page.getByText('Restored v1 as').waitFor();
      if ((await saved()).xpos !== 'r101') wrong.push(`restored, it has ${(await saved()).xpos}`);
      await page.goto(`${base}${EDITOR}?hud=${id}`);
      await started(page);
      if (
        !(await until(
          async () =>
            (await page
              .getByRole('textbox', { name: 'HUD name' })
              .inputValue()
              .catch(() => '')) === title,
        ))
      )
        wrong.push('the HUD does not open again');
      await pick(page, 'HudWeaponAmmo');
      if ((await value(page, 'xpos')) !== 'r101') wrong.push(`opened again, it has ${await value(page, 'xpos')}`);
    } finally {
      const gone = await page.request.delete(path);
      if (!gone.ok()) wrong.push(`it is not deleted: ${gone.status()}`);
      // The link was to be nothing.
      wrong.splice(0, wrong.length, ...wrong.filter((line) => !/^40[34] .*\/share\//.test(line)));
    }
  },

  async 'the keyboard alone'(all) {
    const { page, base, wrong } = all;
    await begin(all, base + EDITOR);
    await tabTo(page, /^Search files$/);
    await page.keyboard.type('hudplayerhealth');
    await tabTo(page, /^hudplayerhealth\.res$/);
    await page.keyboard.press('Shift+F10');
    const focused = () => page.evaluate(() => document.activeElement?.textContent?.trim());
    // Firefox sends that key to the page only when a person presses it.
    if (!(await until(async () => (await focused()) === 'Open', 1000))) {
      await tabTo(page, /^Actions for hudplayerhealth\.res$/);
      await page.keyboard.press('Enter');
    }
    await page.getByRole('menu').waitFor();
    await page.keyboard.press('p');
    if ((await focused()) !== 'Preview this file') wrong.push(`p goes to ${await focused()}`);
    await page.keyboard.press('Enter');
    await page.getByRole('application', { name: /hudplayerhealth\.res/ }).waitFor();
    await page.keyboard.press('Shift+Tab');
    await tabTo(page, /./, 1);
    // Back to the tabs on top of the tree.
    for (let step = 0; step < 60 && (await focused()) !== 'Files'; step += 1) await page.keyboard.press('Shift+Tab');
    await page.keyboard.press('ArrowRight');
    await tabTo(page, /^PlayerStatusHealthValue/);
    await page.keyboard.press('Enter');
    await tabTo(page, /^xpos$/, 200);
    const before = await place(page);
    await page.keyboard.press('Control+a');
    await page.keyboard.type('10');
    if ((await value(page, 'xpos')) !== '10') wrong.push(`the field has ${await value(page, 'xpos')}`);
    if (!(await until(async () => (await place(page))[2] !== before[2], 2000)))
      wrong.push('the panel stays where it was');
    const lines = await changed(page, base, await until(async () => (await drafts(page))[0]), HEALTH);
    if (lines.length !== 1 || !lines[0].includes('"10"')) wrong.push(`in the file: ${lines.join(' / ')}`);
  },

  async 'on a phone'(all) {
    const { page, base, wrong } = all;
    await page.setViewportSize({ width: 390, height: 844 });
    await begin(all, base + EDITOR);
    const hand = (name) => page.getByRole('tablist', { name: 'View' }).getByRole('tab', { name, exact: true }).click();
    const look = async (what) => wrong.push(...(await outside(page)).map((line) => `${what}: ${line}`));
    await look('the preview');
    await hand('Files');
    await page.getByRole('tab', { name: 'Outline', exact: true }).click();
    await page
      .getByRole('region', { name: 'Outline' })
      .getByRole('button', { name: /^HudWeaponAmmo / })
      .first()
      .click();
    await look('the outline');
    await hand('Edit');
    await show(page, 'Inspector');
    await inspector(page, 'ypos').fill('r77');
    await look('the inspector');
    const lines = await changed(page, base, await until(async () => (await drafts(page))[0]), LAYOUT);
    if (lines.length !== 1 || !lines[0].includes('"r77"')) wrong.push(`in the file: ${lines.join(' / ')}`);
    for (const tool of ['Blocks', 'Code', 'Scheme', 'Test', 'History', 'Changes', 'Problems', 'Assets']) {
      await show(page, tool);
      await look(tool);
    }
    for (const name of ['Download', 'Save & share', 'Command palette']) {
      await page.getByRole('button', { name, exact: true }).click();
      await page.getByRole('dialog').waitFor();
      await look(name);
      await page.keyboard.press('Escape');
      await page.getByRole('dialog').waitFor({ state: 'detached' });
    }
  },

  /** 44 pixels for a finger, wherever something can be pressed. */
  async 'for a finger'(all) {
    const { page, base, started, wrong } = all;
    const touch = await page
      .context()
      .browser()
      .newContext({ viewport: { width: 390, height: 844 }, hasTouch: true });
    const phone = await touch.newPage();
    try {
      await begin({ page: phone, started }, base + EDITOR);
      if (!(await phone.evaluate(() => matchMedia('(pointer: coarse)').matches))) return;
      const small = () =>
        phone.evaluate(() =>
          [...document.querySelectorAll('button,a[href],input:not([type=file]),select,textarea')]
            .filter((el) => el.checkVisibility({ visibilityProperty: true }) && !el.closest('[aria-hidden=true]'))
            .map((el) => [
              el,
              (el.type === 'checkbox' || el.type === 'radio'
                ? (el.closest('label') ?? el)
                : el
              ).getBoundingClientRect(),
            ])
            .filter(([, { width, height }]) => height > 0 && (height < 43.5 || width < 43.5))
            .map(
              ([el, { width, height }]) =>
                `${el.ariaLabel ?? el.textContent.trim()} is ${width.toFixed(0)} by ${height.toFixed(0)}`,
            ),
        );
      const look = async (what) => wrong.push(...(await small()).slice(0, 3).map((line) => `${what}: ${line}`));
      const hand = (name) => phone.getByRole('tablist', { name: 'View' }).getByRole('tab', { name, exact: true }).tap();
      await look('the preview');
      await hand('Files');
      await look('the files');
      await phone.getByRole('tab', { name: 'Outline', exact: true }).tap();
      await phone
        .getByRole('region', { name: 'Outline' })
        .getByRole('button', { name: /^HudWeaponAmmo / })
        .first()
        .tap();
      await look('the outline');
      await hand('Edit');
      for (const tool of [
        'Inspector',
        'Blocks',
        'Code',
        'Scheme',
        'Test',
        'History',
        'Changes',
        'Problems',
        'Assets',
      ]) {
        await show(phone, tool);
        await look(tool);
      }
    } finally {
      await touch.close();
    }
  },

  async 'in Arabic'(all) {
    const { page, base, started, wrong } = all;
    await page.context().addCookies([{ name: 'rmh-lang', value: 'ar', url: base }]);
    for (const width of [1280, 390]) {
      await page.setViewportSize({ width, height: 800 });
      await begin(all, base + EDITOR);
      await started(page);
      const look = async (what) => wrong.push(...(await outside(page)).map((line) => `${width}, ${what}: ${line}`));
      if ((await page.evaluate(() => document.documentElement.dir)) !== 'rtl') wrong.push('it is not right to left');
      await look('the page');
      if (width === 390) {
        await page.locator('[role=tablist]').last().getByRole('tab').nth(2).click();
      } else {
        // The files are on the side that is read first, and a line that is drawn makes them wider.
        const split = page.getByRole('separator').first();
        const side = async () => (await split.boundingBox()).x;
        const before = await side();
        if (before < width / 2) wrong.push(`the files end at ${before}`);
        await split.focus();
        await page.keyboard.press('ArrowLeft');
        if (!((await side()) < before)) wrong.push('an arrow to the left does not make the files wider');
      }
      const tools = page.locator('#right');
      if (await tools.isVisible()) {
        await tools.click();
        await look('the list of tools');
        await page.keyboard.press('Escape');
      }
      const ways = await page.evaluate(() =>
        [...document.querySelectorAll('canvas[data-canvas],[data-code]')].map((el) => getComputedStyle(el).direction),
      );
      if (ways.some((way) => way !== 'ltr')) wrong.push(`the picture and the code go ${ways}`);
      // The words of other languages are not in every copy of the repository.
      if (
        !(await page.evaluate(() => /command-palette/.test(document.getElementById('play-words')?.textContent ?? '')))
      )
        continue;
      const english = await page.evaluate(() =>
        [...document.querySelectorAll('button[aria-label]')]
          .map((el) => el.ariaLabel)
          .filter((name) => /^[A-Za-z &]{6,}$/.test(name)),
      );
      if (english.length) wrong.push(`not in Arabic: ${english.slice(0, 4).join(', ')}`);
    }
  },

  async 'without motion'(all) {
    const { page, base, wrong } = all;
    await page.addInitScript(() => localStorage.setItem('rmh-jelly-motion', 'still'));
    await begin(all, base + EDITOR);
    const moving = () =>
      page.evaluate(() =>
        document
          .getAnimations()
          .map((one) => `${one.animationName ?? one.transitionProperty} on ${one.effect.target.className}`),
      );
    await page.getByRole('tab', { name: 'Outline', exact: true }).click();
    let found = await moving();
    await page.getByRole('button', { name: 'Download', exact: true }).click();
    found = found.concat(await moving());
    // Colours may still fade: nothing goes anywhere.
    found = found.filter(
      (line) => !/^(color|background-color|border-.*color|opacity|outline-.*|fill|stroke) /.test(line),
    );
    if (found.length) wrong.push(...found.slice(0, 4));
  },
};
