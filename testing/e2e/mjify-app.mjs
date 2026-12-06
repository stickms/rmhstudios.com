// ─────────────────────────────────────────────────────────────────────────────
// Browser check of /mjify (the app, not the idle takeover).
//
//   CHROMIUM_PATH=/path/to/chrome BASE_URL=http://localhost:7005 node testing/e2e/mjify-app.mjs
//
// Checks: server HTML; the stage paints and its frame loop ends by itself; Play restarts it; Reverse changes the
// picture; an uploaded image solves into a preset that survives a reload and can be deleted; a GIF export is a
// 400 x 400 GIF with 100..140 frames; a cancelled solve restores the previous preset and a second solve completes; an
// unreadable file is reported; drawing changes the canvas; no console error or CSP violation; WebGL2 missing shows
// the EmptyState. Limits are sized for a software-GL machine (about 6 frames a second at 1280 px); set
// MJIFY_E2E_SLOW=1 to triple them. Exits 1 on the first failure.
// ─────────────────────────────────────────────────────────────────────────────
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromium } from 'playwright';

const BASE = (process.env.BASE_URL ?? 'http://localhost:7005').replace(/\/$/, '');
const K = process.env.MJIFY_E2E_SLOW ? 3 : 1;
const ALTAIR = new URL('../../features/mjify/assets/presets/altair.png', import.meta.url).pathname;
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
  const request = window.requestAnimationFrame.bind(window);
  const cancel = window.cancelAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => {
    const mine = /sim-runner/.test(new Error().stack ?? '');
    const id = request((t) => {
      pending.delete(id);
      cb(t);
    });
    if (mine) pending.add(id);
    return id;
  };
  window.cancelAnimationFrame = (id) => {
    pending.delete(id);
    cancel(id);
  };
  Object.defineProperty(window, '__pendingFrames', { get: () => pending.size });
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
  await page.addInitScript(() => {
    window.__csp = [];
    document.addEventListener('securitypolicyviolation', (e) => window.__csp.push(`${e.violatedDirective} ${e.blockedURI}`));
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
  const lit = await litFraction(page);
  console.log(`  lit fraction ${lit.toFixed(2)}`);
  assert.ok(lit > 0.2, `stage mostly black (${lit})`);

  step('the frame loop stops by itself');
  const stopStart = Date.now();
  await waitFramesStop(page, 50_000 * K);
  console.log(`  stopped after ${Math.round((Date.now() - stopStart) / 1000)} s`);

  step('Play restarts it');
  await page.getByTestId('mjify-play').click();
  await page.waitForFunction(() => window.__pendingFrames > 0, null, { timeout: 5000 });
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
  await page.getByTestId('mjify-new').click();
  await page.getByTestId('mjify-file').setInputFiles(ALTAIR);
  const start = page.getByTestId('mjify-start');
  await start.waitFor();
  await page.waitForFunction(() => document.querySelector('[data-testid="mjify-start"]')?.disabled === false, null, { timeout: 15_000 });
  await start.click();
  await page.getByRole('progressbar').first().waitFor({ timeout: 10_000 });
  await page.waitForFunction(() => document.querySelector('[data-testid="mjify-play"]')?.disabled === false, null, {
    timeout: 30_000 * K,
  });
  const afterSolve = await presetOptions(page);
  assert.equal(afterSolve.length, before.length + 1, `a preset was added (${afterSolve})`);
  const added = afterSolve.find((n) => !before.includes(n));
  console.log(`  new preset: ${added}`);
  assert.equal(await page.getByTestId('mjify-preset').innerText().then((s) => s.trim()), added, 'new preset selected');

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
  assert.ok(gif.frames >= 100 && gif.frames <= 140, `frame count ${gif.frames}`);

  step('a cancelled solve restores the previous preset; a second solve completes');
  const previous = (await page.getByTestId('mjify-preset').innerText()).trim();
  await page.getByTestId('mjify-new').click();
  await page.getByTestId('mjify-file').setInputFiles(ALTAIR);
  await page.waitForFunction(() => document.querySelector('[data-testid="mjify-start"]')?.disabled === false, null, { timeout: 15_000 });
  await page.getByTestId('mjify-start').click();
  // Click from inside the page the moment the first progress shows: the solve is short, and a click that waits
  // for actionability can arrive after it has finished.
  await page.waitForFunction(
    () => {
      const cancel = document.querySelector('[data-testid="mjify-cancel"]');
      if (!cancel || !/Processing/.test(document.body.innerText)) return false;
      cancel.click();
      return true;
    },
    null,
    { timeout: 30_000 * K, polling: 'raf' },
  );
  await waitReady(page);
  assert.equal((await page.getByTestId('mjify-preset').innerText()).trim(), previous, 'previous preset restored');
  await page.getByTestId('mjify-new').click();
  await page.getByTestId('mjify-start').waitFor();
  await page.getByTestId('mjify-start').click();
  await page.getByRole('progressbar').first().waitFor({ timeout: 10_000 });
  await page.waitForFunction(() => document.querySelector('[data-testid="mjify-play"]')?.disabled === false, null, {
    timeout: 30_000 * K,
  });
  assert.notEqual((await page.getByTestId('mjify-preset').innerText()).trim(), previous, 'second solve selected its preset');
  // clean up the visitor presets this run made
  await page.getByTestId('mjify-delete').click();
  await sleep(500);

  step('an unreadable file is reported');
  const bad = join(mkdtempSync(join(tmpdir(), 'mjify-')), 'x.png');
  writeFileSync(bad, 'this is not an image');
  await waitReady(page);
  await page.getByTestId('mjify-new').click();
  await page.getByTestId('mjify-file').setInputFiles(bad);
  await page.getByText('That file could not be read as an image.').first().waitFor({ timeout: 10_000 });
  await page.keyboard.press('Escape');

  step('Draw changes the canvas');
  await page.getByTestId('mjify-draw').click();
  await page.getByTestId('mjify-draw-back').waitFor();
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

  step('no CSP violation');
  assert.deepEqual(await page.evaluate(() => window.__csp), []);

  step('without WebGL2 the stage is an EmptyState');
  const noGl = await newPage(await browser.newContext({ viewport: VIEWPORT }), { noWebgl: true });
  await noGl.goto(`${BASE}/mjify`);
  await noGl.getByText('MJify needs WebGL2').waitFor({ timeout: 30_000 * K });
  assert.ok(await noGl.getByText('This browser or device cannot draw the animation.').isVisible());
  assert.equal(await noGl.getByTestId('mjify-play').isDisabled(), true);

  const real = problems.filter((p) => !/WebGL|GPU stall|swiftshader|Failed to load resource/i.test(p));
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
