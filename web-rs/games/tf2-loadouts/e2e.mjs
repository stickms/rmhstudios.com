/** What only a browser and the site's own routes can say of the TF2 loadouts (`testing/e2e/rust-games.mjs`). */

const DRAFTS = 'rmh-tf2-loadout-drafts';
const LOADOUTS = '/api/tf2-loadout/loadouts';

/** A pyramid as a model file, so that something stands there without the game's own files. */
function model() {
  const corners = [
    [-8, 0, -8],
    [8, 0, -8],
    [8, 0, 8],
    [-8, 0, 8],
    [0, 24, 0],
  ];
  const sides = [0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0, 4, 0, 2, 1, 0, 3, 2];
  const at = Buffer.from(new Float32Array(sides.flatMap((corner) => corners[corner])).buffer);
  const out = Buffer.from(
    new Float32Array(sides.flatMap((corner) => [corners[corner][0] / 12, 0.5, corners[corner][2] / 12])).buffer,
  );
  const said = JSON.stringify({
    asset: { version: '2.0' },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ mesh: 0 }],
    meshes: [{ primitives: [{ attributes: { POSITION: 0, NORMAL: 1 }, material: 0 }] }],
    materials: [{ pbrMetallicRoughness: { baseColorFactor: [0.8, 0.3, 0.1, 1], metallicFactor: 0 } }],
    accessors: [
      { bufferView: 0, componentType: 5126, count: sides.length, type: 'VEC3', min: [-8, 0, -8], max: [8, 24, 8] },
      { bufferView: 1, componentType: 5126, count: sides.length, type: 'VEC3' },
    ],
    bufferViews: [
      { buffer: 0, byteOffset: 0, byteLength: at.length },
      { buffer: 0, byteOffset: at.length, byteLength: out.length },
    ],
    buffers: [{ byteLength: at.length + out.length }],
  });
  const json = Buffer.from(said.padEnd(Math.ceil(said.length / 4) * 4));
  const part = (kind, bytes) => Buffer.concat([Buffer.from(new Uint32Array([bytes.length, kind]).buffer), bytes]);
  const parts = Buffer.concat([part(0x4e4f534a, json), part(0x004e4942, Buffer.concat([at, out]))]);
  return Buffer.concat([Buffer.from(new Uint32Array([0x46546c67, 2, 12 + parts.length]).buffer), parts]);
}

/** Somebody else, signed in: what is shared is liked and copied by them. */
async function somebodyElse(page, base) {
  const context = await page
    .context()
    .browser()
    .newContext({ viewport: { width: 1280, height: 900 }, serviceWorkers: 'block' });
  context.setDefaultTimeout(8000);
  const data = { name: 'Rust reader', email: 'rust-loadouts-reader@example.test', password: 'rust-pages-local-only' };
  for (const way of ['sign-in', 'sign-up', 'sign-in']) {
    const answer = await context.request.post(`${base}/api/auth/${way}/email`, { data, headers: { origin: base } });
    if (answer.ok()) return context;
    // Run again and again, this is what the site keeps guessers out with.
    if (answer.status() === 429)
      await new Promise((done) => setTimeout(done, (Number(answer.headers()['x-retry-after'] ?? 0) + 1) * 1000));
  }
  throw new Error('the second member could not sign in');
}

const pick = async (page, slot, words) => {
  await page.getByRole('button', { name: new RegExp(`^${slot}:`) }).click();
  await page.locator('[data-picker] input[type=search]').fill(words);
  await page.locator('[data-picker] li').getByRole('button', { name: words, exact: true }).click();
};

export default {
  async 'saved, shared, liked and copied by the real routes'({ page, started, base, react, wrong }) {
    await page.setViewportSize({ width: 1280, height: 900 });
    const title = `Wave ${Date.now()}`;
    const made = [];
    const answer = (method, end) =>
      page.waitForResponse((one) => one.request().method() === method && new URL(one.url()).pathname.endsWith(end));
    let other;
    try {
      await page.goto(`${base}/tf2/loadout?class=soldier`);
      await started(page);
      await pick(page, 'Cosmetic 1', "Soldier's Stash");
      await page.getByRole('button', { name: 'Save loadout' }).click();
      const dialog = page.getByRole('dialog');
      await dialog.getByRole('textbox', { name: 'Title' }).fill(title);
      await dialog.getByRole('textbox', { name: 'Description' }).fill('Made by a check.');
      await dialog.getByRole('button', { name: /Visibility|Private/ }).click();
      await page.getByRole('option', { name: 'Public (workshop)' }).click();
      const [saved] = await Promise.all([
        answer('POST', LOADOUTS),
        dialog.getByRole('button', { name: 'Save', exact: true }).click(),
      ]);
      if (saved.status() !== 201) return void wrong.push(`saving answers ${saved.status()}: ${await saved.text()}`);
      const loadout = await saved.json();
      made.push([page, loadout.id]);
      await dialog.waitFor({ state: 'detached' });
      if (!page.url().includes(`id=${loadout.id}`)) wrong.push(`the address is ${page.url()}`);
      if (!loadout.slots.cosmetic1 || !loadout.slots.primary) wrong.push(`saved ${JSON.stringify(loadout.slots)}`);

      // Opened again it is the same, and a change of it is a change of the one that is there.
      await page.reload();
      await started(page);
      await page.getByRole('button', { name: "Cosmetic 1: Soldier's Stash" }).waitFor();
      await pick(page, 'Melee', 'Equalizer');
      await page.getByRole('button', { name: 'Save changes' }).click();
      const [changed] = await Promise.all([
        answer('PUT', `/${loadout.id}`),
        dialog.getByRole('button', { name: 'Save', exact: true }).click(),
      ]);
      if (!changed.ok()) wrong.push(`changing answers ${changed.status()}`);
      if (react) {
        // React opens what this page saved.
        const theirs = await page.context().newPage();
        await theirs.goto(`${react}/tf2/loadout?id=${loadout.id}`);
        await theirs.getByRole('button', { name: 'Melee: Equalizer' }).waitFor({ timeout: 20_000 });
        await theirs.close();
      }

      other = await somebodyElse(page, base);
      const reader = await other.newPage();
      reader.on('pageerror', (error) => wrong.push(`script: ${error}`));
      await reader.goto(`${base}/tf2/loadout/l/${loadout.slug}`);
      await started(reader);
      await reader.getByRole('heading', { name: title }).last().waitFor();
      await reader.getByRole('button', { name: 'Like · 0' }).click();
      await reader.getByRole('button', { name: 'Liked · 1' }).waitFor();
      await reader.reload();
      await started(reader);
      await reader.getByRole('button', { name: 'Liked · 1' }).click();
      await reader.getByRole('button', { name: 'Like · 0' }).waitFor();
      await reader.getByRole('button', { name: 'Edit a copy' }).click();
      await reader.waitForURL(/\/tf2\/loadout\?id=/);
      const copy = new URL(reader.url()).searchParams.get('id');
      made.unshift([reader, copy]);
      if (copy === loadout.id) wrong.push('the copy is the loadout itself');
      await started(reader);
      await reader.getByRole('button', { name: 'Melee: Equalizer' }).waitFor();
      const theirs = await (await other.request.get(`${base}${LOADOUTS}/${copy}`)).json();
      if (theirs.visibility !== 'PRIVATE' || theirs.forkOf?.id !== loadout.id)
        wrong.push(`the copy is ${JSON.stringify(theirs).slice(0, 300)}`);
      // A copy is private: whoever made the first does not see it, and is told so.
      const before = wrong.length;
      await page.goto(`${base}/tf2/loadout/l/${theirs.slug}`);
      await started(page);
      await page.getByText('This loadout does not exist or is private.').waitFor();
      wrong.splice(before, wrong.length, ...wrong.slice(before).filter((line) => !line.includes('404')));
    } finally {
      for (const [who, id] of made)
        await who.evaluate((path) => fetch(path, { method: 'DELETE' }), `${LOADOUTS}/${id}`).catch(() => {});
      await other?.close();
    }
  },

  /** `lib/tf2-loadout/local-drafts.ts`. */
  async 'a draft goes to React and back'({ page, open, started, base, react, wrong }) {
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.goto(`${base}/tf2/loadout?class=scout`);
    await started(page);
    await pick(page, 'Melee', 'Sandman');
    const kept = await page.evaluate((key) => JSON.parse(localStorage.getItem(key)), DRAFTS);
    if (kept?.scout?.melee?.item !== 44) wrong.push(`the draft is ${JSON.stringify(kept)}`);
    if (!react) return;
    // Another port is another storage.
    const theirs = await open();
    await theirs.setViewportSize({ width: 1280, height: 900 });
    await theirs.goto(`${react}/robots.txt`);
    await theirs.evaluate(([key, all]) => localStorage.setItem(key, all), [DRAFTS, JSON.stringify(kept)]);
    await theirs.goto(`${react}/tf2/loadout?class=scout`);
    await theirs.getByRole('button', { name: 'Melee: Sandman' }).waitFor({ timeout: 20_000 });
    await theirs.getByRole('button', { name: 'Clear', exact: true }).click();
    await theirs.waitForFunction((key) => !JSON.parse(localStorage.getItem(key)).scout?.melee, DRAFTS);
    const back = await theirs.evaluate((key) => localStorage.getItem(key), DRAFTS);
    await page.evaluate(([key, all]) => localStorage.setItem(key, all), [DRAFTS, back]);
    await page.reload();
    await started(page);
    // A class that was emptied stays empty.
    await page.getByRole('button', { name: 'Melee: empty' }).waitFor();
  },

  async 'what is worn stands there, and is turned around'({ page, started, base, wrong }) {
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.route('**/api/tf2-loadout/models', (route) => route.fulfill({ json: { ids: ['class_scout', '44'] } }));
    await page.route('**/api/tf2-loadout/models/*', (route) => {
      if (route.request().url().includes('anims.json')) return route.fulfill({ json: { clips: {}, taunts: {} } });
      return route.fulfill({ body: model(), contentType: 'model/gltf-binary' });
    });
    await page.goto(`${base}/tf2/loadout?class=scout`);
    await started(page);
    const figure = page.locator('#stage-player');
    const reset = page.getByRole('button', { name: 'Reset view' }).first();
    await reset.waitFor({ timeout: 15_000 });
    const colours = async () => {
      const shot = (await figure.screenshot()).toString('base64');
      return page.evaluate(async (data) => {
        const picture = await createImageBitmap(new Blob([Uint8Array.from(atob(data), (one) => one.charCodeAt(0))]));
        const flat = Object.assign(document.createElement('canvas'), { width: picture.width, height: picture.height });
        const pen = flat.getContext('2d');
        pen.drawImage(picture, 0, 0);
        const { data: all } = pen.getImageData(0, 0, flat.width, flat.height);
        const seen = new Set();
        for (let at = 0; at < all.length; at += 4) seen.add((all[at] << 16) | (all[at + 1] << 8) | all[at + 2]);
        return seen.size;
      }, shot);
    };
    if ((await colours()) < 8) wrong.push('nothing stands on the canvas');
    await figure.focus();
    await page.keyboard.press('ArrowLeft');
    await reset.click();
    await page.getByRole('button', { name: /^Melee:/ }).click();
    await page.locator('[data-picker] input[type=search]').fill('Sandman');
    await page.locator('[data-picker] li').getByRole('button', { name: 'Sandman', exact: true }).click();
    await page.waitForFunction(() =>
      performance.getEntriesByType('resource').some((one) => /models\/44\.glb/.test(one.name)),
    );
    // One that does not come says so, and the page goes on.
    await page.unroute('**/api/tf2-loadout/models/*');
    await page.route('**/api/tf2-loadout/models/*', (route) =>
      route.fulfill({ body: 'nothing', contentType: 'model/gltf-binary' }),
    );
    await page.reload();
    await started(page);
    await page.getByText('This model could not be loaded.').first().waitFor();
    await page.getByRole('tab', { name: 'Soldier', exact: true }).click();
    await page.getByText('The 3D player is not available yet.').waitFor();
  },
};
