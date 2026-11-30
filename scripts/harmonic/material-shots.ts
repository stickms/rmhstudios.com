/**
 * Material identity screenshots (H7.1b): the same spots in every level that shows the photographic
 * materials, for before/after comparison of a `HARMONIC_ASSETS_DIR` build.
 *
 *   HARMONIC_ASSETS_DIR=<out> pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7450 &
 *   CHROMIUM_PATH=... SHOT_TAG=after pnpm exec tsx scripts/harmonic/material-shots.ts <out-dir> <base-url> [level,...]
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium, type Page } from 'playwright';

/** [name, x, y, z, yaw, pitch]. */
type View = [name: string, x: number, y: number, z: number, yaw: number, pitch: number];
/** Rows of the long corridor are this far apart in y (pass k at y = ROW (k - 1)). */
const ROW = 384;
const VIEWS: Record<string, View[]> = {
  dev_ship_1971: [
    ['corridor', 96, 0, 1, 0, 4],
    ['east', 640, 200, 1, 90, 6],
    ['cabin', 128, -70, 1, 8, 6],
    ['engine', 456, -70, 1, 330, 8],
    ['engine-pit', 496, -76, 1, 270, 28],
  ],
  dev_ship_2030: [
    ['corridor', 96, 0, 1, 0, 4],
    ['east', 640, 200, 1, 90, 6],
    ['cabin', 128, -70, 1, 8, 6],
    ['engine', 456, -70, 1, 330, 8],
    ['engine-pit', 496, -76, 1, 270, 28],
  ],
  h1_whiteout: [
    ['wreck', 150, 30, 20, 35, 4],
    ['wreck-hatch', 380, 0, 22, 0, 4],
    ['outside', 760, 0, 1, 0, 3],
    ['ice-down', 760, 0, 1, 0, 70],
    ['hut', 3120, 0, 1, 0, 4],
    ['hut-inside', 3300, 0, 1, 20, 6],
  ],
  h2_listening: [
    ['yard', 3700, -200, 1, 10, 5],
    ['yard-doors', 3700, -200, 1, 190, 5],
    ['ops-hut', 4700, -600, 1, 0, 5],
    ['cell', 5600, 0, 1, 0, 5],
  ],
  h3_still_point: [
    ['fence', 4700, 0, 1, 0, 3],
    ['gangway', 60, 0, 1, 0, 4],
  ],
  h5_long_corridor: [1, 3, 5].map((k): View => [`pass${k}`, 100, ROW * (k - 1), 1, 0, 0]),
};

const out = process.argv[2];
const base = process.argv[3] ?? 'http://127.0.0.1:7450';
const only = process.argv[4]?.split(',');
const tag = process.env.SHOT_TAG ?? 'after';
if (!out) {
  console.error('usage: material-shots.ts <out-dir> <base-url> [level,...]');
  process.exit(2);
}
mkdirSync(out, { recursive: true });

type Win = {
  __rmhGame?: { store: { send(c: unknown): void }; debug?: () => { stats: { drawCalls: number } } };
};
const command = (page: Page, name: string, ...args: number[]): Promise<void> =>
  page.evaluate(
    ([n, a]) =>
      (window as unknown as Win).__rmhGame?.store.send({ kind: 'extra', command: n, args: a }),
    [name, args] as [string, number[]],
  );

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || undefined,
  args: [
    '--use-gl=angle',
    '--use-angle=swiftshader',
    '--enable-unsafe-swiftshader',
    '--ignore-gpu-blocklist',
  ],
});
const problems: string[] = [];
for (const level of only ?? Object.keys(VIEWS)) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on('pageerror', (e) => problems.push(`${level} pageerror: ${e.message}`));
  await page.goto(`${base}/?level=${level}&bake=fast`, { waitUntil: 'load', timeout: 180_000 });
  await page.waitForSelector('canvas', { timeout: 90_000 });
  await page.waitForFunction(
    () => ((window as unknown as Win).__rmhGame?.debug?.().stats.drawCalls ?? 0) > 0,
    undefined,
    { timeout: 120_000 },
  );
  await page.waitForTimeout(Number(process.env.SHOT_SETTLE ?? 5000));
  await page
    .waitForFunction(() => !/CHAPTER/i.test(document.body.innerText), undefined, {
      timeout: 60_000,
    })
    .catch(() => undefined);
  await command(page, 'sv_cheats', 1);
  await command(page, 'god');
  for (const [name, x, y, z, yaw, pitch] of VIEWS[level] ?? []) {
    await command(page, 'setpos', x, y, z);
    await command(page, 'setang', pitch, yaw, 0);
    await page.waitForTimeout(1300);
    await page.screenshot({ path: path.join(out, `${level}-${name}-${tag}.png`) });
  }
  await page.close();
}
await browser.close();
if (problems.length) {
  console.error(problems.join('\n'));
  process.exit(1);
}
