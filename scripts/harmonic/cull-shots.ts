/**
 * A/B screenshots for hidden-face removal + PVS-lite (plan H5.2): the same views of a level with
 * every face and no PVS (`?cull=off&vis=all`) and as shipped, plus the renderer's draw calls and
 * the chunks left after PVS. Look at the pairs for holes and cracks.
 *
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7405 &
 *   [CHROMIUM_PATH=/path/to/chrome] pnpm exec tsx scripts/harmonic/cull-shots.ts <out-dir> [base-url]
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium, type Page } from 'playwright';

const out = process.argv[2];
const base = process.argv[3] ?? 'http://localhost:7405';
if (!out) {
  console.error('usage: cull-shots.ts <out-dir> [base-url]');
  process.exit(2);
}
mkdirSync(out, { recursive: true });

/** [name, x, y, z, pitch, yaw]. */
type View = [string, number, number, number, number, number];
const LEVELS: Record<string, View[]> = {
  dev_box: [
    ['a-hall', 40, 40, 70, 8, 40],
    ['b-mezz', 700, 100, 150, 10, 130],
    ['c-pit', 300, 300, 80, 15, 330],
  ],
  h1_whiteout: [
    ['a-wreck', 60, 0, 60, 2, 0],
    ['b-lane', 1000, 0, 60, 0, 0],
    ['c-hut-in', 3260, 0, 60, 0, 0],
    ['d-hut-out', 3000, 0, 60, 0, 0],
    ['e-ridge', 4300, 0, 60, 8, 0],
    ['f-cache', 5900, 0, 60, 0, 0],
    ['g-summit-back', 8200, 0, 220, 5, 180],
  ],
};

const MODES: Array<[string, string]> = [
  ['before', 'cull=off&vis=all'],
  ['after', ''],
];

type Stats = { drawCalls: number; pvsChunks: number; cluster: number; triangles?: number };
const stats = (page: Page): Promise<Stats> =>
  page.evaluate(() => {
    const g = (window as unknown as { __rmhGame?: { debug?: () => { stats: Stats } } }).__rmhGame;
    return g!.debug!().stats;
  });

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
  for (const [level, views] of Object.entries(LEVELS)) {
    for (const [mode, query] of MODES) {
      const page = await browser.newPage({ viewport: { width: 1024, height: 576 } });
      page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
      await page.goto(`${base}/?level=${level}&bake=fast&${query}`, {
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
      await page.waitForTimeout(1500);
      await command(page, 'sv_cheats', 1);
      await command(page, 'noclip');
      for (const [name, x, y, z, pitch, yaw] of views) {
        await command(page, 'setpos', x, y, z);
        await command(page, 'setang', pitch, yaw, 0);
        await page.waitForTimeout(1200);
        await page.screenshot({ path: path.join(out, `${level}-${name}-${mode}.png`) });
        const s = await stats(page);
        process.stdout.write(
          `${level} ${name} ${mode}: drawCalls ${s.drawCalls} pvsChunks ${s.pvsChunks} cluster ${s.cluster}\n`,
        );
      }
      await page.close();
    }
  }
  await browser.close();
  if (problems.length) {
    console.error(problems.join('\n'));
    process.exit(1);
  }
}

await main();
