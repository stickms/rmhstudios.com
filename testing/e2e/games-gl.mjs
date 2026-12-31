// ─────────────────────────────────────────────────────────────────────────────
// web-rs/games/gl beside three.js: the scenes of web-rs/games/gl/proof, drawn by both and laid over each other, and a
// graphics card that is lost and comes back.
//
//   bash scripts/web-rs/machine.sh e2e chromium games-gl.mjs [--scene <name>] [--out <folder for the pictures>]
// ─────────────────────────────────────────────────────────────────────────────
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import { build as bundle } from 'esbuild';
import playwright from 'playwright';

const { values: args } = parseArgs({
  options: { browser: { type: 'string', default: 'chromium' }, scene: { type: 'string' }, out: { type: 'string' } },
});
const ROOT = new URL('../..', import.meta.url).pathname;
const WORKSPACE = join(ROOT, 'web-rs');
const target = join(process.env.CARGO_TARGET_DIR ?? join(WORKSPACE, 'target'), 'quick-browser');
const work = mkdtempSync(join(tmpdir(), 'games-gl-'));
if (args.out) mkdirSync(args.out, { recursive: true });
const run = (command, with_) =>
  execFileSync(command, with_, {
    cwd: WORKSPACE,
    env: { ...process.env, CARGO_TARGET_DIR: target },
    stdio: ['ignore', 'ignore', 'inherit'],
  });
run('cargo', [
  'build',
  '--locked',
  '--quiet',
  '-p',
  'gl-proof',
  '--target',
  'wasm32-unknown-unknown',
  '--profile',
  'browser-quick',
]);
const built = join(target, 'wasm32-unknown-unknown/browser-quick/gl_proof.wasm');
run('wasm-bindgen', ['--target', 'web', '--no-typescript', '--out-dir', work, '--out-name', 'proof', built]);
await bundle({
  entryPoints: [join(ROOT, 'testing/e2e/games-gl.three.js')],
  bundle: true,
  format: 'esm',
  outfile: join(work, 'three.js'),
});

const page = (body) => `<!doctype html><html lang="en"><body style="margin:0"><div id="play"></div>${body}`;
const site = createServer((request, response) => {
  const url = request.url.split('?')[0];
  const send = (type, content) => response.writeHead(200, { 'content-type': type }).end(content);
  if (['/proof.js', '/three.js'].includes(url)) return send('text/javascript', readFileSync(join(work, url)));
  if (url === '/proof_bg.wasm') return send('application/wasm', readFileSync(join(work, url)));
  if (/^\/kowloon\/fighter\/\w+\.glb$/.test(url))
    return send('model/gltf-binary', readFileSync(join(ROOT, 'public', url)));
  if (url === '/rust')
    return send(
      'text/html',
      page(`<script type="application/json" id="play-seed">{"user":null,"title":null,"hub":null}</script>
      <script type="module">import start from '/proof.js'; await start();</script>`),
    );
  if (url === '/three') return send('text/html', page('<script type="module" src="/three.js"></script>'));
  return response.writeHead(204).end();
});
await new Promise((done) => site.listen(0, done));
const at = `http://localhost:${site.address().port}`;

/** Most a scene may differ: the mean of all channels, and the share of pixels further off than 12 of 255. */
const SCENES = {
  standard: [0.2, 0.01],
  materials: [0.3, 0.01],
  bloom: [0.3, 0.01],
  shaders: [0.3, 0.01],
  // Rougher mirrors are blurred in another way.
  environment: [2, 0.08],
  fighter: [0.5, 0.01],
};
const wrong = [];
const holds = (name, so) => {
  if (!so) wrong.push(name);
  console.log(`${so ? 'ok  ' : 'FAIL'} ${name}`);
};
const browser = await playwright[args.browser].launch({
  executablePath: args.browser === 'firefox' ? process.env.FIREFOX_PATH : process.env.CHROMIUM_PATH,
  args: args.browser === 'firefox' ? [] : ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
  firefoxUserPrefs: args.browser === 'firefox' ? { 'webgl.force-enabled': true } : undefined,
});
try {
  const open = async () => {
    const tab = await browser.newPage({ viewport: { width: 640, height: 440 } });
    tab.on('pageerror', (error) => (wrong.push(`script: ${error.stack}`), tab.close()));
    tab.on('console', (said) => said.type() === 'error' && !said.text().includes('favicon') && wrong.push(said.text()));
    return tab;
  };
  const [rust, three] = [await open(), await open()];
  const shot = (tab) => tab.screenshot({ clip: { x: 0, y: 0, width: 640, height: 400 } });
  for (const [name, [mean, share]] of Object.entries(SCENES)) {
    if (args.scene && args.scene !== name) continue;
    const draw = async (tab, by) => {
      await tab.goto(`${at}/${by}?scene=${name}`);
      await tab.locator('output', { hasText: 'drawn' }).waitFor({ timeout: 12_000 });
      const picture = await shot(tab);
      if (args.out) writeFileSync(join(args.out, `${name}-${by}.png`), picture);
      return picture.toString('base64');
    };
    const pictures = await Promise.all([draw(rust, 'rust'), draw(three, 'three')]);
    const off = await three.evaluate(async (pictures) => {
      const read = async (data) => {
        const image = new Image();
        image.src = `data:image/png;base64,${data}`;
        await image.decode();
        const flat = new OffscreenCanvas(image.width, image.height).getContext('2d');
        flat.drawImage(image, 0, 0);
        return flat.getImageData(0, 0, image.width, image.height).data;
      };
      const [a, b] = [await read(pictures[0]), await read(pictures[1])];
      let [sum, far, dark] = [0, 0, true];
      for (let i = 0; i < a.length; i += 4) {
        const d = [0, 1, 2].map((c) => Math.abs(a[i + c] - b[i + c]));
        sum += d[0] + d[1] + d[2];
        far += Math.max(...d) > 12 ? 1 : 0;
        dark &&= a[i] + a[i + 1] + a[i + 2] < 12;
      }
      return { mean: (sum / a.length / 3) * 4, share: far / (a.length / 4), dark };
    }, pictures);
    holds(
      `${name}: ${off.mean.toFixed(2)} of 255 off, ${(off.share * 100).toFixed(2)}% of the pixels more than 12`,
      !off.dark && off.mean <= mean && off.share <= share,
    );
  }
  if (!args.scene) {
    await rust.goto(`${at}/rust?scene=materials`);
    await rust.locator('output', { hasText: 'drawn' }).waitFor();
    const before = await shot(rust);
    await rust.evaluate(() => {
      window.lose = document.querySelector('canvas').getContext('webgl2').getExtension('WEBGL_lose_context');
      window.lose.loseContext();
    });
    await rust.locator('output', { hasText: /^$/ }).waitFor({ state: 'attached' });
    await rust.evaluate(() => window.lose.restoreContext());
    await rust.locator('output', { hasText: 'drawn' }).waitFor();
    holds('a card that was lost draws the same again', before.equals(await shot(rust)));
  }
} catch (error) {
  wrong.push(String(error));
} finally {
  await browser.close();
  site.close();
  rmSync(work, { recursive: true, force: true });
}
if (wrong.length) {
  console.error(`\n${[...new Set(wrong)].join('\n')}`);
  process.exit(1);
}
