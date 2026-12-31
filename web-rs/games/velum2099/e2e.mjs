/** What only a browser can say of VELUM 2099 (`testing/e2e/rust-games.mjs`): its canvas, its keys and its download. */
import { readFile } from 'node:fs/promises';

const line = (page, name) => page.getByRole('button', { name });

/** Through the boot to the menu, and into a drive. */
async function drive(page, base, game) {
  await page.goto(base + game.path);
  await line(page, /SOLO DRIVE/).click({ timeout: 60_000 });
  await page.getByText('KM/H').waitFor();
}

export default {
  async 'a drive begins, the car goes and the menu comes back'({ page, base, game, wrong }) {
    await drive(page, base, game);
    await page.keyboard.down('w');
    await page.waitForFunction(() => Number(document.querySelector('.nd-speed .v')?.textContent) > 20, null, {
      timeout: 60_000,
    });
    await page.keyboard.up('w');
    // A picture: a city has many colours, a canvas with nothing on it one.
    const shot = await page.screenshot({ clip: { x: 0, y: 200, width: 1000, height: 400 } });
    if (shot.length < 30_000) wrong.push(`the city is a picture of ${shot.length} bytes`);
    await page.keyboard.press('Escape');
    await line(page, /SOLO DRIVE/).waitFor();
  },

  async 'a frame is captured and exported'({ page, base, game, wrong }) {
    await drive(page, base, game);
    await page.keyboard.press('c');
    await page.waitForTimeout(3000);
    await page.keyboard.press('Escape');
    const [download] = await Promise.all([
      page.waitForEvent('download', { timeout: 20_000 }),
      line(page, /EXPORT/).click(),
    ]);
    const zip = await readFile(await download.path());
    if (!/^neurodrive_data_\d+\.zip$/.test(download.suggestedFilename())) wrong.push(download.suggestedFilename());
    for (const part of ['manifest.json', 'frames/frame_00000.jpg', 'masks/mask_00000.png', '"steering_angle": 0'])
      if (!zip.includes(part)) wrong.push(`the archive has no ${part}`);
    // The frame is a JPEG of something.
    const at = zip.indexOf(Buffer.from([0xff, 0xd8, 0xff]));
    if (at < 0 || zip.length < 4000) wrong.push(`no picture in ${zip.length} bytes`);
  },

  async 'the console keeps a setting'({ page, base, game }) {
    await page.goto(base + game.path);
    await line(page, /SETTINGS/).click({ timeout: 60_000 });
    await page.getByRole('textbox').fill('/fov 90');
    await page.keyboard.press('Enter');
    await page.getByText('fov = 90').waitFor();
    await page.reload();
    await line(page, /SETTINGS/).click({ timeout: 60_000 });
    await page.getByText(/fov \.+ 90/).waitFor();
  },
};
