// ─────────────────────────────────────────────────────────────────────────────
// What of web-rs/games/kit only a browser shows, on a page of its own (web-rs/games/kit/proof) that is never on the
// site: the canvas and its size, keys that are held, the finger, and the hub, against a real Socket.IO server that goes
// away and comes back.
//
//   bash scripts/web-rs/machine.sh e2e chromium games-kit.mjs
// ─────────────────────────────────────────────────────────────────────────────
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import playwright from 'playwright';
import { Server } from 'socket.io';

const { values: args } = parseArgs({ options: { browser: { type: 'string', default: 'chromium' } } });
const WORKSPACE = new URL('../../web-rs/', import.meta.url).pathname;
const target = join(process.env.CARGO_TARGET_DIR ?? join(WORKSPACE, 'target'), 'quick-browser');
const out = mkdtempSync(join(tmpdir(), 'games-kit-'));
const build = (command, with_) =>
  execFileSync(command, with_, {
    cwd: WORKSPACE,
    env: { ...process.env, CARGO_TARGET_DIR: target },
    stdio: ['ignore', 'ignore', 'inherit'],
  });
const wasm = ['--target', 'wasm32-unknown-unknown', '--profile', 'browser-quick'];
build('cargo', ['build', '--locked', '--quiet', '-p', 'kit-proof', ...wasm]);
const built = join(target, 'wasm32-unknown-unknown/browser-quick/kit_proof.wasm');
build('wasm-bindgen', ['--target', 'web', '--no-typescript', '--out-dir', out, '--out-name', 'proof', built]);

let port = 0;
const asked = [];
const answer = (request, response) => {
  const url = request.url.split('?')[0];
  const file = { '/proof.js': 'text/javascript', '/proof_bg.wasm': 'application/wasm' }[url];
  if (file) return response.writeHead(200, { 'content-type': file }).end(readFileSync(join(out, url)));
  if (url === '/api/auth/get-session')
    return response.writeHead(200, { 'content-type': 'application/json' }).end('{"session":{"token":"t1"},"user":{}}');
  if (url !== '/') return response.writeHead(204).end();
  const seed = JSON.stringify({ user: null, title: null, hub: { url: `http://localhost:${port}/`, protocol: 'p1' } });
  response.writeHead(200, { 'content-type': 'text/html' }).end(
    `<!doctype html><html lang="en"><body style="margin:0"><div id="play"></div>
     <script type="application/json" id="play-seed">${seed}</script>
     <script type="module">import start from '/proof.js'; await start();</script>`,
  );
};

/** The site and its hub on one port. */
function serve() {
  const site = createServer(answer);
  const hub = new Server(site, { path: '/socket/' });
  hub.on('connection', (socket) => {
    asked.push(socket.handshake.auth);
    socket.emit('welcome', { word: 'hello' });
    socket.on('say', (said) => socket.emit('said', said, 2));
  });
  return new Promise((done) => site.listen(port, () => ((port = site.address().port), done({ site, hub }))));
}

const wrong = [];
const holds = (name, so) => {
  if (!so) wrong.push(name);
  console.log(`${so ? 'ok  ' : 'FAIL'} ${name}`);
};
let running = await serve();
const browser = await playwright[args.browser].launch({
  executablePath: args.browser === 'firefox' ? process.env.FIREFOX_PATH : process.env.CHROMIUM_PATH,
});
try {
  const page = await browser.newPage({ deviceScaleFactor: 3, viewport: { width: 400, height: 300 } });
  page.on('pageerror', (error) => wrong.push(`script: ${error}`));
  await page.goto(`http://localhost:${port}/`);
  await page.locator('canvas').waitFor();
  /** The green square's middle and whether anything red is there, in CSS pixels. */
  const look = () =>
    page.evaluate(() => {
      const canvas = document.querySelector('canvas');
      const { data, width } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
      const scale = width / canvas.clientWidth;
      let [sum, count, red] = [0, 0, null];
      for (let i = 0; i < data.length; i += 4) {
        const at = i / 4;
        if (data[i + 1] === 255 && data[i + 3] === 255) {
          sum += at % width;
          count += 1;
        } else if (data[i] === 255 && data[i + 3] === 255)
          red ??= [(at % width) / scale, Math.floor(at / width) / scale];
      }
      return { x: sum / count / scale, red, width, count: count / scale ** 2 };
    });
  const first = await look();
  holds('the canvas has two pixels for one, at most', first.width === 600 && Math.abs(first.count - 400) < 5);
  holds('it is drawn on', Math.abs(first.x - 20) < 1);
  await page.keyboard.down('d');
  await page.waitForTimeout(500);
  await page.keyboard.up('d');
  const walked = await look();
  await page.waitForTimeout(200);
  holds('a held key walks', walked.x > 45 && walked.x < 110);
  holds('and stops when it is let go', Math.abs((await look()).x - walked.x) < 4);
  await page.keyboard.down('d');
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  await page.waitForTimeout(50);
  const blurred = await look();
  await page.waitForTimeout(200);
  holds('or when the window is left', Math.abs((await look()).x - blurred.x) < 3);
  await page.mouse.move(200, 80);
  await page.mouse.down();
  await page.waitForTimeout(50);
  const { red } = await look();
  holds('the finger is where it is', red && Math.abs(red[0] - 198) < 1.5 && Math.abs(red[1] - 78) < 1.5);
  await page.mouse.up();
  await page.waitForTimeout(50);
  holds('until it is lifted', !(await look()).red);
  await page.evaluate(() => (document.querySelector('canvas').style.width = '200px'));
  await page.setViewportSize({ width: 380, height: 300 });
  await page.waitForTimeout(100);
  holds('a canvas of another size has its pixels', (await look()).width === 400);

  const heard = (text, count = 1) =>
    page.waitForFunction(
      ([text, count]) => [...document.querySelectorAll('li')].filter((li) => li.textContent === text).length === count,
      [text, count],
      { timeout: 12_000 },
    );
  await page.getByRole('button', { name: 'Join' }).click();
  await heard('Connected { again: false }');
  await heard('welcome: hello');
  holds('the hub knows who joined, and by what events', asked[0].token === 't1' && asked[0].protocol === 'p1');
  await page.getByRole('button', { name: 'Say' }).click();
  await heard('said: a "word", ]');
  holds('events go out and come back whole', true);
  await new Promise((done) => running.hub.close(done));
  await heard('Lost');
  running = await serve();
  await heard('Connected { again: true }');
  holds('a hub that was away is joined again', asked.length === 2);
  await page.getByRole('button', { name: 'Leave' }).click();
  await page.waitForTimeout(300);
  holds('and left for good', running.hub.engine.clientsCount === 0);
} catch (error) {
  wrong.push(String(error));
  console.log(`FAIL ${String(error).split('\n').slice(0, 4).join(' ')}`);
} finally {
  await browser.close();
  running.hub.close();
  rmSync(out, { recursive: true, force: true });
}
console.log(wrong.length ? `\n${wrong.length} failed` : '\nall well');
process.exit(wrong.length ? 1 : 0);
