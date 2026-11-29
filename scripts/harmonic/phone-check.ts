/**
 * Phone and tablet check of Harmonic's touch controls (plan H5.3; not part of any test suite). Opens
 * `/?level=dev_touch&touch=1` of the bare harness (`models-harness/serve.ts`: no Postgres, no SSR,
 * Harmonic's whole in-game UI mounted with the touch controls forced on) on a device matrix — iPhone SE
 * and iPhone 15 (notch / home-indicator safe areas, landscape) and an Android tablet — and drives it
 * with REAL touch input (CDP `Input.dispatchTouchEvent`): the thumbstick, drag-to-look, fire, the
 * weapon picker (prybar → pulse → coil → Tuner), Shift and Listen. It asserts:
 *
 *   - every touch control lies outside the emulated safe-area insets, on screen, is the topmost element
 *     at its centre and is at least 44 x 44 CSS px;
 *   - no HUD panel or subtitle overlaps a touch button (stick hint ring included);
 *   - the controls reach the game: stick moves the player, look drag turns the view, fire spends ammo,
 *     the picker switches weapons, the Tuner's fire button reads "Shift" and Listen sets `listening`.
 *
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts 7406 &
 *   [CHROMIUM_PATH=/path/to/chrome] pnpm exec tsx scripts/harmonic/phone-check.ts <out-dir> [base-url] \
 *     [--devices iphone-se,iphone-15,android-tablet]
 *
 * Writes JPEG screenshots to <out-dir>; exits non-zero when any check fails.
 */
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium, type BrowserContext, type CDPSession, type Page } from 'playwright';

const argv = process.argv.slice(2);
const flag = (k: string): string | undefined => {
  const i = argv.indexOf(`--${k}`);
  return i >= 0 ? argv[i + 1] : undefined;
};
const positional = argv.filter(
  (a, i) => !a.startsWith('--') && !(argv[i - 1] ?? '').startsWith('--'),
);
const out = positional[0];
const base = positional[1] ?? 'http://127.0.0.1:7406';
if (!out) {
  console.error('usage: phone-check.ts <out-dir> [base-url] [--devices a,b]');
  process.exit(2);
}
mkdirSync(out, { recursive: true });

interface Insets {
  top: number;
  right: number;
  bottom: number;
  left: number;
}
interface Device {
  id: string;
  /** Portrait CSS size; the check plays landscape. */
  width: number;
  height: number;
  dpr: number;
  safe: Insets;
}
const DEVICES: Device[] = [
  {
    id: 'iphone-se',
    width: 375,
    height: 667,
    dpr: 2,
    safe: { top: 0, right: 0, bottom: 0, left: 0 },
  },
  // iPhone 15 landscape: notch on the left or right, home indicator at the bottom.
  {
    id: 'iphone-15',
    width: 393,
    height: 852,
    dpr: 3,
    safe: { top: 0, right: 59, bottom: 21, left: 59 },
  },
  // An Android tablet (edge-to-edge Chrome: status bar, gesture bar).
  {
    id: 'android-tablet',
    width: 800,
    height: 1280,
    dpr: 2,
    safe: { top: 24, right: 0, bottom: 16, left: 0 },
  },
];
const only = flag('devices')?.split(',');

const problems: string[] = [];
const log = (s: string) => process.stdout.write(`${s}\n`);
const check = (device: string, name: string, ok: boolean, detail = '') => {
  log(`    ${ok ? 'ok  ' : 'FAIL'} ${name}${detail ? ` — ${detail}` : ''}`);
  if (!ok) problems.push(`${device}: ${name}${detail ? ` — ${detail}` : ''}`);
};

type Win = {
  __rmhGame?: {
    store: { send(c: unknown): void; getSnapshot(): { ext?: unknown } };
    debug?: () => {
      origin: { x: number; y: number; z: number } | null;
      stats: { drawCalls: number };
    };
  };
  __rmhInput?: { analog: { touch: { x: number; y: number } }; lookYaw: number; lookPitch: number };
  __lookTotal?: number;
};

class Phone {
  constructor(
    readonly device: Device,
    readonly page: Page,
    readonly cdp: CDPSession,
  ) {}

  async touch(
    type: 'touchStart' | 'touchMove' | 'touchEnd',
    points: Array<{ x: number; y: number; id: number }>,
  ): Promise<void> {
    await this.cdp.send('Input.dispatchTouchEvent', {
      type,
      touchPoints: points.map((p) => ({ ...p, radiusX: 4, radiusY: 4, force: 1 })),
    });
  }
  async tapAt(x: number, y: number, holdMs = 80): Promise<void> {
    await this.touch('touchStart', [{ x, y, id: 1 }]);
    await this.page.waitForTimeout(holdMs);
    await this.touch('touchEnd', []);
    await this.page.waitForTimeout(200);
  }
  async centre(label: RegExp): Promise<{ x: number; y: number } | null> {
    return this.page.evaluate(
      ({ src }) => {
        const re = new RegExp(src, 'i');
        for (const el of document.querySelectorAll<HTMLElement>('.tf2g-touch-btn')) {
          if (!re.test(el.getAttribute('aria-label') ?? '')) continue;
          const r = el.getBoundingClientRect();
          if (r.width > 0) return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        }
        return null;
      },
      { src: label.source },
    );
  }
  async tap(label: RegExp): Promise<boolean> {
    const c = await this.centre(label);
    if (c) await this.tapAt(c.x, c.y);
    return !!c;
  }
  async hold(label: RegExp, ms: number): Promise<boolean> {
    const c = await this.centre(label);
    if (!c) return false;
    await this.touch('touchStart', [{ x: c.x, y: c.y, id: 1 }]);
    await this.page.waitForTimeout(ms);
    await this.touch('touchEnd', []);
    return true;
  }
  async shot(name: string): Promise<void> {
    await this.page.screenshot({
      path: path.join(out, `${this.device.id}-${name}.jpg`),
      type: 'jpeg',
      quality: 70,
      timeout: 120_000,
    });
  }
  async command(name: string, ...args: number[]): Promise<void> {
    await this.page.evaluate(
      ([n, a]) =>
        (window as unknown as Win).__rmhGame?.store.send({ kind: 'extra', command: n, args: a }),
      [name, args] as [string, number[]],
    );
  }
  async origin(): Promise<{ x: number; y: number } | null> {
    return this.page.evaluate(() => (window as unknown as Win).__rmhGame?.debug?.().origin ?? null);
  }
  async hud(): Promise<{
    weapon?: { ammo: number };
    tuner?: { listening: boolean };
    loadout?: { slots: number[]; active: number };
  }> {
    return this.page.evaluate(
      () => ((window as unknown as Win).__rmhGame?.store.getSnapshot().ext ?? {}) as never,
    );
  }
}

/** Runs in the page: layout checks on the touch buttons and the HUD. */
function auditInPage(safe: Insets): {
  buttons: number;
  unsafe: string[];
  covered: string[];
  small: string[];
  overlap: string[];
} {
  const W = window.innerWidth;
  const H = window.innerHeight;
  const name = (e: Element) =>
    (e.getAttribute('aria-label') || e.textContent || e.className || '').toString().slice(0, 30);
  const rect = (e: Element) => e.getBoundingClientRect();
  const btns = [...document.querySelectorAll<HTMLElement>('.tf2g-touch-btn')].filter(
    (b) => rect(b).width > 0,
  );
  const out = {
    buttons: btns.length,
    unsafe: [] as string[],
    covered: [] as string[],
    small: [] as string[],
    overlap: [] as string[],
  };
  for (const b of btns) {
    const r = rect(b);
    const n = name(b);
    if (
      r.left < safe.left - 0.5 ||
      r.top < safe.top - 0.5 ||
      r.right > W - safe.right + 0.5 ||
      r.bottom > H - safe.bottom + 0.5
    )
      out.unsafe.push(
        `${n} [${Math.round(r.left)},${Math.round(r.top)},${Math.round(r.right)},${Math.round(r.bottom)}]`,
      );
    const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    if (top !== b && !b.contains(top)) out.covered.push(`${n} under ${top?.className}`);
    if (r.width < 43.5 || r.height < 43.5)
      out.small.push(`${n} ${Math.round(r.width)}x${Math.round(r.height)}`);
  }
  // HUD panels and subtitles must not sit under a button; the HUD must stay inside the safe area.
  const hud = [
    ...document.querySelectorAll<HTMLElement>('.harmonic-hud-panel, .harmonic-hud-subtitles'),
  ].filter((e) => rect(e).width > 0);
  for (const h of hud) {
    const r = rect(h);
    if (
      r.left < safe.left - 0.5 ||
      r.top < safe.top - 0.5 ||
      r.right > W - safe.right + 0.5 ||
      r.bottom > H - safe.bottom + 0.5
    )
      out.unsafe.push(`HUD ${name(h)}`);
    for (const b of btns) {
      const q = rect(b);
      if (r.left < q.right && q.left < r.right && r.top < q.bottom && q.top < r.bottom)
        out.overlap.push(`${name(h)} x ${name(b)}`);
    }
  }
  return out;
}

async function audit(p: Phone, view: string): Promise<void> {
  const a = await p.page.evaluate(auditInPage, p.device.safe);
  check(
    p.device.id,
    `${view}: ${a.buttons} buttons in the safe area`,
    a.unsafe.length === 0,
    a.unsafe.join('; '),
  );
  check(
    p.device.id,
    `${view}: every button is the topmost at its centre`,
    a.covered.length === 0,
    a.covered.join('; '),
  );
  check(p.device.id, `${view}: targets >= 44px`, a.small.length === 0, a.small.join('; '));
  check(
    p.device.id,
    `${view}: HUD clear of the buttons`,
    a.overlap.length === 0,
    a.overlap.join('; '),
  );
}

async function runDevice(
  browser: Awaited<ReturnType<typeof chromium.launch>>,
  device: Device,
): Promise<void> {
  log(
    `\n${device.id} (${device.height}x${device.width} landscape, safe ${JSON.stringify(device.safe)})`,
  );
  const ctx: BrowserContext = await browser.newContext({
    viewport: { width: device.height, height: device.width },
    deviceScaleFactor: device.dpr,
    isMobile: true,
    hasTouch: true,
  });
  await ctx.addInitScript('globalThis.__name = (f) => f;');
  const page = await ctx.newPage();
  page.on('pageerror', (e) => problems.push(`${device.id}: pageerror ${e.message}`));
  page.on('console', (m) => {
    if (m.type() === 'error' && !m.text().startsWith('Failed to load resource'))
      problems.push(`${device.id}: console ${m.text().slice(0, 200)}`);
  });
  const cdp = await ctx.newCDPSession(page);
  await cdp.send('Emulation.setSafeAreaInsetsOverride' as never, { insets: device.safe } as never);
  const p = new Phone(device, page, cdp);
  await page.goto(`${base}/?level=dev_touch&touch=1`, { waitUntil: 'load', timeout: 180_000 });
  await page.waitForFunction(
    () => ((window as unknown as Win).__rmhGame?.debug?.().stats.drawCalls ?? 0) > 0,
    undefined,
    { timeout: 180_000 },
  );
  await page.waitForTimeout(1500);
  // The safe-area override reaches env(); the app's --app-safe-* read it.
  await p.command('sv_cheats', 1);
  // Track every look delta the overlay adds (the tick zeroes the field after reading it).
  await page.evaluate(() => {
    const w = window as unknown as Win;
    const inp = w.__rmhInput!;
    let v = inp.lookYaw;
    w.__lookTotal = 0;
    Object.defineProperty(inp, 'lookYaw', {
      get: () => v,
      set: (nv: number) => {
        if (nv !== 0) w.__lookTotal! += Math.abs(nv - v);
        v = nv;
      },
    });
  });

  await page.waitForTimeout(600);
  await audit(p, 'unarmed');
  await p.shot('01-unarmed');

  // The thumbstick: touch in the move zone, drag right, the player moves.
  const o0 = await p.origin();
  const sx = device.safe.left + 120;
  const sy = device.width * 0.65;
  await p.touch('touchStart', [{ x: sx, y: sy, id: 1 }]);
  await page.waitForTimeout(150);
  await p.touch('touchMove', [{ x: sx + 50, y: sy, id: 1 }]);
  await page.waitForTimeout(700);
  await p.shot('02-stick-held');
  const analog = await page.evaluate(() => (window as unknown as Win).__rmhInput!.analog.touch);
  await p.touch('touchEnd', []);
  const o1 = await p.origin();
  check(
    device.id,
    'thumbstick drives the analog input',
    Math.abs(analog.x) + Math.abs(analog.y) > 0.3,
    JSON.stringify(analog),
  );
  check(
    device.id,
    'thumbstick moves the player',
    !!o0 && !!o1 && Math.hypot(o1.x - o0.x, o1.y - o0.y) > 3,
    `${JSON.stringify(o0)} -> ${JSON.stringify(o1)}`,
  );

  // Drag to look in the right zone (above the buttons), two-finger: stick and look at once.
  const lx = device.height * 0.55;
  const ly = device.width * 0.4;
  await p.touch('touchStart', [{ x: lx, y: ly, id: 2 }]);
  for (let i = 1; i <= 8; i++) {
    await p.touch('touchMove', [{ x: lx + i * 12, y: ly + i * 3, id: 2 }]);
    await page.waitForTimeout(30);
  }
  await p.touch('touchEnd', []);
  const look = await page.evaluate(() => (window as unknown as Win).__lookTotal ?? 0);
  check(device.id, 'drag-to-look turns the view', look > 1, `${look.toFixed(1)} deg`);

  // Collect all four weapons (cheat setpos over each pickup), then the picker.
  for (const [x, y] of [
    [140, 192],
    [220, 192],
    [300, 192],
    [380, 192],
    [220, 100],
    [300, 100],
  ]) {
    await p.command('setpos', x, y, 20);
    await page.waitForTimeout(450);
  }
  await p.command('setpos', 120, 192, 1);
  await p.command('setang', 0, 0, 0);
  await page.waitForTimeout(800);
  let h = await p.hud();
  check(
    device.id,
    'four weapons owned',
    (h.loadout?.slots.length ?? 0) === 4,
    JSON.stringify(h.loadout),
  );

  await p.tap(/Weapon 2/);
  await page.waitForTimeout(1200);
  h = await p.hud();
  check(
    device.id,
    'picker: slot 2 (pulse) selected',
    h.loadout?.active === 2,
    JSON.stringify(h.loadout),
  );
  await audit(p, 'pulse');
  await p.shot('03-pulse');

  // Fire: hold the fire button; ammo drops.
  const before = (await p.hud()).weapon?.ammo ?? 0;
  await p.hold(/^Fire$/, 600);
  await page.waitForTimeout(300);
  const after = (await p.hud()).weapon?.ammo ?? 0;
  check(device.id, 'fire button spends ammo', after < before, `${before} -> ${after}`);

  await p.tap(/Weapon 3/);
  await page.waitForTimeout(1500);
  h = await p.hud();
  check(
    device.id,
    'picker: slot 3 (coil) selected',
    h.loadout?.active === 3,
    JSON.stringify(h.loadout),
  );
  check(device.id, 'coil has an Aim button', !!(await p.centre(/^Aim$/)));
  await audit(p, 'coil');
  await p.shot('04-coil');

  await p.tap(/Weapon 4/);
  await page.waitForTimeout(1500);
  h = await p.hud();
  check(
    device.id,
    'picker: slot 4 (Tuner) selected',
    h.loadout?.active === 4,
    JSON.stringify(h.loadout),
  );
  check(
    device.id,
    'Tuner: fire button reads Shift',
    !!(await p.centre(/^Shift$/)) && !(await p.centre(/^Fire$/)),
  );
  check(device.id, 'Tuner: no Reload button', !(await p.centre(/^Reload$/)));
  await audit(p, 'tuner');
  await p.shot('05-tuner');

  // Listen: holding the secondary sets `listening`.
  const c = await p.centre(/^Listen$/);
  check(device.id, 'Tuner has a Listen button', !!c);
  if (c) {
    await p.touch('touchStart', [{ x: c.x, y: c.y, id: 1 }]);
    await page.waitForTimeout(700);
    h = await p.hud();
    await p.shot('06-tuner-listening');
    await p.touch('touchEnd', []);
    check(
      device.id,
      'Listen puts the Tuner in listening',
      !!h.tuner?.listening,
      JSON.stringify(h.tuner),
    );
  }
  await p.tap(/^Shift$/);
  await page.waitForTimeout(400);

  // The pause menu through the Menu button; the controls stand down behind it.
  await p.tap(/^Menu$/);
  await page.waitForTimeout(500);
  await p.shot('07-pause');
  check(
    device.id,
    'Menu opens the pause menu and hides the controls',
    (await page.locator('.tf2g-touch-btn').count()) === 0,
  );

  // Subtitles and the hint line over the controls: a radio script on the dialogue level.
  await page.goto(`${base}/?level=dev_dialogue&touch=1`, { waitUntil: 'load', timeout: 180_000 });
  await page.waitForFunction(
    () => ((window as unknown as Win).__rmhGame?.debug?.().stats.drawCalls ?? 0) > 0,
    undefined,
    { timeout: 180_000 },
  );
  await page.waitForTimeout(1500);
  await p.command('sv_cheats', 1);
  await page.evaluate(() => {
    const g = (window as unknown as Win).__rmhGame!;
    g.store.send({ kind: 'extra', command: 'ent_fire', args: ['dev_radio_check', 'Start'] });
    g.store.send({ kind: 'extra', command: 'ent_fire', args: ['dev_hint', 'ShowHint'] });
  });
  await page.waitForSelector('.harmonic-hud-subtitle', { timeout: 30_000 }).catch(() => {});
  await page.waitForTimeout(500);
  check(
    device.id,
    'a subtitle is showing',
    (await page.locator('.harmonic-hud-subtitle').count()) > 0,
  );
  await audit(p, 'subtitles');
  await p.shot('08-subtitles');
  await ctx.close();
}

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
  for (const d of DEVICES.filter((x) => !only || only.includes(x.id))) await runDevice(browser, d);
  await browser.close();
  if (problems.length) {
    console.error(`\n${problems.length} problem(s):\n${problems.join('\n')}`);
    process.exit(1);
  }
  log('\nall checks passed');
}

await main();
