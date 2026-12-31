// Half-Life 2 and Portal on their real maps: each level loaded, photographed in a few places and timed. It needs what is published, which is read from the site once and kept in --keep,
// never in the repository.
//
//   node web-rs/crates/sp-client/proof/look.mjs --keep <folder> [--game portal] [--map testchmb_a_00] [--spots 6]
//     --wasm <folder of wasm-bindgen's output> [--time] [--wait <ms before the first picture>]
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { dirname, join } from 'node:path';
import { parseArgs } from 'node:util';
import playwright from 'playwright';

const { values: args } = parseArgs({
  options: {
    keep: { type: 'string' },
    game: { type: 'string', default: 'portal' },
    map: { type: 'string' },
    spots: { type: 'string', default: '6' },
    wasm: { type: 'string' },
    time: { type: 'boolean' },
    wait: { type: 'string', default: '1500' },
  },
});
const MAPS = {
  hl2: ['d1_trainstation_01', 'd1_trainstation_02'],
  portal: [0, 1, 2, 3, 4, 5, 6].map((n) => `testchmb_a_0${n}`),
};
const out = join(args.keep, 'look');
mkdirSync(out, { recursive: true });
const TYPES = {
  json: 'application/json',
  js: 'text/javascript',
  wasm: 'application/wasm',
  webp: 'image/webp',
  mp3: 'audio/mpeg',
};
const page = (script) =>
  `<!doctype html><html lang="en"><body style="margin:0;background:#000"><div id="play"></div>${script}`;
const site = createServer(async (request, response) => {
  const path = request.url.split('?')[0];
  const send = (type, content) =>
    response
      .writeHead(200, {
        'content-type': type,
        'content-length': content.length,
      })
      .end(content);
  if (path === '/rust')
    return send(
      'text/html',
      page(`<script type="application/json" id="play-seed">{"user":null,"title":null,"hub":null}</script>
      <script type="module">import * as all from '/wasm/proof.js'; window.on = all; await all.default();</script>`),
    );
  if (path.startsWith('/wasm/'))
    return send(TYPES[path.split('.').pop()], readFileSync(join(args.wasm, path.slice(6))));
  if (!/^\/api\/\w+-game\/assets\/[\w./-]+$/.test(path) || path.includes('..')) return response.writeHead(404).end();
  const kept = join(args.keep, path);
  if (!existsSync(kept)) {
    const answer = await fetch(`https://rmhstudios.com${path}`);
    if (!answer.ok) return response.writeHead(answer.status).end();
    mkdirSync(dirname(kept), { recursive: true });
    writeFileSync(kept, Buffer.from(await answer.arrayBuffer()));
  }
  send(TYPES[path.split('.').pop()] ?? 'application/octet-stream', readFileSync(kept));
});
await new Promise((done) => site.listen(0, done));
const browser = await playwright.chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
  args: [
    '--use-gl=angle',
    '--use-angle=swiftshader',
    '--enable-unsafe-swiftshader',
    '--enable-precise-memory-info',
    '--js-flags=--expose-gc',
  ],
});
const problems = [];
const ways = ['rust'];
const state = (tab) => tab.evaluate(() => (window.on ? JSON.parse(window.on.state()) : { phase: 'none' }));

async function open(way, map) {
  const tab = await browser.newPage({ viewport: { width: 640, height: 400 } });
  const say = (text) => (problems.push(`${way} ${map}: ${text}`), console.log(`  ! ${way}: ${text.slice(0, 700)}`));
  tab.on('pageerror', (error) => say(String(error.stack ?? error)));
  tab.on('console', (line) => {
    if (['error', 'warning'].includes(line.type()) && !/ReadPixels|404|AudioContext|Software WebGL/.test(line.text()))
      say(line.text());
  });
  tab.on(
    'response',
    (r) => r.status() >= 400 && !/favicon/.test(r.url()) && say(`${r.status()} ${new URL(r.url()).pathname}`),
  );
  const began = Date.now();
  await tab.goto(`http://localhost:${site.address().port}/${way}?game=${args.game}&map=${map}`);
  for (;;) {
    await tab.waitForTimeout(200);
    const now = await state(tab);
    if (now.phase === 'running') break;
    if (now.error || Date.now() - began > 90_000)
      throw new Error(`${way} ${map}: ${now.phase} ${now.error} ${now.loaded}`);
  }
  tab.loadMs = Date.now() - began;
  return tab;
}

const far = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
/** Places in the open: where point entities are, far from one another, each looking at the nearest model. */
function places(all, count) {
  const open = all.filter(
    ([type, , model]) =>
      !model &&
      /^(info_|ambient|npc_|path_|point_|env_s|light_d|func_node)/.test(type) &&
      !/player_start|landmark/.test(type),
  );
  const models = all.filter(([, , model]) => /\.mdl$/.test(model));
  const first = all.find(([type]) => type === 'info_player_start')?.[3] ?? [0, 0, 0];
  const picked = [];
  const near = open.map((e) => e[3]).filter((at) => models.some((m) => far(m[3], at) < 700));
  while (picked.length < count && near.length) {
    const score = (at) => Math.min(far(at, first), ...picked.map((p) => far(p, at)));
    near.sort((a, b) => score(b) - score(a));
    picked.push(near.shift());
  }
  return picked.map((at) => {
    const to =
      models
        .map((m) => m[3])
        .filter((m) => far(m, at) > 40)
        .sort((a, b) => far(a, at) - far(b, at))[0] ?? first;
    const d = to.map((v, i) => v - at[i] + (i === 2 ? 20 : 0));
    return {
      at,
      pitch: (-Math.atan2(d[2], Math.hypot(d[0], d[1])) * 180) / Math.PI,
      yaw: (Math.atan2(d[1], d[0]) * 180) / Math.PI,
    };
  });
}

for (const map of args.map ? args.map.split(',') : MAPS[args.game]) {
  console.log(map);
  let spots = null;
  for (const way of ways) {
    let tab;
    try {
      tab = await open(way, map);
      const run = (line) => tab.evaluate((l) => window.on.run(l), line);
      await tab.waitForTimeout(Number(args.wait));
      await tab.screenshot({ path: join(out, `${map}-start-${way}.png`) });
      spots ??= places(JSON.parse(await tab.evaluate(() => window.on.entities())), Number(args.spots));
      for (const line of ['sv_cheats 1', 'god', 'notarget', 'noclip']) await run(line);
      for (const [i, spot] of spots.entries()) {
        await run(`setpos ${spot.at[0].toFixed(1)} ${spot.at[1].toFixed(1)} ${(spot.at[2] - 64).toFixed(1)}`);
        await run(`setang ${Math.max(-80, Math.min(80, spot.pitch)).toFixed(1)} ${spot.yaw.toFixed(1)}`);
        await tab.waitForTimeout(1200);
        await tab.screenshot({ path: join(out, `${map}-${i}-${way}.png`) });
      }
      const now = await state(tab);
      const line = {
        load: tab.loadMs,
        tick: now.tick,
        draws: now.draws,
        triangles: now.triangles,
        entities: now.entities,
        phases: Object.fromEntries(Object.entries(now.phases ?? {}).map(([k, v]) => [k, +v.toFixed(2)])),
      };
      if (args.time) {
        line.tickMs = await tab.evaluate(() => {
          window.on.pause(true);
          const times = [];
          for (let i = 0; i < 5; i++) {
            const t = performance.now();
            window.on.ticks(200);
            times.push((performance.now() - t) / 200);
          }
          return +times.sort((a, b) => a - b)[2].toFixed(4);
        });
        line.memoryMb = await tab.evaluate(() => {
          globalThis.gc?.();
          return Math.round(performance.memory.usedJSHeapSize / 1e6);
        });
        line.wasmMb = await tab
          .evaluate(async () => Math.round(((await window.on.default?.())?.memory?.buffer.byteLength ?? 0) / 1e6))
          .catch(() => 0);
      }
      console.log(' ', way, JSON.stringify(line));
      if (now.map !== map) console.log('  now in', now.map);
    } catch (error) {
      console.log('  FAIL', String(error).slice(0, 600));
      problems.push(String(error));
    }
    await tab?.close();
  }
}
await browser.close();
site.close();
console.log(problems.length ? `${problems.length} problems` : 'no problem');
process.exit(0);
