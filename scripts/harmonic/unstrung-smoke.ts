/**
 * Browser check for the Unstrung (plan H2.3): opens `/?level=dev_unstrung&hud=1` of the bare
 * harness, takes the Tuner, and screenshots the steady drifter and chorus in and out of the
 * player's layer, with and without listening.
 *
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7413 &
 *   [CHROMIUM_PATH=/path/to/chrome] pnpm exec tsx scripts/harmonic/unstrung-smoke.ts <out-dir> [base-url]
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium, type Page } from 'playwright';

const out = process.argv[2];
const base = process.argv[3] ?? 'http://localhost:7413';
if (!out) {
  console.error('usage: unstrung-smoke.ts <out-dir> [base-url]');
  process.exit(2);
}
mkdirSync(out, { recursive: true });

type Win = { __rmhGame?: { store: { send(c: unknown): void } } };

const command = (page: Page, name: string, ...args: Array<number | string>): Promise<void> =>
  page.evaluate(
    ([n, a]) => {
      (window as unknown as Win).__rmhGame?.store.send({ kind: 'extra', command: n, args: a });
    },
    [name, args] as [string, Array<number | string>],
  );

const consoleLine = async (page: Page, line: string): Promise<void> => {
  const [name, ...rest] = line.split(' ');
  await command(page, name, ...rest);
  await page.waitForTimeout(100);
};

const tick = (page: Page): Promise<number> =>
  page.evaluate(
    () =>
      (window as unknown as { __rmhGame?: { debug(): { tick: number } } }).__rmhGame?.debug()
        .tick ?? -1,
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
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  const problems: string[] = [];
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
  page.on('console', (m) => {
    if (m.type() === 'error' && !m.text().startsWith('Failed to load resource'))
      problems.push(`console: ${m.text()}`);
  });
  await page.goto(`${base}/?level=dev_unstrung&hud=1`, { waitUntil: 'load', timeout: 180_000 });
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
  await page.waitForTimeout(1000);
  await command(page, 'sv_cheats', 1);
  await command(page, 'god');
  // Take the Tuner (walk onto it), and equip it.
  await command(page, 'setpos', 150, 120, 1);
  await page.waitForTimeout(1500);
  type Inp = { weaponSelect: number; held: { key: Set<string> } };
  await page.evaluate(() => {
    (window as unknown as { __rmhInput: Inp }).__rmhInput.weaponSelect = 4;
  });
  await page.waitForTimeout(1500);
  const shot = async (name: string): Promise<void> => {
    await page.screenshot({ path: path.join(out, `${name}.png`) });
    console.warn('shot', name, 'tick', await tick(page));
  };
  const listen = async (): Promise<void> => {
    await page.evaluate(() => {
      (window as unknown as { __rmhInput: Inp }).__rmhInput.held.key.add('attack2');
    });
    await page.waitForTimeout(200);
    await page.evaluate(() => {
      (window as unknown as { __rmhInput: Inp }).__rmhInput.held.key.delete('attack2');
    });
    await page.waitForTimeout(500);
  };
  const layer = (l: string) => consoleLine(page, `ent_fire harmonic_phase SetLayer ${l}`);
  // The steady drifter at (560, 80), seen from the east side of the bulkheads.
  await command(page, 'setpos', 470, 130, 1);
  await command(page, 'setang', 2, -29, 0);
  await page.waitForTimeout(1200);
  await shot('1-drifter-in-layer');
  await layer('present');
  await page.waitForTimeout(800);
  await shot('2-drifter-out-of-layer');
  await listen();
  await shot('3-drifter-ghost-listening');
  await page.waitForTimeout(6500);
  await layer('past');
  // The steady chorus of three at (560, 240).
  await command(page, 'setpos', 470, 190, 1);
  await command(page, 'setang', 2, 29, 0);
  await page.waitForTimeout(1200);
  await shot('4-chorus');
  await listen();
  await shot('5-chorus-real-revealed');
  if (problems.length) console.warn('PROBLEMS', problems.slice(0, 8));
  await browser.close();
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
