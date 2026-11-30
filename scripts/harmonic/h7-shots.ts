/**
 * Key-moment screenshots of chapter 7 (plan H4.7): the Drive-room console and the three epilogues.
 * Usage:
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7433 &
 *   [CHROMIUM_PATH=...] pnpm exec tsx scripts/harmonic/h7-shots.ts <out-dir> [base-url] [level ...]
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium, type Page } from 'playwright';

const out = process.argv[2];
const base = process.argv[3] ?? 'http://127.0.0.1:7433';
const only = process.argv.slice(4);
if (!out) {
  console.error('usage: h7-shots.ts <out-dir> [base-url] [level ...]');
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

type View = [
  name: string,
  x: number,
  y: number,
  z: number,
  pitch: number,
  yaw: number,
  pre?: string[],
  wait?: number,
];

const LEVELS: Record<string, View[]> = {
  h7_harmonic: [
    ['1-start', 40, 0, 64, 0, 0],
    ['2-console', 200, -60, 70, 8, 15],
    ['3-panels-close', 300, -40, 60, 25, 0],
    ['4-lind', 140, -60, 66, 2, 335],
    ['4b-sana', 140, 60, 66, 2, 25],
    ['4c-panels', 230, 0, 60, 10, 0],
    ['5-drive', 380, 0, 100, 5, 0],
    ['6-seq-anchor', 250, 0, 70, 8, 0, ['glow_idle Disable', 'glow_cold Enable']],
    ['7-seq-release', 250, 0, 70, 8, 0, ['glow_cold Disable', 'glow_warm Enable']],
    ['8-seq-silence', 250, 0, 70, 8, 0, ['glow_warm Disable']],
  ],
  h7_epilogue_anchor: [
    ['1-start', 8700, 0, 64, 2, 0],
    ['2-ramp', 8950, 0, 74, 6, 0],
    ['3-deck', 9770, 0, 394, 4, 0],
    ['4-watch', 9940, 150, 394, 20, 0, [], 1500],
    ['5-convoy', 9800, 0, 394, 2, 180, ['convoy_3 Enable', 'convoy_4 Enable']],
    ['6-workers', 8700, 0, 64, 2, 180, ['worker_0 Enable', 'worker_1 Enable', 'worker_2 Enable']],
    ['7-ship-wide', 8800, -300, 90, 5, 20],
  ],
  h7_epilogue_release: [
    ['1-start', 60, -120, 64, 2, 0],
    ['2-ship-wall', 60, -200, 64, 15, 270],
    ['3-pavel', 20, -90, 64, 0, 295],
    ['4-quay-north', 60, -120, 64, 2, 90],
    ['5-office', 520, 0, 64, 2, 0],
    ['6-ledger', 800, 0, 64, 25, 0],
    ['7-sheds', 700, 0, 70, 3, 340],
  ],
  h7_epilogue_silence: [
    ['1-start', 700, -250, 64, 3, 180],
    ['2-wreck-back', 300, -300, 64, 0, 0],
    ['3-walk', -900, -260, 64, 2, 180],
    ['4-east-dawn', -1700, -180, 64, 5, 0],
    ['5-end', -3100, -100, 64, 3, 180],
  ],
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
  for (const [level, views] of Object.entries(LEVELS)) {
    if (only.length && !only.includes(level)) continue;
    const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
    page.on('pageerror', (e) => problems.push(`${level} pageerror: ${e.message}`));
    await page.goto(`${base}/?level=${level}&hud=1&bake=fast`, {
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
    await page.waitForTimeout(9000);
    await command(page, 'sv_cheats', 1);
    await command(page, 'god');
    await command(page, 'noclip');
    for (const [name, x, y, z, pitch, yaw, pre = [], wait = 1200] of views) {
      for (const l of pre) await fire(page, l);
      await command(page, 'setpos', x, y, z);
      await command(page, 'setang', pitch, yaw, 0);
      await page.waitForTimeout(wait);
      await page.screenshot({ path: path.join(out, `${level}-${name}.png`) });
      process.stdout.write(`shot ${level}-${name}\n`);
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
