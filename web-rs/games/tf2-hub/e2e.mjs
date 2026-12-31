/** What only a browser can say of the TF2 menu and lists (`testing/e2e/rust-games.mjs`). */

import { zipSync, strToU8 } from 'fflate';

/** The drafts the browser keeps, as React's editor reads them. */
const drafts = (page) =>
  page.evaluate(
    () =>
      new Promise((done, failed) => {
        const open = indexedDB.open('rmh-tf2-hud', 1);
        open.onerror = () => failed(open.error);
        open.onsuccess = () => {
          const all = open.result.transaction('drafts').objectStore('drafts').getAll();
          all.onsuccess = () => done(all.result.map(({ id, meta, files }) => ({ id, meta, files })));
        };
      }),
  );

const focused = (page) => page.evaluate(() => document.activeElement?.textContent.trim());

export default {
  async 'the workshop by keyboard'({ page, started, base, wrong }) {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto(`${base}/tf2/workshop?type=loadouts`);
    await started(page);
    const asked = (what) => page.waitForRequest((request) => request.url().includes(what));
    const button = page.getByRole('button', { name: /^Class/ });
    await button.focus();
    await page.keyboard.press('ArrowDown');
    await page.getByRole('option', { name: 'All classes' }).waitFor();
    if ((await focused(page)) !== 'All classes') wrong.push(`the menu begins at ${await focused(page)}`);
    await page.keyboard.press('m');
    if ((await focused(page)) !== 'Medic') wrong.push(`m goes to ${await focused(page)}`);
    await page.keyboard.press('Escape');
    await page.getByRole('listbox').waitFor({ state: 'detached' });
    if (!/Class/.test(await page.evaluate(() => document.activeElement?.ariaLabel ?? '')))
      wrong.push('the keyboard does not go back to the button');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('End');
    const spy = asked('tfClass=spy');
    await page.keyboard.press('Enter');
    await spy;
    // A press elsewhere closes it.
    await button.click();
    await page.getByRole('listbox').waitFor();
    await page.mouse.click(5, 700);
    await page.getByRole('listbox').waitFor({ state: 'detached' });
    // The tabs.
    await page.getByRole('tab', { name: 'Loadouts' }).focus();
    const huds = asked('/api/tf2-hud/huds');
    await page.keyboard.press('ArrowLeft');
    await huds;
    await page.waitForURL('**/tf2/workshop?type=huds');
    if ((await focused(page)) !== 'HUDs') wrong.push('the arrow key does not take the keyboard along');
    const found = asked('q=glass');
    await page.getByRole('searchbox').fill('glass');
    await found;
  },

  async 'tabs that do not fit are a menu'({ page, started, base, wrong }) {
    await page.setViewportSize({ width: 320, height: 700 });
    await page.goto(`${base}/tf2/workshop`);
    await started(page);
    await page.locator('#sort').click();
    const box = await page.getByRole('option', { name: 'Newest' }).boundingBox();
    if (!box || box.x < 0 || box.x + box.width > 320 || box.y + box.height > 700)
      wrong.push(`the menu is at ${JSON.stringify(box)}`);
    const over = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    if (over > 0) wrong.push(`${over}px wider than the window`);
  },

  /** The record is what React's editor writes and reads (`lib/tf2-hud/local-drafts.ts`). */
  async 'a zip becomes a draft'({ page, started, base, wrong }) {
    await page.goto(`${base}/tf2/hud-editor`);
    await started(page);
    const text = '"Resource/UI/HudPlayerClass.res" { "HudPlayerClass" { "xpos" "12" } }';
    const zip = zipSync({
      'My HUD/resource/ui/hudplayerclass.res': strToU8(text),
      'My HUD/readme.txt': strToU8('hello'),
    });
    await page.route('**/tf2/hud-editor/editor?draft=*', (route) =>
      route.fulfill({
        body: '<!doctype html><style>@view-transition{navigation:auto}</style>the editor',
        contentType: 'text/html',
      }),
    );
    await page
      .locator('#zip')
      .setInputFiles({ name: 'Glass.zip', mimeType: 'application/zip', buffer: Buffer.from(zip) });
    await page.waitForURL('**/tf2/hud-editor/editor?draft=*');
    const [draft] = await drafts(page);
    if (draft?.meta.name !== 'Glass' || draft.files.length !== 1 || draft.files[0][1] !== text)
      wrong.push(`the draft is ${JSON.stringify(draft).slice(0, 300)}`);
    if (!page.url().endsWith(draft?.id)) wrong.push('the editor is opened with another draft');
    await page.goto(`${base}/tf2/hud-editor/mine`);
    await page.getByRole('link', { name: 'Glass' }).waitFor();
    await page.getByRole('button', { name: 'Delete draft Glass' }).click();
    await page.getByText('No local drafts.').waitFor();
    if ((await drafts(page)).length) wrong.push('a deleted draft is still kept');
    // The game's own files are asked for first, and are not there until a sync has brought them.
    wrong.splice(0, wrong.length, ...wrong.filter((line) => !line.includes('/api/tf2-hud/base/manifest.json')));
  },
};
