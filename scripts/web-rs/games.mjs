#!/usr/bin/env node
/**
 * Builds the games in Rust (web-rs/games, docs/rust-games.md) for the browser: one WebAssembly file and its script for
 * each, named by their content, and `games.json`, which names them for `rmh-web`. Only the game's own page loads them.
 *
 *   pnpm web-rs:games [<id>…]            # web-rs/client/games
 *   pnpm web-rs:games --quick [<id>…]    # to look at a page: not made small
 *   … --out <folder>
 *
 * A game that is not named keeps the files it has. Needs what client.mjs needs. A game may say in its page.json what it
 * may weigh (`most`, KB compressed); 200 is the limit otherwise.
 *
 * BALATRO_MP_TEST=1 with --quick gives /balatro the multiplayer browser tests' way in (the crate's `mp-test` feature,
 * docs/rust-games.md). It is refused for anything that may ship.
 */
import { execFile, execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';
import { brotliCompress, constants } from 'node:zlib';

const execFileAsync = promisify(execFile);
const brotliAsync = promisify(brotliCompress);
const CONCURRENCY = Math.max(1, availableParallelism());

const ROOT = join(import.meta.dirname, '../..');
const WORKSPACE = join(ROOT, 'web-rs');
const TARGET = 'wasm32-unknown-unknown';
const MOST_KB = 200;
const FEATURES = [
  'bulk-memory',
  'multivalue',
  'mutable-globals',
  'nontrapping-float-to-int',
  'reference-types',
  'sign-ext',
  'simd',
];

/** A game that does not start says so at once: the server wrote the words. One that stops later does it itself. */
const START = `await __wbg_init().catch((error) => {
  const broken = document.getElementById('play-broken');
  document.getElementById('play-wait')?.replaceWith(...broken.content.cloneNode(true).childNodes);
  throw error;
});
`;

const args = process.argv.slice(2);
const outAt = args.indexOf('--out');
const out = resolve(outAt < 0 ? join(WORKSPACE, 'client/games') : args.splice(outAt, 2)[1]);
const shardAt = args.indexOf('--shard');
const shardSpec = shardAt < 0 ? null : args.splice(shardAt, 2)[1];
const QUICK = args.includes('--quick');
const STRICT = Boolean(process.env.CI || process.env.WEB_RS_STRICT);
if (QUICK && STRICT) throw new Error('--quick is not for what ships');
const MP_TEST = process.env.BALATRO_MP_TEST === '1';
if (MP_TEST && (STRICT || !QUICK)) throw new Error('BALATRO_MP_TEST is for --quick builds only, never what ships');
const PROFILE = QUICK ? 'browser-quick' : 'browser-games';
const all = readdirSync(join(WORKSPACE, 'games'))
  .filter((id) => existsSync(join(WORKSPACE, 'games', id, 'page.json')))
  .sort();
const wanted = args.filter((arg) => !arg.startsWith('--'));
const unknown = wanted.filter((id) => !all.includes(id));
if (unknown.length) throw new Error(`no such game: ${unknown.join(', ')}`);
/** `unfinished` in its page.json: built when it is named, to look at. What ships leaves it out, and React answers. */
const unfinished = (id) =>
  JSON.parse(readFileSync(join(WORKSPACE, 'games', id, 'page.json'), 'utf8')).unfinished === true;
if (STRICT && wanted.some(unfinished)) throw new Error('an unfinished game does not ship');
/** Every address of it waits, so React has it (scripts/web-rs/play.ts): it is built only when it is named. */
const waits = (id) => {
  const { pages } = JSON.parse(readFileSync(join(WORKSPACE, 'games', id, 'page.json'), 'utf8'));
  return Boolean(pages?.length) && pages.every((page) => page.waits);
};
const over = [];
let ids = wanted.length ? wanted : all.filter((id) => !waits(id) && !unfinished(id));
if (shardSpec) {
  const m = /^(\d+)\/(\d+)$/.exec(shardSpec);
  if (!m) throw new Error(`bad --shard ${shardSpec} (expected k/n)`);
  const [k, n] = [Number(m[1]), Number(m[2])];
  if (k < 1 || k > n) throw new Error(`bad --shard ${shardSpec}`);
  const budget = (id) =>
    JSON.parse(readFileSync(join(WORKSPACE, 'games', id, 'page.json'), 'utf8')).most ?? MOST_KB;
  // Sort heaviest first (tie-breaking alphabetically) so large games spread evenly across shards.
  ids = [...ids].sort((a, b) => budget(b) - budget(a) || a.localeCompare(b));
  ids = ids.filter((_, i) => i % n === k - 1);
}

/** A folder of its own: the site's part is built with other flags, and one build would undo the other's. */
const built = join(process.env.CARGO_TARGET_DIR ?? join(WORKSPACE, 'target'), 'games');
const env = { ...process.env, CARGO_TARGET_DIR: built };
const run = (command, with_) =>
  execFileSync(command, with_, { cwd: WORKSPACE, env, stdio: ['ignore', 'inherit', 'inherit'] });
run('cargo', [
  'build',
  '--locked',
  '--lib',
  '--profile',
  PROFILE,
  '--target',
  TARGET,
  ...ids.flatMap((id) => ['-p', id]),
  ...(MP_TEST && ids.includes('balatro') ? ['--features', 'balatro/mp-test'] : []),
]);

mkdirSync(out, { recursive: true });
const list = join(out, 'games.json');
const entries = existsSync(list) ? JSON.parse(readFileSync(list, 'utf8')) : {};
const work = mkdtempSync(join(tmpdir(), 'web-rs-games-'));
try {
  let next = 0;
  await Promise.all(
    Array.from({ length: Math.min(CONCURRENCY, ids.length) }, async () => {
      while (next < ids.length) {
        const id = ids[next++];
        const stem = id.replaceAll('-', '_');
        const folder = join(work, id);
        const wasm = join(built, TARGET, PROFILE, `${stem}.wasm`);
        await execFileAsync(
          'wasm-bindgen',
          ['--target', 'web', '--no-typescript', '--out-dir', folder, '--out-name', stem, wasm],
          { cwd: WORKSPACE, env },
        );
        if (existsSync(join(folder, 'snippets'))) throw new Error(`${id}: a crate brings its own JavaScript`);
        let bytes = readFileSync(join(folder, `${stem}_bg.wasm`));
        if (!QUICK) {
          try {
            const small = join(folder, 'small.wasm');
            await execFileAsync(
              'wasm-opt',
              ['-Oz', ...FEATURES.map((f) => `--enable-${f}`), join(folder, `${stem}_bg.wasm`), '-o', small],
              { cwd: WORKSPACE, env },
            );
            bytes = readFileSync(small);
          } catch (error) {
            if (error.code !== 'ENOENT' || STRICT) throw error;
            console.warn('[games] no wasm-opt here: the file is larger than the one that ships');
          }
        }
        let total = 0;
        const write = async (extension, content) => {
          const hash = createHash('sha256').update(content).digest('base64url').slice(0, 10);
          const name = `${id}-${hash}.${extension}`;
          const small = await brotliAsync(content, { params: { [constants.BROTLI_PARAM_QUALITY]: QUICK ? 1 : 11 } });
          total += small.length / 1024;
          writeFileSync(join(out, name), content);
          writeFileSync(join(out, `${name}.br`), small);
          return name;
        };
        const wasmName = await write('wasm', bytes);
        const glue = readFileSync(join(folder, `${stem}.js`), 'utf8')
          .replaceAll(`${stem}_bg.wasm`, wasmName)
          .replace(/^\s*(?:\/\/.*|\/\*\*[\s\S]*?\*\/)\n/gm, '');
        const jsName = await write('js', Buffer.from(`${glue}\n${START}`));
        for (const old of Object.values(entries[id] ?? {}))
          if (![wasmName, jsName].includes(old))
            for (const end of ['', '.br']) rmSync(join(out, old + end), { force: true });
        entries[id] = { js: jsName, wasm: wasmName };
        const { most = MOST_KB } = JSON.parse(readFileSync(join(WORKSPACE, 'games', id, 'page.json'), 'utf8'));
        console.log(
          `[games] ${id}: ${(bytes.length / 1024).toFixed(0)} KB, ${total.toFixed(1)} KB compressed with its script`,
        );
        if (!QUICK && total > most) over.push(`${id} is ${total.toFixed(0)} KB compressed, over ${most} KB`);
      }
    }),
  );
  for (const id of Object.keys(entries)) if (!all.includes(id)) delete entries[id];
  writeFileSync(list, JSON.stringify(entries));
  // All of them at once: a build takes minutes.
  if (over.length) throw new Error(over.join('\n'));
} finally {
  rmSync(work, { recursive: true, force: true });
}
