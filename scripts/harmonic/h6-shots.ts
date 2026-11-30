/**
 * Beat screenshots of h6_drive_room (plan H4.6): the approach fight, a lamp beam pulling a drifter,
 * the Drive room (wide, gantry, Lind) and Voss surrendered, with the level's own I/O fired through
 * the console. Usage:
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7440 &
 *   [CHROMIUM_PATH=...] pnpm exec tsx scripts/harmonic/h6-shots.ts <out-dir> [base-url]
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium, type Page } from 'playwright';

const out = process.argv[2];
const base = process.argv[3] ?? 'http://127.0.0.1:7440';
if (!out) {
  console.error('usage: h6-shots.ts <out-dir> [base-url]');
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
const fire = async (page: Page, line: string): Promise<void> => {
  const [t, i, ...v] = line.split(' ');
  await command(page, 'ent_fire', t, i, ...v);
  await page.waitForTimeout(80);
};
const view = async (
  page: Page,
  name: string,
  x: number,
  y: number,
  z: number,
  pitch: number,
  yaw: number,
  wait = 1200,
) => {
  await command(page, 'setpos', x, y, z);
  await command(page, 'setang', pitch, yaw, 0);
  await page.waitForTimeout(wait);
  await page.screenshot({ path: path.join(out, `${name}.png`) });
  process.stdout.write(`shot ${name}\n`);
};

const BAY = ['tuned_a1', 'trooper_a1', 'trooper_a2', 'shield_a1', 'drifter_a1', 'drifter_a2'];

const open = async (browser: Awaited<ReturnType<typeof chromium.launch>>, problems: string[]) => {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
  await page.goto(`${base}/?level=h6_drive_room&hud=1&bake=fast`, {
    waitUntil: 'load',
    timeout: 240_000,
  });
  await page.waitForSelector('canvas', { timeout: 120_000 });
  await page.waitForFunction(
    () =>
      ((
        window as unknown as { __rmhGame?: { debug?: () => { stats: { drawCalls: number } } } }
      ).__rmhGame?.debug?.().stats.drawCalls ?? 0) > 0,
    undefined,
    { timeout: 180_000 },
  );
  await page.waitForTimeout(14000);
  await command(page, 'sv_cheats', 1);
  await command(page, 'god');
  await command(page, 'noclip');
  return page;
};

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
  // Page A: Voss first (no scene has started), then the static views.
  const a = await open(browser, problems);
  await fire(a, 'breach_door Open');
  await fire(a, 'voss Kill');
  await a.waitForTimeout(1500);
  await view(a, '12-voss-surrendered', 2560, 40, 0, 2, 354, 2500);
  await view(a, '13-voss-close', 2780, 20, 0, 0, 358, 1500);
  await view(a, '2-corridor', 200, 0, 0, 0, 0);
  await view(a, '3-bay-wide', 430, -40, 70, 8, 8);
  await view(a, '4-drive-entry', 1420, 0, 56, 6, 0);
  await view(a, '5-drive-wide', 1430, -30, 150, 12, 4, 2000);
  await view(a, '6-drive-gantry', 2600, 560, 270, 18, 215, 2000);
  await view(a, '7-drive-core', 1700, 0, 60, 24, 0, 2000);
  await view(a, '8-lind', 2050, -260, 48, 4, 270);
  await view(a, '9-lind-close', 2050, -340, 56, 2, 270);
  await a.close();
  // Page B: the approach fight, in bursts while the lamp paints and pulls.
  const b = await open(browser, problems);
  await command(b, 'setpos', 560, -30, 1);
  await command(b, 'setang', 0, 18, 0);
  for (const n of BAY) await fire(b, `${n} Wake`);
  for (const n of BAY.slice(0, 4)) await fire(b, `${n} SetEnemy`);
  for (let i = 0; i < 36; i++)
    await b.screenshot({ path: path.join(out, `11-bay-fight-${String(i).padStart(2, '0')}.png`) });
  process.stdout.write('shot bay-fight x36\n');
  await browser.close();
  if (problems.length) {
    console.error(problems.join('\n'));
    process.exit(1);
  }
}

await main();
