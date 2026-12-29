#!/usr/bin/env node
/**
 * Builds what the browser runs from the Rust pages (web-rs/crates/client): one JavaScript file, one WebAssembly file,
 * the WebAssembly fetched only when it is wanted (`ui/src/browser/lazy.rs`), their brotli
 * forms, and `entry.json`, which names them for the server.
 *
 *   pnpm web-rs:client [<output folder>]        # web-rs/client
 *
 * Needs the wasm32-unknown-unknown target, `wasm-bindgen` at the version web-rs/Cargo.lock has, and `wasm-opt`
 * (binaryen). Without wasm-opt the file is a fifth larger, so only a local build goes on.
 */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { brotliCompressSync, constants } from 'node:zlib';

const ROOT = join(import.meta.dirname, '../..');
const WORKSPACE = join(ROOT, 'web-rs');
const TARGET = 'wasm32-unknown-unknown';
/** Every page with script loads the main file and the script. React's own core, which this stands in for, is about 300 KB. */
const MOST_KB = 240;
/** Where Cargo builds. */
const BUILT = process.env.CARGO_TARGET_DIR ?? join(WORKSPACE, 'target');
const out = resolve(process.argv[2] ?? join(WORKSPACE, 'client'));
const run = (command, args) => execFileSync(command, args, { cwd: WORKSPACE, stdio: ['ignore', 'inherit', 'inherit'] });

/** Starts each island on the page, outermost first (Leptos' own `island_script.js`, without its router). */
const START = `
await __wbg_init({ module_or_path: new URL(WASM, import.meta.url) });
start();
const islands = { ISLANDS };
const above = [];
const visit = (node) => {
  if (node.localName === 'leptos-island') {
    above.at(-1)?.();
    islands[node.dataset.component]?.(node);
  }
  const children = node.localName === 'leptos-children';
  if (children) above.push(node.$$on_hydrate);
  for (const child of node.children) visit(child);
  if (children) above.pop();
};
visit(document.body);
attach();
`;

// The splitter moves functions between files, and needs to know every place that names one.
process.env.RUSTFLAGS = `${process.env.RUSTFLAGS ?? ''} -Clink-args=--emit-relocs`.trim();
run('cargo', ['build', '--locked', '--profile', 'browser', '--target', TARGET, '-p', 'site-client']);
const work = mkdtempSync(join(tmpdir(), 'web-rs-client-'));
try {
  const built = join(BUILT, TARGET, 'browser/site_client.wasm');
  // Code that several parts share goes in the main file when it is small: a file of its own for each combination of
  // parts was 700 files. What the splitter makes of a cost jumps: the same parts gave 174 KB at one and 187 KB at the
  // next. So each of these is tried, and the smallest main file is kept, a file more counting as 1 KB.
  const tried = [
    [16384, 0.03],
    [12288, 0.05],
    [8192, 0.03],
    [4096, 0.05],
  ].map(([request, chance]) => {
    const folder = join(work, `cut-${request}`);
    const cost = ['--cost-model', 'binary', '--request-cost', `${request}`, '--load-probability', `${chance}`];
    run('wasm-split-cli', [...cost, '--out-name', 'site', built, folder]);
    const size = statSync(join(folder, 'site.wasm')).size + 1024 * readdirSync(folder).length;
    return { folder, size };
  });
  const best = tried.reduce((one, other) => (other.size < one.size ? other : one));
  for (const file of readdirSync(best.folder)) renameSync(join(best.folder, file), join(work, file));
  for (const { folder } of tried) rmSync(folder, { recursive: true });
  const cut = readdirSync(work).filter((file) => file.endsWith('.wasm') && file !== 'site.wasm');
  const main = join(work, 'site.wasm');
  // The parts share the main file's table of functions, which wasm-bindgen drops unless told.
  const how = ['--target', 'web', '--no-typescript', '--keep-lld-exports'];
  run('wasm-bindgen', [...how, '--out-dir', work, '--out-name', 'site', main]);
  /** The bytes of a WebAssembly file, as small as they get. */
  const smallest = (file) => {
    const [from, to] = [join(work, file), join(work, `small-${file}`)];
    const features = [
      'bulk-memory',
      'multivalue',
      'mutable-globals',
      'nontrapping-float-to-int',
      'reference-types',
      'sign-ext',
    ];
    try {
      run('wasm-opt', ['-Oz', ...features.map((f) => `--enable-${f}`), from, '-o', to]);
      return readFileSync(to);
    } catch (error) {
      if (error.code !== 'ENOENT' || process.env.CI || process.env.WEB_RS_STRICT) throw error;
      console.warn('[web-rs] no wasm-opt here: the file is larger than the one that ships');
      return readFileSync(from);
    }
  };

  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  let total = 0;
  const write = (extension, content, stem = 'site') => {
    const hash = createHash('sha256').update(content).digest('base64url').slice(0, 10);
    const name = `${stem}-${hash}.${extension}`;
    const small = brotliCompressSync(content, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } });
    if (stem === 'site') total += small.length / 1024;
    writeFileSync(join(out, name), content);
    writeFileSync(join(out, `${name}.br`), small);
    console.log(
      `[web-rs] ${name}: ${(content.length / 1024).toFixed(0)} KB, ${(small.length / 1024).toFixed(0)} KB compressed`,
    );
    return name;
  };
  const wasmName = write('wasm', smallest('site_bg.wasm'));
  // The splitter's loaders are a module of their own, which the glue imports and which imports the glue. They go in the
  // glue's file, as the object the import would have been.
  let loaders = readFileSync(join(work, '__wasm_split.js'), 'utf8').replace(/^import .*$/m, '');
  for (const file of cut) {
    const stem = file.replace(/^split_|\.wasm$/g, '');
    loaders = loaders.replaceAll(`"./${file}"`, JSON.stringify(`./${write('wasm', smallest(file), stem)}`));
  }
  const load = [...loaders.matchAll(/^export const (\w+)/gm)].map(([, name]) => name);
  loaders = loaders.replace(/^export const /gm, 'const ');
  const imported = /^import \* as (\w+) from ".\/__wasm_split.js"$/gm;
  let first;
  const glue = readFileSync(join(work, 'site.js'), 'utf8').replace(imported, (_, name) => {
    if (first) return `const ${name} = ${first};`;
    first = name;
    return `const ${name} = (() => {\n${loaders}\nreturn { ${load.join(', ')} };\n})();`;
  });
  if (cut.length && !first) throw new Error('wasm-bindgen no longer imports the loaders as it did');
  const islands = [...glue.matchAll(/^export function (\w+_\d+)\(el\)/gm)].map(([, name]) => name);
  if (!islands.length) throw new Error('wasm-bindgen exported no island');
  const start = START.replace('WASM', JSON.stringify(wasmName)).replace('ISLANDS', islands.join(', '));
  const js = write('js', Buffer.from(glue + start));
  // `const NAME = …makeLoad(() => { … new URL("./FILE" … }, [NAMES]…`: a part's own file, and those it shares.
  const loader = /^const (\w+) = (?:wrapAsyncCb\()?makeLoad\([\s\S]*?new URL\("\.\/([^"]+)"[\s\S]*?^, \[(.*)\]\)/gm;
  const files = new Map();
  const needs = {};
  for (const [, name, file, shared] of loaders.matchAll(loader)) {
    files.set(name, [file, ...shared.split(/,\s*/).flatMap((other) => files.get(other) ?? [])]);
    const part = /^__wasm_split_load_(\w+)$/.exec(name)?.[1];
    if (part) needs[part] = files.get(name);
  }
  if (files.size !== cut.length) throw new Error('wasm-split-cli no longer writes its loaders as it did');
  const parts = readdirSync(out).filter((file) => file.endsWith('.wasm') && file !== wasmName);
  if (total > MOST_KB) throw new Error(`the browser's part is ${total.toFixed(0)} KB compressed, over ${MOST_KB} KB`);
  writeFileSync(join(out, 'entry.json'), JSON.stringify({ js, wasm: wasmName, parts, needs }));
} finally {
  rmSync(work, { recursive: true, force: true });
}
