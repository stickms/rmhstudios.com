/**
 * Screenshots a level at fixed viewpoints through the bare harness (`models-harness/serve.ts`), for
 * the lightmap bake (H5.1): run once with `bake=off` and once with `fast`/`full` to compare.
 *
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7410 &
 *   CHROMIUM_PATH=... pnpm exec tsx scripts/harmonic/light-shots.ts <out-dir> <base-url> <bake> [level...]
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium, type Page } from 'playwright';

type View = [name: string, x: number, y: number, z: number, yaw: number, pitch: number];

const VIEWS: Record<string, View[]> = {
  dev_box: [
    ['hall', 40, 256, 1, 0, 6],
    ['hall-east', 700, 256, 1, 180, 8],
    ['alcove', 100, 130, 1, 270, 6],
    ['pit', 380, 150, 1, 0, 25],
    // H7.2: relief under a nearby lamp (steel plates, grating, concrete, rust).
    ['alcove-wall', 60, 100, 1, 0, 0],
    ['alcove-wall-oblique', 120, 40, 1, 35, 4],
    ['grating', 400, 420, 97, 0, 55],
    ['concrete-floor', 160, 256, 1, 0, 70],
    ['rust-pit', 480, 144, 1, 90, 55],
  ],
  h1_whiteout: [
    ['wreck-start', 60, 0, 4, 0, 6],
    ['wreck-hatch', 380, 0, 22, 0, 4],
    ['outside', 760, 0, 1, 0, 3],
    ['ice-down', 760, 0, 1, 0, 70],
    ['wreck-wall', 150, 30, 20, 35, 4],
    ['outside-poles', 1500, 0, 1, 0, 3],
    ['hut-door', 3120, 0, 1, 0, 4],
    ['hut-inside', 3300, 0, 1, 20, 6],
    ['cache-inside', 6080, 0, 1, 0, 6],
    ['lamp-post', 3650, 0, 1, 0, 2],
  ],
  h2_listening: [
    ['start', 60, 0, 1, 0, 4],
    ['array', 1250, -100, 1, 0, 4],
    ['yard', 3700, -200, 1, 10, 5],
    ['ops-hut', 4700, -600, 1, 0, 5],
    ['cell', 5600, 0, 1, 0, 5],
  ],
  // H7.1: the ship kit's enamel and linoleum pairs, and the hazard-painted fence of chapter 3.
  dev_ship_1971: [
    ['corridor', 96, 0, 1, 0, 4],
    ['east', 640, 200, 1, 90, 6],
  ],
  dev_ship_2030: [
    ['corridor', 96, 0, 1, 0, 4],
    ['east', 640, 200, 1, 90, 6],
  ],
  h3_still_point: [
    ['fence', 4700, 0, 1, 0, 3],
    ['start', 60, 0, 1, 0, 4],
  ],
  dev_cold: [
    ['field', 100, 512, 1, 0, 3],
    ['hut', 1100, 400, 1, 40, 6],
  ],
};

// SHOT_QUERY: extra harness query (`&bump=off&post=off`), SHOT_TAG: file name suffix (H7.2 before/after).
const query = process.env.SHOT_QUERY ?? '';
const tag = process.env.SHOT_TAG ?? '';
const [out, base, bake, ...levelArgs] = process.argv.slice(2);
if (!out || !base || !bake) {
  console.error('usage: light-shots.ts <out-dir> <base-url> <off|fast|full> [level...]');
  process.exit(2);
}
mkdirSync(out, { recursive: true });
const levels = levelArgs.length ? levelArgs : Object.keys(VIEWS);

const command = (page: Page, name: string, ...args: number[]): Promise<void> =>
  page.evaluate(
    ([n, a]) => {
      const g = (window as unknown as { __rmhGame?: { store: { send(c: unknown): void } } })
        .__rmhGame;
      g?.store.send({ kind: 'extra', command: n, args: a });
    },
    [name, args] as [string, number[]],
  );

async function main(): Promise<void> {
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
  for (const level of levels) {
    const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
    page.on('pageerror', (e) => problems.push(`${level} pageerror: ${e.message}`));
    page.on('console', (m) => {
      if (m.type() === 'error' && !m.text().startsWith('Failed to load resource'))
        problems.push(`${level} console: ${m.text()}`);
    });
    await page.goto(`${base}/?level=${level}&bake=${bake}${query}`, {
      waitUntil: 'load',
      timeout: 180_000,
    });
    await page.waitForSelector('canvas', { timeout: 90_000 });
    await page.waitForFunction(
      () => {
        const g = (
          window as unknown as { __rmhGame?: { debug?: () => { stats: { drawCalls: number } } } }
        ).__rmhGame;
        return (g?.debug?.().stats.drawCalls ?? 0) > 0;
      },
      undefined,
      { timeout: 120_000 },
    );
    await page.waitForTimeout(Number(process.env.SHOT_SETTLE ?? 4500)); // past the chapter title card
    // A chapter's title card (client/flow.ts) covers the view for a few HUD seconds; wait it out.
    await page
      .waitForFunction(() => !/CHAPTER/i.test(document.body.innerText), undefined, { timeout: 60_000 })
      .catch(() => undefined);
    await command(page, 'sv_cheats', 1);
    await command(page, 'god');
    for (const [name, x, y, z, yaw, pitch] of VIEWS[level] ?? []) {
      await command(page, 'setpos', x, y, z);
      await command(page, 'setang', pitch, yaw, 0);
      await page.waitForTimeout(1300);
      await page.screenshot({ path: path.join(out, `${level}-${name}-${bake}${tag}.png`) });
    }
    await page.close();
  }
  await browser.close();
  if (problems.length) {
    console.error(problems.join('\n'));
    process.exit(1);
  }
}

await main();
