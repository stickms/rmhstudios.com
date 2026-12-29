// ─────────────────────────────────────────────────────────────────────────────
// Browser check of /mjify (the app, not the idle takeover).
//
//   CHROMIUM_PATH=/path/to/chrome BASE_URL=http://localhost:7005 node testing/e2e/mjify-app.mjs
//
// Checks: server HTML; the stage paints and its frame loop ends by itself; Play restarts it; Reverse changes the
// picture; an uploaded image solves into a preset that survives a reload and can be deleted; a GIF export is a
// 400 x 400 GIF with 100..140 frames; a cancelled solve restores the previous preset and a second solve completes;
// focus reaches Cancel after Start and returns to "MJify an image" after a solve, a cancel or Escape; the dialog keeps
// a typed name and can return to the default target; an untouched name follows a new source image; an unreadable file
// is reported; drawing changes the canvas; no console error or CSP violation; WebGL2 missing shows the EmptyState.
// Limits are sized for a software-GL machine (about 6 frames a second at 1280 px); set MJIFY_E2E_SLOW=1 to triple
// them. Exits 1 on the first failure.
// ─────────────────────────────────────────────────────────────────────────────
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromium } from 'playwright';

const BASE = (process.env.BASE_URL ?? 'http://localhost:7005').replace(/\/$/, '');
const K = process.env.MJIFY_E2E_SLOW ? 3 : 1;
const ALTAIR = new URL('../../features/mjify/assets/presets/altair.png', import.meta.url).pathname;
const NIGHTRAIL = new URL('../../features/mjify/assets/presets/nightrail.png', import.meta.url).pathname;
const ARGS = ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'];
const VIEWPORT = { width: 700, height: 900 };

const step = (name) => console.log(`- ${name}`);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/**
 * Runs before any page script: tracks pending animation frames that the sim runner requested (found by its source
 * file in the stack; the site's own globe also requests frames and is not what is measured here).
 */
function trackFrames() {
  const pending = new Set();
  let tracked = 0;
  const request = window.requestAnimationFrame.bind(window);
  const cancel = window.cancelAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => {
    const mine = /sim-runner/.test(new Error().stack ?? '');
    const id = request((t) => {
      pending.delete(id);
      cb(t);
    });
    if (mine) {
      pending.add(id);
      tracked++;
    }
    return id;
  };
  window.cancelAnimationFrame = (id) => {
    pending.delete(id);
    cancel(id);
  };
  Object.defineProperty(window, '__pendingFrames', { get: () => pending.size });
  Object.defineProperty(window, '__trackedFrames', { get: () => tracked });
}

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined, args: ARGS });
const problems = [];

async function newPage(context, { noWebgl = false } = {}) {
  const page = await context.newPage();
  page.on('console', (m) => {
    if (m.type() === 'error') problems.push(`console: ${m.text()}`);
  });
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
  await page.addInitScript(trackFrames);
  // The cookie notice is drawn over the stage in screenshots and moves with the scroll position, so it is hidden.
  await page.addInitScript(() => {
    const style = document.createElement('style');
    style.textContent = '[data-floating="cookie"] { display: none !important; }';
    document.addEventListener('DOMContentLoaded', () => document.head.append(style));
  });
  await page.addInitScript(() => {
    window.__csp = [];
    document.addEventListener('securitypolicyviolation', (e) =>
      window.__csp.push(`${e.violatedDirective} ${e.blockedURI}`),
    );
  });
  if (noWebgl) {
    await page.addInitScript(() => {
      const original = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (type, ...rest) {
        return type === 'webgl2' ? null : original.call(this, type, ...rest);
      };
    });
  }
  return page;
}

/** Fraction of non-black pixels of the stage canvas, read from a screenshot. */
async function litFraction(page) {
  const png = await page.getByTestId('mjify-stage').locator('canvas').screenshot();
  return page.evaluate(async (b64) => {
    const img = new Image();
    img.src = `data:image/png;base64,${b64}`;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = img.width;
    c.height = img.height;
    const ctx = c.getContext('2d');
    ctx.drawImage(img, 0, 0);
    const d = ctx.getImageData(0, 0, c.width, c.height).data;
    let lit = 0;
    for (let i = 0; i < d.length; i += 4) if (d[i] + d[i + 1] + d[i + 2] > 24) lit++;
    return lit / (d.length / 4);
  }, png.toString('base64'));
}

async function canvasPng(page) {
  return page.getByTestId('mjify-stage').locator('canvas').screenshot();
}

/** Fraction of pixels that differ between two PNG buffers (1 if their sizes differ); 0 when byte-identical. */
async function pixelDifference(page, a, b) {
  if (a.equals(b)) return 0;
  return page.evaluate(
    async ([x, y]) => {
      const read = async (b64) => {
        const img = new Image();
        img.src = `data:image/png;base64,${b64}`;
        await img.decode();
        const c = document.createElement('canvas');
        c.width = img.width;
        c.height = img.height;
        const ctx = c.getContext('2d');
        ctx.drawImage(img, 0, 0);
        return ctx.getImageData(0, 0, c.width, c.height);
      };
      const [p, q] = [await read(x), await read(y)];
      if (p.width !== q.width || p.height !== q.height) return 1;
      let diff = 0;
      for (let i = 0; i < p.data.length; i += 4) {
        if (p.data[i] !== q.data[i] || p.data[i + 1] !== q.data[i + 1] || p.data[i + 2] !== q.data[i + 2]) diff++;
      }
      return diff / (p.data.length / 4);
    },
    [a.toString('base64'), b.toString('base64')],
  );
}

async function canvasHash(page) {
  const png = await page.getByTestId('mjify-stage').locator('canvas').screenshot();
  return png.toString('base64');
}

async function waitFramesStop(page, limitMs) {
  const deadline = Date.now() + limitMs;
  let quietSince = null;
  while (Date.now() < deadline) {
    const pending = await page.evaluate(() => window.__pendingFrames);
    if (pending === 0) {
      quietSince ??= Date.now();
      if (Date.now() - quietSince >= 2000) return;
    } else {
      quietSince = null;
    }
    await sleep(250);
  }
  assert.fail(`frame loop still running after ${limitMs} ms`);
}

async function presetOptions(page) {
  await page.getByTestId('mjify-preset').click();
  const names = await page.getByRole('option').allInnerTexts();
  await page.keyboard.press('Escape');
  return names.map((n) => n.trim());
}

/** The data-testids of the visible primary buttons in the controls column (the page's own, not a dialog's). */
async function primaryButtons(page) {
  return page.evaluate(() => {
    const column = document.querySelector('[data-testid="mjify-play"]')?.closest('.min-w-0');
    return [...(column?.querySelectorAll('[data-variant="primary"]') ?? [])]
      .filter((el) => el.getClientRects().length > 0)
      .map((el) => el.getAttribute('data-testid'));
  });
}

const activeTestId = (page) => page.evaluate(() => document.activeElement?.getAttribute('data-testid') ?? null);

/** Set the Resolution slider in the open dialog: Home (64), then `steps` presses of ArrowRight (32 each), or End (256). */
async function setResolution(page, how) {
  const dialog = page.getByRole('dialog');
  if ((await dialog.getByRole('slider', { name: /Resolution/ }).count()) === 0) {
    await dialog.getByRole('button', { name: 'Advanced' }).click();
  }
  const thumb = dialog.getByRole('slider', { name: /Resolution/ });
  await thumb.focus();
  if (how === 'max') {
    await page.keyboard.press('End');
  } else {
    await page.keyboard.press('Home');
    for (let i = 0; i < (128 - 64) / 32; i++) await page.keyboard.press('ArrowRight');
  }
}

/**
 * A solve at the default size can finish between two polls of a locator, so the progress bar is watched from
 * inside the page: `window.__sawProgress` turns true when one is in the document.
 */
async function watchProgress(page) {
  await page.evaluate(() => {
    window.__sawProgress = false;
    window.__progressWatch?.disconnect();
    const seen = () => {
      if (document.querySelector('[role="progressbar"]')) window.__sawProgress = true;
    };
    window.__progressWatch = new MutationObserver(seen);
    window.__progressWatch.observe(document.body, { childList: true, subtree: true });
    seen();
  });
}

async function waitReady(page) {
  await page.waitForFunction(() => document.querySelector('[data-testid="mjify-play"]')?.disabled === false, null, {
    timeout: 60_000 * K,
  });
}

function parseGif(buf) {
  assert.equal(buf.subarray(0, 6).toString('latin1'), 'GIF89a', 'GIF header');
  const width = buf.readUInt16LE(6);
  const height = buf.readUInt16LE(8);
  const flags = buf[10];
  let p = 13;
  if (flags & 0x80) p += 3 * (1 << ((flags & 7) + 1));
  let frames = 0;
  const skipSub = () => {
    while (buf[p] !== 0) p += buf[p] + 1;
    p++;
  };
  while (p < buf.length) {
    const b = buf[p++];
    if (b === 0x3b) break;
    if (b === 0x21) {
      p++;
      skipSub();
    } else if (b === 0x2c) {
      frames++;
      const f = buf[p + 8];
      p += 9;
      if (f & 0x80) p += 3 * (1 << ((f & 7) + 1));
      p++;
      skipSub();
    } else {
      assert.fail(`unexpected GIF block 0x${b.toString(16)}`);
    }
  }
  return { width, height, frames };
}

try {
  const context = await browser.newContext({ viewport: VIEWPORT, acceptDownloads: true });

  step('server HTML carries the title and description');
  const html = await (await fetch(`${BASE}/mjify`)).text();
  assert.ok(html.includes('MJify'), 'title in server HTML');
  assert.ok(html.includes('Turn any image into Marlon Jack.'), 'description in server HTML');

  const page = await newPage(context);
  await page.goto(`${BASE}/mjify`);
  // The first visit compiles on demand in a dev server; wait for the page to be usable.
  await waitReady(page);

  step('the stage paints');
  assert.deepEqual(await primaryButtons(page), ['mjify-new'], 'first use: "MJify an image" is the one primary button');
  const lit = await litFraction(page);
  console.log(`  lit fraction ${lit.toFixed(2)}`);
  assert.ok(lit > 0.2, `stage mostly black (${lit})`);

  step('the frame loop stops by itself');
  const stopStart = Date.now();
  await waitFramesStop(page, 50_000 * K);
  console.log(`  stopped after ${Math.round((Date.now() - stopStart) / 1000)} s`);

  step('Play restarts it');
  await page.getByTestId('mjify-play').click();
  await page.waitForFunction(() => window.__pendingFrames > 0, null, { timeout: 5000 * K });
  // The attribution reads stack file names (sim-runner), so it needs the dev server; a build has no such names.
  assert.ok((await page.evaluate(() => window.__trackedFrames)) > 0, 'no frame was attributed to sim-runner');
  await waitFramesStop(page, 50_000 * K);

  step('Reverse changes the first frame');
  const settled = await canvasHash(page);
  await page.getByTestId('mjify-reverse').click();
  await sleep(1500);
  const afterReverse = await canvasHash(page);
  assert.notEqual(afterReverse, settled, 'the canvas did not change after Reverse');
  await waitFramesStop(page, 50_000 * K);
  await page.getByTestId('mjify-reverse').click();
  await waitFramesStop(page, 50_000 * K);

  step('upload an image and solve it');
  const before = await presetOptions(page);
  // Without an earlier image the button opens the file chooser (spec FR-6); the chosen file opens the dialog.
  const [chooser] = await Promise.all([
    page.waitForEvent('filechooser', { timeout: 10_000 * K }),
    page.getByTestId('mjify-new').click(),
  ]);
  await chooser.setFiles(ALTAIR);
  const start = page.getByTestId('mjify-start');
  await start.waitFor();
  await page.waitForFunction(() => document.querySelector('[data-testid="mjify-start"]')?.disabled === false, null, {
    timeout: 15_000 * K,
  });
  // Record every focus change from inside the page, and click Start from inside it too, so the click time is stamped
  // by the page itself (software GL keeps the main thread busy, which would skew a time measured from outside).
  await page.evaluate(() => {
    window.__focusLog = [];
    document.addEventListener(
      'focusin',
      (e) => window.__focusLog.push({ testid: e.target.getAttribute?.('data-testid') ?? null, at: performance.now() }),
      true,
    );
  });
  await watchProgress(page);
  await page.evaluate(() => {
    window.__startAt = performance.now();
    document.querySelector('[data-testid="mjify-start"]').click();
  });
  await page.waitForFunction(() => document.querySelector('[data-testid="mjify-play"]')?.disabled === false, null, {
    timeout: 30_000 * K,
  });
  assert.ok(await page.evaluate(() => window.__sawProgress), 'the first solve showed its progress bar');
  const focusAfterSolve = await page.evaluate(() => ({
    active: document.activeElement?.getAttribute('data-testid') ?? null,
    startAt: window.__startAt,
    log: window.__focusLog,
  }));
  const cancelFocus = focusAfterSolve.log.find((f) => f.testid === 'mjify-cancel');
  assert.ok(cancelFocus, `focus never reached Cancel (focus log: ${JSON.stringify(focusAfterSolve.log)})`);
  const cancelDelay = cancelFocus.at - focusAfterSolve.startAt;
  console.log(`  focus reached Cancel ${Math.round(cancelDelay)} ms after the click on Start`);
  assert.ok(
    cancelDelay >= 0 && cancelDelay <= 3000 * K,
    `focus reached Cancel ${Math.round(cancelDelay)} ms after Start`,
  );
  await page
    .waitForFunction(() => document.activeElement?.getAttribute('data-testid') === 'mjify-new', null, {
      timeout: 2000 * K,
    })
    .catch(async (error) => {
      const active = await page.evaluate(
        () => document.activeElement?.getAttribute('data-testid') ?? document.activeElement?.tagName,
      );
      assert.fail(
        `when the solve has finished focus is not on "MJify an image"; document.activeElement is ${active} (${error.message})`,
      );
    });
  const afterSolve = await presetOptions(page);
  assert.equal(afterSolve.length, before.length + 1, `a preset was added (${afterSolve})`);
  const added = afterSolve.find((n) => !before.includes(n));
  console.log(`  new preset: ${added}`);
  assert.equal(
    await page
      .getByTestId('mjify-preset')
      .innerText()
      .then((s) => s.trim()),
    added,
    'new preset selected',
  );
  assert.deepEqual(await primaryButtons(page), ['mjify-play'], 'after a solve Play is the one primary button');

  step('the preset survives a reload');
  await page.reload();
  await waitReady(page);
  assert.ok((await presetOptions(page)).includes(added), 'preset listed after reload');

  step('delete it');
  await page.getByTestId('mjify-preset').click();
  await page.getByRole('option', { name: added, exact: true }).click();
  await page.getByTestId('mjify-delete').click();
  await page.reload();
  await waitReady(page);
  assert.ok(!(await presetOptions(page)).includes(added), 'preset gone after reload');

  step('Save GIF');
  await waitFramesStop(page, 50_000 * K);
  const [download] = await Promise.all([
    page.waitForEvent('download', { timeout: 120_000 * K }),
    page.getByTestId('mjify-gif').click(),
  ]);
  const gifPath = join(mkdtempSync(join(tmpdir(), 'mjify-')), 'out.gif');
  await download.saveAs(gifPath);
  const gif = parseGif(readFileSync(gifPath));
  console.log(`  ${download.suggestedFilename()} ${gif.width}x${gif.height} ${gif.frames} frames`);
  assert.match(download.suggestedFilename(), /^mjify_.+\.gif$/);
  assert.equal(gif.width, 400);
  assert.equal(gif.height, 400);
  // The recording stops when the next frame would pass the 10 MiB guard once 100 frames exist (spec FR-4).
  assert.ok(gif.frames >= 100 && gif.frames <= 140, `frame count ${gif.frames}`);
  if (gif.frames < 140) {
    const bytes = readFileSync(gifPath).length;
    assert.ok(bytes > 9 * 1024 * 1024, `a GIF cut short at ${gif.frames} frames is only ${bytes} bytes`);
  }

  step('a cancelled solve restores the previous preset; a second solve completes');
  const previous = (await page.getByTestId('mjify-preset').innerText()).trim();
  const optionsBefore = await presetOptions(page);
  // The page was reloaded, so there is no earlier image: setting the file opens the dialog by itself.
  await page.getByTestId('mjify-file').setInputFiles(ALTAIR);
  await page.waitForFunction(() => document.querySelector('[data-testid="mjify-start"]')?.disabled === false, null, {
    timeout: 15_000 * K,
  });
  await setResolution(page, 'max');
  // Click Cancel from inside the page the moment the button exists: on software GL the solve is over within seconds
  // and the main thread is busy, so a polling check from outside can miss the moment.
  await page.evaluate(() => {
    window.__cancelClicked = false;
    const tryCancel = () => {
      const cancel = document.querySelector('[data-testid="mjify-cancel"]');
      if (window.__cancelClicked || !cancel) return;
      window.__cancelClicked = true;
      cancel.click();
    };
    new MutationObserver(tryCancel).observe(document.body, { childList: true, subtree: true });
  });
  await page.getByTestId('mjify-start').click();
  await page.waitForFunction(() => window.__cancelClicked === true, null, { timeout: 30_000 * K });
  await page.getByTestId('mjify-progress').waitFor({ state: 'detached', timeout: 3000 * K });
  await waitReady(page);
  assert.equal((await page.getByTestId('mjify-preset').innerText()).trim(), previous, 'previous preset restored');
  assert.deepEqual(await presetOptions(page), optionsBefore, 'a cancelled solve added no preset');
  await page.getByTestId('mjify-new').click();
  await page.getByTestId('mjify-start').waitFor();
  await setResolution(page, 'default');
  await watchProgress(page);
  await page.getByTestId('mjify-start').click();
  await page.waitForFunction(() => document.querySelector('[data-testid="mjify-play"]')?.disabled === false, null, {
    timeout: 30_000 * K,
  });
  assert.ok(await page.evaluate(() => window.__sawProgress), 'the second solve showed its progress bar');
  assert.notEqual(
    (await page.getByTestId('mjify-preset').innerText()).trim(),
    previous,
    'second solve selected its preset',
  );
  // clean up the visitor presets this run made
  await page.getByTestId('mjify-delete').click();
  await sleep(500);

  step('closing the dialog without starting returns focus to "MJify an image"');
  await waitReady(page);
  await page.getByTestId('mjify-new').click();
  await page.getByRole('dialog').waitFor();
  await page.keyboard.press('Escape');
  await page
    .waitForFunction(() => document.activeElement?.getAttribute('data-testid') === 'mjify-new', null, {
      timeout: 1000 * K,
    })
    .catch(async (error) => {
      assert.fail(
        `focus did not return to "MJify an image" after Escape; document.activeElement is ${await activeTestId(page)} (${error.message})`,
      );
    });

  step('the dialog keeps a typed name and can return to the default target');
  await waitReady(page);
  await page.getByTestId('mjify-new').click();
  const dialog = page.getByRole('dialog');
  const sourcePreview = () =>
    page.evaluate(() => document.querySelector('[data-testid="mjify-crop-source"]')?.toDataURL() ?? null);
  const waitPreviewPainted = () =>
    page.waitForFunction(
      () => {
        const canvas = document.querySelector('[data-testid="mjify-crop-source"]');
        if (!canvas) return false;
        const blank = document.createElement('canvas');
        blank.width = canvas.width;
        blank.height = canvas.height;
        return canvas.toDataURL() !== blank.toDataURL();
      },
      null,
      { timeout: 15_000 * K },
    );
  const waitPreviewChange = (from) =>
    page.waitForFunction(
      (old) => {
        const now = document.querySelector('[data-testid="mjify-crop-source"]')?.toDataURL();
        return now !== undefined && now !== old;
      },
      from,
      { timeout: 15_000 * K },
    );
  await dialog.getByLabel('Name', { exact: true }).fill('my typed name');
  await waitPreviewPainted();
  const sourceBefore = await sourcePreview();
  const [sourceChooser] = await Promise.all([
    page.waitForEvent('filechooser', { timeout: 10_000 * K }),
    dialog.getByRole('button', { name: 'Change image' }).first().click(),
  ]);
  await sourceChooser.setFiles(NIGHTRAIL);
  await waitPreviewChange(sourceBefore);
  await page.waitForFunction(() => document.querySelector('[data-testid="mjify-start"]')?.disabled === false, null, {
    timeout: 15_000 * K,
  });
  assert.equal(
    await dialog.getByLabel('Name', { exact: true }).inputValue(),
    'my typed name',
    'a typed name survives a new source image',
  );
  assert.equal(
    await page.getByTestId('mjify-target-default').count(),
    0,
    'no default-target button before a custom target',
  );
  const [targetChooser] = await Promise.all([
    page.waitForEvent('filechooser', { timeout: 10_000 * K }),
    dialog.getByRole('button', { name: 'Change image' }).nth(1).click(),
  ]);
  await targetChooser.setFiles(NIGHTRAIL);
  await page.getByTestId('mjify-target-default').waitFor({ timeout: 10_000 * K });
  const firstSliderTops = await page.evaluate(() =>
    ['source', 'target'].map(
      (which) =>
        document.querySelector(`[data-testid="mjify-pane-${which}"] [role="slider"]`)?.getBoundingClientRect().top ??
        null,
    ),
  );
  assert.ok(
    firstSliderTops.every((top) => top !== null),
    `a pane has no slider (${firstSliderTops})`,
  );
  assert.ok(
    Math.abs(firstSliderTops[0] - firstSliderTops[1]) <= 2,
    `the first sliders of the two panes are out of line: source ${firstSliderTops[0]}, target ${firstSliderTops[1]}`,
  );
  await page.getByTestId('mjify-target-default').click();
  await page.getByTestId('mjify-target-default').waitFor({ state: 'detached', timeout: 5000 * K });
  await page.keyboard.press('Escape');
  await dialog.waitFor({ state: 'detached' });

  step('an untouched name follows a new source image');
  await waitReady(page);
  await page.getByTestId('mjify-new').click();
  await dialog.waitFor();
  await waitPreviewPainted();
  const freshBefore = await sourcePreview();
  const [freshChooser] = await Promise.all([
    page.waitForEvent('filechooser', { timeout: 10_000 * K }),
    dialog.getByRole('button', { name: 'Change image' }).first().click(),
  ]);
  await freshChooser.setFiles(NIGHTRAIL);
  await waitPreviewChange(freshBefore);
  // engine/image.ts defaultPresetName: the file name without its extension, cut to 20 characters.
  const expectedName = Array.from(
    NIGHTRAIL.split('/')
      .pop()
      .replace(/\.[^.]*$/, ''),
  )
    .slice(0, 20)
    .join('');
  assert.equal(
    await dialog.getByLabel('Name', { exact: true }).inputValue(),
    expectedName,
    'an untouched name takes the new file name',
  );
  await page.keyboard.press('Escape');

  step('an unreadable file is reported');
  const bad = join(mkdtempSync(join(tmpdir(), 'mjify-')), 'x.png');
  writeFileSync(bad, 'this is not an image');
  await waitReady(page);
  await page.getByTestId('mjify-new').click();
  await page.getByTestId('mjify-file').setInputFiles(bad);
  await page
    .getByText('That file could not be read as an image.')
    .first()
    .waitFor({ timeout: 10_000 * K });
  await page.keyboard.press('Escape');

  step('Draw changes the canvas, and the next preset is not marked by it');
  await page.getByTestId('mjify-play').click();
  await waitFramesStop(page, 50_000 * K);
  const beforeDraw = await canvasPng(page);
  await page.getByTestId('mjify-draw').click();
  await page.getByTestId('mjify-draw-back').waitFor();
  await page.waitForFunction(
    () => document.activeElement?.getAttribute('data-testid')?.startsWith('mjify-swatch-'),
    null,
    {
      timeout: 1000 * K,
    },
  );
  await sleep(1500);
  const blank = await canvasHash(page);
  const box = await page.getByTestId('mjify-stage').boundingBox();
  await page.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.3);
  await page.mouse.down();
  for (let i = 1; i <= 12; i++) {
    await page.mouse.move(box.x + box.width * (0.3 + i * 0.03), box.y + box.height * (0.3 + i * 0.03));
    await sleep(60);
  }
  await page.mouse.up();
  await sleep(1500);
  assert.notEqual(await canvasHash(page), blank, 'drawing did not change the canvas');
  await page.getByTestId('mjify-draw-back').click();
  await waitReady(page);
  assert.equal(await activeTestId(page), 'mjify-draw', 'focus returns to Draw');
  await page.getByTestId('mjify-play').click();
  await waitFramesStop(page, 50_000 * K);
  const afterDraw = await canvasPng(page);
  const differing = await pixelDifference(page, beforeDraw, afterDraw);
  assert.ok(
    differing <= 0.005,
    `the preset after drawing differs from the one before in ${(differing * 100).toFixed(2)}% of pixels`,
  );

  step('no CSP violation');
  assert.deepEqual(await page.evaluate(() => window.__csp), []);

  step('without WebGL2 the stage is an EmptyState');
  const noGl = await newPage(await browser.newContext({ viewport: VIEWPORT }), { noWebgl: true });
  await noGl.goto(`${BASE}/mjify`);
  await noGl.getByText('MJify needs WebGL2').waitFor({ timeout: 30_000 * K });
  assert.ok(await noGl.getByText('This browser or device cannot draw the animation.').isVisible());
  assert.equal(await noGl.getByTestId('mjify-play').isDisabled(), true);

  const real = problems.filter((p) => !/WebGL|GPU stall|swiftshader/i.test(p));
  assert.deepEqual(real, [], `console errors:\n${real.join('\n')}`);
  console.log('mjify-app: ok');
} catch (error) {
  console.error('mjify-app: FAILED');
  console.error(error);
  if (problems.length) console.error(problems.join('\n'));
  process.exitCode = 1;
} finally {
  await browser.close();
}
