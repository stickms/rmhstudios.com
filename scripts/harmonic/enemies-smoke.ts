/**
 * Browser check for the enemy AI (plan H2.2): opens `/?level=dev_enemies` of the bare harness
 * (`models-harness/serve.ts`), stands the player in the arena (god mode) and screenshots the
 * contractors engaging, one dying (`ent_fire <name> Kill` through the console) and the sniper
 * telegraphing.
 *
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7407 &
 *   [CHROMIUM_PATH=/path/to/chrome] pnpm exec tsx scripts/harmonic/enemies-smoke.ts <out-dir> [base-url]
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium, type Page } from 'playwright';

const out = process.argv[2];
const base = process.argv[3] ?? 'http://localhost:7407';
if (!out) {
  console.error('usage: enemies-smoke.ts <out-dir> [base-url]');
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
  await page.goto(`${base}/?level=dev_enemies`, { waitUntil: 'load', timeout: 180_000 });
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
  // Between the cover walls, facing the squad.
  await command(page, 'setpos', 620, 384, 1);
  await command(page, 'setang', 0, 0, 0);
  const shot = async (name: string): Promise<void> => {
    await page.screenshot({ path: path.join(out, `${name}.png`) });
    console.warn('shot', name, 'tick', await tick(page));
  };
  await page.waitForTimeout(2500);
  await shot('1-engaging');
  await page.waitForTimeout(1500);
  await shot('2-firefight');
  // The shield-bearer has walked up and fills the view: remove it to see the squad behind it.
  await consoleLine(page, 'ent_fire shield_a Kill');
  await command(page, 'setpos', 480, 384, 1);
  await page.waitForTimeout(2500);
  await shot('2b-squad');
  await consoleLine(page, 'ent_fire trooper_b Kill');
  await page.waitForTimeout(500);
  await shot('3-dying');
  await page.waitForTimeout(1500);
  await shot('4-dead');
  // Face the perch for the sniper's laser.
  await command(page, 'setpos', 1100, 260, 1);
  await command(page, 'setang', -6, 17, 0);
  for (let i = 0; i < 6; i++) {
    await page.waitForTimeout(350);
    await shot(`5-sniper-${i}`);
  }
  if (problems.length) console.warn('PROBLEMS', problems.slice(0, 8));
  await browser.close();
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
