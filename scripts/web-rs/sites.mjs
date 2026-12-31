#!/usr/bin/env node
/**
 * Builds the script of each brand site in Rust (web-rs/sites/, docs/web-rs.md): one WebAssembly file and its loader
 * for each, named by their content, and `sites.json`, which names them for `rmh-web`. Only the site's own pages load
 * them.
 *
 *   pnpm web-rs:sites [<site>…]           # web-rs/client/sites
 *   pnpm web-rs:sites --quick [<site>…]   # to look at a page: not made small
 *   … --out <folder>
 */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { brotliCompressSync, constants } from 'node:zlib';

const ROOT = join(import.meta.dirname, '../..');
const WORKSPACE = join(ROOT, 'web-rs');
const TARGET = 'wasm32-unknown-unknown';
/** A site's script and its WebAssembly, compressed. */
/** As a game's: the restaurant's one script carries the motion of ten pages. */
const MOST_KB = 200;
const FEATURES = ['bulk-memory', 'multivalue', 'mutable-globals', 'nontrapping-float-to-int', 'reference-types', 'sign-ext'];

const args = process.argv.slice(2);
const outAt = args.indexOf('--out');
const out = resolve(outAt < 0 ? join(WORKSPACE, 'client/sites') : args.splice(outAt, 2)[1]);
const QUICK = args.includes('--quick');
const STRICT = Boolean(process.env.CI || process.env.WEB_RS_STRICT);
if (QUICK && STRICT) throw new Error('--quick is not for what ships');
const PROFILE = QUICK ? 'browser-quick' : 'browser';
const all = readdirSync(join(WORKSPACE, 'sites')).filter((id) =>
  ['src/browser.rs', 'src/browser/mod.rs'].some((file) => existsSync(join(WORKSPACE, 'sites', id, file))),
);
const wanted = args.filter((arg) => !arg.startsWith('--'));
const unknown = wanted.filter((id) => !all.includes(id));
if (unknown.length) throw new Error(`no such site: ${unknown.join(', ')}`);
const ids = wanted.length ? wanted : all;

/** A folder of its own, as the games have: the site's part is built with other flags. */
const built = join(process.env.CARGO_TARGET_DIR ?? join(WORKSPACE, 'target'), 'sites');
const env = { ...process.env, CARGO_TARGET_DIR: built };
const run = (command, with_) => execFileSync(command, with_, { cwd: WORKSPACE, env, stdio: ['ignore', 'inherit', 'inherit'] });

mkdirSync(out, { recursive: true });
const list = join(out, 'sites.json');
const entries = existsSync(list) ? JSON.parse(readFileSync(list, 'utf8')) : {};
const work = mkdtempSync(join(tmpdir(), 'web-rs-sites-'));
try {
  for (const id of ids) {
    const stem = `brand_${id}`;
    run('cargo', ['rustc', '--locked', '--lib', '--crate-type', 'cdylib', '--profile', PROFILE, '--target', TARGET,
      '-p', `brand-${id}`, '--no-default-features', '--features', 'browser']);
    const folder = join(work, id);
    const wasm = join(built, TARGET, PROFILE, `${stem}.wasm`);
    run('wasm-bindgen', ['--target', 'web', '--no-typescript', '--out-dir', folder, '--out-name', stem, wasm]);
    let bytes = readFileSync(join(folder, `${stem}_bg.wasm`));
    if (!QUICK) {
      try {
        const small = join(folder, 'small.wasm');
        run('wasm-opt', ['-Oz', ...FEATURES.map((f) => `--enable-${f}`), join(folder, `${stem}_bg.wasm`), '-o', small]);
        bytes = readFileSync(small);
      } catch (error) {
        if (error.code !== 'ENOENT' || STRICT) throw error;
        console.warn('[sites] no wasm-opt here: the file is larger than the one that ships');
      }
    }
    let total = 0;
    const write = (extension, content) => {
      const hash = createHash('sha256').update(content).digest('base64url').slice(0, 10);
      const name = `${id}-${hash}.${extension}`;
      const small = brotliCompressSync(content, { params: { [constants.BROTLI_PARAM_QUALITY]: QUICK ? 1 : 11 } });
      total += small.length / 1024;
      writeFileSync(join(out, name), content);
      writeFileSync(join(out, `${name}.br`), small);
      return name;
    };
    const wasmName = write('wasm', bytes);
    const glue = readFileSync(join(folder, `${stem}.js`), 'utf8')
      .replaceAll(`${stem}_bg.wasm`, wasmName)
      .replace(/^\s*(?:\/\/.*|\/\*\*[\s\S]*?\*\/)\n/gm, '');
    const jsName = write('js', Buffer.from(`${glue}\nawait __wbg_init();\n`));
    for (const old of Object.values(entries[id] ?? {}))
      if (![wasmName, jsName].includes(old)) for (const end of ['', '.br']) rmSync(join(out, old + end), { force: true });
    entries[id] = { js: jsName, wasm: wasmName };
    console.log(`[sites] ${id}: ${(bytes.length / 1024).toFixed(0)} KB, ${total.toFixed(1)} KB compressed with its script`);
    if (!QUICK && total > MOST_KB) throw new Error(`${id} is ${total.toFixed(0)} KB compressed, over ${MOST_KB} KB`);
  }
  for (const id of Object.keys(entries)) if (!all.includes(id)) delete entries[id];
  writeFileSync(list, JSON.stringify(entries));
} finally {
  rmSync(work, { recursive: true, force: true });
}
