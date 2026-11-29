/**
 * Screenshots of every ship-kit piece (plan H4.0) in both eras: the single-era twins of the
 * showcase (`dev_ship_1971`, `dev_ship_2030`) from the same viewpoints, plus the mixed loop.
 *
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7406 &
 *   [CHROMIUM_PATH=/path/to/chrome] pnpm exec tsx scripts/harmonic/ship-shots.ts <out-dir> [base-url] [level,...]
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium } from 'playwright';

const out = process.argv[2];
const base = process.argv[3] ?? 'http://localhost:7406';
const only = process.argv[4]?.split(',');
if (!out) {
  console.error('usage: ship-shots.ts <out-dir> [base-url] [levels]');
  process.exit(2);
}
mkdirSync(out, { recursive: true });

/** [name, x, y, z (feet), pitch, yaw]. Feet z; the eye is ~64 above. */
type View = [string, number, number, number, number, number];
const VIEWS: View[] = [
  ['corridor', 80, 0, 0, 0, 0],
  ['corridor-far', 96, 0, 0, -2, 0],
  ['hatch-door', 150, 0, 0, 0, 0],
  ['cabin-porthole', 128, -80, 0, 3, 270],
  ['cabin-bunks', 128, -70, 0, 6, 8],
  ['workshop-bench', 304, -76, 0, 6, 12],
  ['workshop-lathe', 304, -76, 0, 6, 180],
  ['engine-pit', 496, -76, 0, 28, 270],
  ['engine-walk', 456, -70, 0, 8, 330],
  ['mess', 800, 144, 0, 6, 0],
  ['mess-galley', 800, 144, 0, 6, 90],
  ['junction', 20, 8, 0, 4, 0],
  ['stair-up', 32, 530, 0, 2, 90],
  ['landing-porthole', 32, 800, 120, 4, 90],
  ['north-corridor', 690, 512, 0, 0, 180],
  ['layered-wall', 560, 512, 0, 0, 180],
  ['hatch-west', 32, 330, 0, 0, 270],
  ['stub-bulkhead', -16, 0, 0, 0, 180],
];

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
  for (const level of only ?? ['dev_ship_1971', 'dev_ship_2030', 'dev_ship']) {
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
    await page.waitForTimeout(1500);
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
