#!/usr/bin/env node
/**
 * Builds what the browser runs from the Rust pages (web-rs/crates/client): one JavaScript file, one WebAssembly file,
 * the WebAssembly fetched only when it is wanted (`ui/src/browser/lazy.rs`), their brotli
 * forms, and `entry.json`, which names them for the server.
 *
 *   pnpm web-rs:client [<output folder>]        # web-rs/client
 *   pnpm web-rs:client --quick [<folder>]       # to look at a page: the same files, not made small
 *
 * Needs the wasm32-unknown-unknown target, `wasm-bindgen` at the version web-rs/Cargo.lock has, and `wasm-opt`
 * (binaryen). Without wasm-opt the file is a fifth larger, so only a local build goes on.
 */
import { execFile, execFileSync } from 'node:child_process';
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
import { availableParallelism, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';
import { brotliCompress, brotliCompressSync, constants } from 'node:zlib';

const execFileAsync = promisify(execFile);
const brotliAsync = promisify(brotliCompress);
const CONCURRENCY = Math.max(1, availableParallelism());
async function mapPool(items, limit, fn) {
  const results = new Array(items.length);
  let next = 0;
  await Promise.all(
    Array.from({ length: Math.min(limit, items.length) }, async () => {
      while (next < items.length) {
        const i = next++;
        results[i] = await fn(items[i], i);
      }
    }),
  );
  return results;
}

const ROOT = join(import.meta.dirname, '../..');
const WORKSPACE = join(ROOT, 'web-rs');
const TARGET = 'wasm32-unknown-unknown';
/** Every page with script loads the main file and the script. React's own core, which this stands in for, is about 300 KB. */
const MOST_KB = 240;
/** The browser's classes a page's realm makes for it. */
const MAKERS = [
  'WebSocket',
  'EventSource',
  'MutationObserver',
  'IntersectionObserver',
  'ResizeObserver',
  'PerformanceObserver',
];
/** Where Cargo builds. */
const BUILT = process.env.CARGO_TARGET_DIR ?? join(WORKSPACE, 'target');
/** Most of a build is spent making the files small, which nobody who tries a change needs. Never what ships. */
const QUICK = process.argv.includes('--quick');
if (QUICK && (process.env.CI || process.env.WEB_RS_STRICT)) throw new Error('--quick is not for what ships');
const PROFILE = QUICK ? 'browser-quick' : 'browser';
const out = resolve(process.argv.slice(2).find((arg) => !arg.startsWith('--')) ?? join(WORKSPACE, 'client'));
const run = (command, args) => execFileSync(command, args, { cwd: WORKSPACE, stdio: ['ignore', 'inherit', 'inherit'] });

/** Starts each island on the page, outermost first (Leptos' own `island_script.js`, without its router). */
const START = `
return async () => {
  await __wbg_init({ module_or_path: await compiled(WASM) });
  if (realm.state !== 'on') return;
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
};
`;

/** The compiled files, which every page of this document starts from. One that did not come is asked for again. */
const COMPILED = `
const files = new Map();
const compiled = (name) => {
  if (!files.has(name)) {
    const file = WebAssembly.compileStreaming(fetch(new URL(name, import.meta.url)));
    file.catch(() => files.delete(name));
    files.set(name, file);
  }
  return files.get(name);
};
`;

/**
 * Makes the glue wasm-bindgen wrote the code of one page of many (crates/client/pages.js): a function that can be called
 * for each, with what it does to the window going through that page's `realm`. Every rule must find what it is for, so
 * a wasm-bindgen that writes something else fails here.
 */
function perPage(glue) {
  const rules = [
    [/^export (?=function|class)/gm, ''],
    [/^export \{.*\};?$/m, ''],
    [/const src = fetch\(new URL\(("[^"]+"), import\.meta\.url\)\);/g, 'const src = compiled($1);'],
    [
      /return async \(imports\) => \(WebAssembly\.instantiateStreaming\(src, imports\)\);/g,
      'return async (imports) => ({ instance: await WebAssembly.instantiate(await src, imports) });',
    ],
    [/\b(arg\d)\.addEventListener\(/g, 'realm.listen($1, '],
    [/\b(arg\d)\.removeEventListener\(/g, 'realm.unlisten($1, '],
    [/\b(arg\d)\.setInterval\(/g, 'realm.every($1, '],
    [/\b(arg\d)\.setTimeout\(/g, 'realm.later($1, '],
    [/\b(arg\d)\.(on[a-z]+) = (arg\d);/g, "realm.tie($1, '$2', $3);"],
    [/\b(arg\d)\.clearInterval\((arg\d)\);/g, '$1.clearInterval($2); realm.stopEvery($2);'],
    [/\b(arg\d)\.pushState\(/g, 'moves.push($1, '],
    [/\b(arg\d)\.replaceState\(/g, 'moves.replace($1, '],
    [/\b(arg\d)\.assign\((getStringFromWasm0\([^)]*\))\);/g, 'moves.assign($1, $2);'],
    // The two kinds of closure: nothing calls into a page that is not on.
    [/(const real = \(\.\.\.args\) => \{\n)/g, '$1        if (!realm.runs(real, args)) return;\n'],
  ];
  for (const [what, by] of rules) {
    const now = glue.replace(what, by);
    if (now === glue) throw new Error(`wasm-bindgen's glue has no ${what}`);
    glue = now;
  }
  return glue;
}

// The splitter moves functions between files, and needs to know every place that names one.
process.env.RUSTFLAGS = `${process.env.RUSTFLAGS ?? ''} --cfg erase_components -Clink-args=--emit-relocs`.trim();
run('cargo', ['build', '--locked', '--profile', PROFILE, '--target', TARGET, '-p', 'site-client']);
const work = mkdtempSync(join(tmpdir(), 'web-rs-client-'));
try {
  const built = join(BUILT, TARGET, PROFILE, 'site_client.wasm');
  // Code that several parts share goes in the main file when it is small: a file of its own for each combination of
  // parts was 700 files. What the splitter makes of a cost jumps: the same parts gave 174 KB at one and 187 KB at the
  // next. So each of these is tried, and the smallest main file is kept, a file more counting as 1 KB.
  // The chance is one part's to be loaded, so it falls as there are more: at 0.03, for eighty of them, a hundred and ten
  // had put 30 KB more in the main file.
  const costs = [
    [16384, 0.01],
    [8192, 0.01],
    [4096, 0.01],
    [8192, 0.005],
    [4096, 0.005],
    [4096, 0.002],
    [2048, 0.002],
    [2048, 0.001],
    [1024, 0.001],
  ];
  const tried = await mapPool(QUICK ? costs.slice(0, 1) : costs, CONCURRENCY, async ([request, chance]) => {
    const folder = join(work, `cut-${request}-${chance}`);
    const cost = ['--cost-model', 'binary', '--request-cost', `${request}`, '--load-probability', `${chance}`];
    // It only warns of a part that nothing asks for, and puts all of it in the main file.
    let words = '';
    try {
      const { stdout, stderr } = await execFileAsync('wasm-split-cli', [...cost, '--out-name', 'site', built, folder], {
        cwd: WORKSPACE,
        encoding: 'utf8',
        maxBuffer: 16 * 1024 * 1024,
      });
      words = stdout + stderr;
    } catch (error) {
      throw new Error(`wasm-split-cli failed: ${(error.stdout ?? '') + (error.stderr ?? error.message)}`, { cause: error });
    }
    const unasked = /No corresponding imports for split export\(s\) (.*)/.exec(words)?.[1];
    if (unasked) throw new Error(`nothing calls this part of browser/lazy.rs, so every page would load it: ${unasked}`);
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
  const features = [
    'bulk-memory',
    'multivalue',
    'mutable-globals',
    'nontrapping-float-to-int',
    'reference-types',
    'sign-ext',
  ];
  /** The bytes of a WebAssembly file, as small as they get. */
  const smallest = async (file) => {
    const [from, to] = [join(work, file), join(work, `small-${file}`)];
    if (QUICK) return readFileSync(from);
    try {
      await execFileAsync('wasm-opt', ['-Oz', ...features.map((f) => `--enable-${f}`), from, '-o', to], {
        cwd: WORKSPACE,
      });
      return readFileSync(to);
    } catch (error) {
      if (error.code !== 'ENOENT' || process.env.CI || process.env.WEB_RS_STRICT) throw error;
      console.warn('[web-rs] no wasm-opt here: the file is larger than the one that ships');
      return readFileSync(from);
    }
  };

  // `games/` is games.mjs's.
  mkdirSync(out, { recursive: true });
  for (const file of readdirSync(out)) if (file !== 'games') rmSync(join(out, file), { recursive: true });
  let total = 0;
  const write = (extension, content, stem = 'site') => {
    const hash = createHash('sha256').update(content).digest('base64url').slice(0, 10);
    const name = `${stem}-${hash}.${extension}`;
    const small = brotliCompressSync(content, { params: { [constants.BROTLI_PARAM_QUALITY]: QUICK ? 1 : 11 } });
    if (stem === 'site') total += small.length / 1024;
    writeFileSync(join(out, name), content);
    writeFileSync(join(out, `${name}.br`), small);
    console.log(
      `[web-rs] ${name}: ${(content.length / 1024).toFixed(0)} KB, ${(small.length / 1024).toFixed(0)} KB compressed`,
    );
    return name;
  };
  const writeWasm = async (file, stem) => {
    const content = await smallest(file);
    const hash = createHash('sha256').update(content).digest('base64url').slice(0, 10);
    const name = `${stem}-${hash}.wasm`;
    const small = await brotliAsync(content, { params: { [constants.BROTLI_PARAM_QUALITY]: QUICK ? 1 : 11 } });
    writeFileSync(join(out, name), content);
    writeFileSync(join(out, `${name}.br`), small);
    console.log(
      `[web-rs] ${name}: ${(content.length / 1024).toFixed(0)} KB, ${(small.length / 1024).toFixed(0)} KB compressed`,
    );
    return { file, name, compressedKb: small.length / 1024 };
  };
  const wasmTasks = [
    { file: 'site_bg.wasm', stem: 'site' },
    ...cut.map((file) => ({ file, stem: file.replace(/^split_|\.wasm$/g, '') })),
  ];
  const wasmDone = await mapPool(wasmTasks, CONCURRENCY, ({ file, stem }) => writeWasm(file, stem));
  const wasmName = wasmDone[0].name;
  total += wasmDone[0].compressedKb;
  // The splitter's loaders are a module of their own, which the glue imports and which imports the glue. They go in the
  // glue's file, as the object the import would have been.
  let loaders = readFileSync(join(work, '__wasm_split.js'), 'utf8').replace(/^import .*$/m, '');
  for (const { file, name } of wasmDone.slice(1)) {
    loaders = loaders.replaceAll(`"./${file}"`, JSON.stringify(`./${name}`));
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
  const pages = readFileSync(join(WORKSPACE, 'crates/client/pages.js'), 'utf8').replace(/^export /gm, '');
  const page = `const makePage = (realm, moves) => {\nconst { ${MAKERS.join(', ')} } = realm.makers();\n${perPage(glue)}${start}};`;
  // The ways in without WebAssembly, as it is written (crates/client/door.js).
  const door = write('js', readFileSync(join(WORKSPACE, 'crates/client/door.js')), 'door-plain');
  const named = `const DOOR = ${JSON.stringify(`./${door}`)};`;
  // Strip comment-only lines, JSDoc blocks, and blank lines (matching games.mjs) after perPage() rules run.
  const stripJs = (code) =>
    code.replace(/^\s*(?:\/\/.*|\/\*\*[\s\S]*?\*\/)\n/gm, '').replace(/^\s*\n/gm, '');
  const js = write(
    'js',
    Buffer.from(
      stripJs([COMPILED, named, pages, page, 'await startPages(makePage);\n'].join('\n')),
    ),
  );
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
  if (!QUICK && total > MOST_KB)
    throw new Error(`the browser's part is ${total.toFixed(0)} KB compressed, over ${MOST_KB} KB`);
  writeFileSync(join(out, 'entry.json'), JSON.stringify({ js, wasm: wasmName, parts, needs, door }));
} finally {
  rmSync(work, { recursive: true, force: true });
}
