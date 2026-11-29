/**
 * Beat screenshots of h3_still_point (plan H4.3): one per beat, with the level's own I/O fired
 * through the console. Usage:
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7431 &
 *   [CHROMIUM_PATH=...] pnpm exec tsx scripts/harmonic/h3-shots.ts <out-dir> [base-url]
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium, type Page } from 'playwright';

const out = process.argv[2];
const base = process.argv[3] ?? 'http://127.0.0.1:7431';
if (!out) {
  console.error('usage: h3-shots.ts <out-dir> [base-url]');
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
  await page.goto(`${base}/?level=h3_still_point&hud=1&bake=fast`, {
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
  await page.waitForTimeout(6000);
  await page.screenshot({ path: path.join(out, '1-mast-start.png') });
  await command(page, 'sv_cheats', 1);
  await command(page, 'god');
  await command(page, 'noclip');
  await view(page, '2-mast-room', 100, 40, 64, 5, 330);
  await view(page, '3-ice-from-door', 340, 0, 64, 0, 0);
  await view(page, '4-open-ice-cover', 900, -60, 64, 3, 15);
  await fire(page, 'wave1_wake Trigger');
  await view(page, '5-wave1', 1000, 0, 64, 0, 40, 3000);
  await view(page, '6-shed', 1780, 0, 64, 0, 0);
  await fire(page, 'sniper_wake Trigger');
  await view(page, '7-sniper-platform', 2500, 100, 64, 2, 335, 2500);
  await view(page, '8-focus-approach', 4000, -60, 70, 2, 5);
  await fire(page, 'ship_ghost Enable');
  await view(page, '9-ship-ghost-from-focus', 4380, 200, 70, 4, 0);
  await view(page, '9b-ship-ghost-wide', 4900, 0, 90, 6, 0);
  await fire(page, 'ship_ghost Disable');
  await fire(page, 'ship_solid Enable');
  await fire(page, 'ship_collide Enable');
  await view(page, '10-ship-solid-from-gate', 5050, 0, 70, 8, 0, 1500);
  await view(page, '11-ship-solid-foot', 5400, -1000, 70, 14, 60, 1500);
  await fire(page, 'gate Close');
  await view(page, '12-gate-closed-west', 4800, 0, 70, 0, 0, 1500);
  await view(page, '13-gangway-foot-up', 5480, -950, 60, 10, 90, 1500);
  await view(page, '14-gangway-overview', 5200, -1050, 330, 25, 40, 1500);
  await view(page, '15-gangway-mid', 5800, -300, 140, 5, 90, 1500);
  for (let i = 0; i < 6; i++) await fire(page, `seg_${i} Open`);
  await view(page, '16-segments-fallen', 5480, -300, 130, 8, 90, 3500);
  await view(page, '17-deck', 6700, 220, 350, 5, 0, 1500);
  await view(page, '17b-ship-from-ice-solid', 4700, -300, 70, 8, 355, 1500);
  await fire(page, 'run_clock_start Trigger');
  await view(page, '18-run-hud', 5480, -700, 80, 10, 90, 2500);
  await browser.close();
  if (problems.length) {
    console.error(problems.join('\n'));
    process.exit(1);
  }
}
await main();
