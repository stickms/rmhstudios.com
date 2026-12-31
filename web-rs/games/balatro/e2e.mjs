/**
 * What only a browser can say of /balatro (`testing/e2e/rust-games.mjs`): love.js runs, the saves are kept where the
 * React page keeps them, and the export is a zip of the save folder. A member's: the visitor's redirect is the
 * server's test (`crates/server/src/play.rs`).
 */
const boot = async (page, started) => {
  await started(page);
  await page.locator('.balatro-boot').waitFor({ state: 'detached', timeout: 90_000 });
};

/** The save directory as IndexedDB keeps it (IDBFS), by path. */
const kept = (page) =>
  page.evaluate(
    () =>
      new Promise((resolve) => {
        const open = indexedDB.open('/home/web_user/love');
        open.onsuccess = () => {
          const db = open.result;
          if (!db.objectStoreNames.contains('FILE_DATA')) return resolve([]);
          const keys = db.transaction('FILE_DATA').objectStore('FILE_DATA').getAllKeys();
          keys.onsuccess = () => resolve(keys.result.filter((key) => key.endsWith('.jkr')));
        };
      }),
  );

export default {
  async 'the game starts and is saved'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await boot(page, started);
    await page.waitForFunction(() => document.querySelector('#canvas').width > 300);
    await page.waitForTimeout(3000);
    const download = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Export saves' }).click();
    if ((await download).suggestedFilename() !== 'balatro-saves.zip') wrong.push('the export has another name');
    if (!(await kept(page)).length) wrong.push('nothing is kept in IndexedDB');
  },

  async 'the toolbar is reached by keyboard and leaves'({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await boot(page, started);
    await page.getByRole('button', { name: 'Quit' }).focus();
    if (!(await page.getByRole('tooltip').first().isVisible())) wrong.push('the focused button says nothing');
    await page.keyboard.press('Enter');
    await page.waitForURL(/\/games/);
  },
};
