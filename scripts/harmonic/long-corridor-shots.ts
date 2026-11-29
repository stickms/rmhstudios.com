/**
 * Screenshots of the Long Corridor (plan H4.5): the same spot in each of the five passes (the year must
 * read), the plaques, the seam either side of the loop, and each puzzle.
 *
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7406 &
 *   [CHROMIUM_PATH=/path/to/chrome] pnpm exec tsx scripts/harmonic/long-corridor-shots.ts <out-dir> [base-url] [level,...]
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium } from 'playwright';

const out = process.argv[2];
const base = process.argv[3] ?? 'http://localhost:7406';
const only = process.argv[4]?.split(',');
if (!out) {
  console.error('usage: long-corridor-shots.ts <out-dir> [base-url] [levels]');
  process.exit(2);
}
mkdirSync(out, { recursive: true });

/** [name, x, y, z (feet), pitch, yaw]. Rows are 384 apart in y (pass k at y = 384 (k - 1)). */
type View = [string, number, number, number, number, number];
const ROW = 384;
const VIEWS: View[] = [];
for (let k = 1; k <= 5; k++) {
  const y = ROW * (k - 1);
  VIEWS.push([`pass${k}-start`, 100, y, 0, 0, 0], [`pass${k}-plaque`, 86, y - 18, 0, 8, 80]);
}
VIEWS.push(
  ['seam-before-loop', 780, 0, 0, 0, 0],
  ['seam-after-loop', 76, ROW, 0, 0, 0],
  ['pit', 330, ROW, 0, 18, 0],
  ['chorus-gate', 360, ROW * 2, 0, 0, 0],
  ['rubble', 200, ROW * 3, 0, 0, 0],
  ['bulkhead', 200, ROW * 4, 0, 0, 0],
  ['straight', 320, ROW * 4, 0, 0, 0],
  ['straight-end', 700, ROW * 4, 0, 0, 0],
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
  for (const level of only ?? ['h5_long_corridor']) {
    const page = await browser.newPage({ viewport: { width: 1024, height: 576 } });
    page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
    await page.goto(`${base}/?level=${level}&hud=1&bake=fast`, {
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
    await page.waitForTimeout(12000);
    const send = (command: string, ...args: number[]): Promise<void> =>
      page.evaluate(
        ([n, a]) => {
          const g = (window as unknown as { __rmhGame?: { store: { send(c: unknown): void } } })
            .__rmhGame;
          g?.store.send({ kind: 'extra', command: n, args: a });
        },
        [command, args] as [string, number[]],
      );
    await send('sv_cheats', 1);
    await send('noclip');
    for (const [name, x, y, z, pitch, yaw] of VIEWS) {
      await send('setpos', x, y, z);
      await send('setang', pitch, yaw, 0);
      await page.waitForTimeout(900);
      await page.screenshot({ path: path.join(out, `${level}-${name}.png`) });
    }
    await page.close();
    process.stdout.write(`${level}: ${VIEWS.length} views\n`);
  }
  await browser.close();
  if (problems.length) {
    console.error(problems.join('\n'));
    process.exit(1);
  }
}

await main();
