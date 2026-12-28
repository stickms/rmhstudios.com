#!/usr/bin/env node
/**
 * Builds what the browser runs from the Rust pages (web-rs/crates/client): one JavaScript file and one WebAssembly file
 * with a hash of their content in the name, their brotli forms, and `entry.json`, which names them for the server.
 *
 *   pnpm web-rs:client [<output folder>]        # web-rs/client
 *
 * Needs the wasm32-unknown-unknown target, `wasm-bindgen` at the version web-rs/Cargo.lock has, and `wasm-opt`
 * (binaryen). Without wasm-opt the file is a fifth larger, so only a local build goes on.
 */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { brotliCompressSync, constants } from 'node:zlib';

const ROOT = join(import.meta.dirname, '../..');
const WORKSPACE = join(ROOT, 'web-rs');
const TARGET = 'wasm32-unknown-unknown';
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
`;

run('cargo', ['build', '--locked', '--profile', 'browser', '--target', TARGET, '-p', 'site-client']);
const work = mkdtempSync(join(tmpdir(), 'web-rs-client-'));
try {
  const built = join(BUILT, TARGET, 'browser/site_client.wasm');
  run('wasm-bindgen', ['--target', 'web', '--no-typescript', '--out-dir', work, '--out-name', 'site', built]);
  let wasm = join(work, 'site_bg.wasm');
  try {
    const features = [
      'bulk-memory',
      'multivalue',
      'mutable-globals',
      'nontrapping-float-to-int',
      'reference-types',
      'sign-ext',
    ];
    run('wasm-opt', ['-Oz', ...features.map((f) => `--enable-${f}`), wasm, '-o', join(work, 'small.wasm')]);
    wasm = join(work, 'small.wasm');
  } catch (error) {
    if (error.code !== 'ENOENT' || process.env.CI || process.env.WEB_RS_STRICT) throw error;
    console.warn('[web-rs] no wasm-opt here: the file is larger than the one that ships');
  }

  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const write = (extension, content) => {
    const hash = createHash('sha256').update(content).digest('base64url').slice(0, 10);
    const name = `site-${hash}.${extension}`;
    const small = brotliCompressSync(content, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } });
    writeFileSync(join(out, name), content);
    writeFileSync(join(out, `${name}.br`), small);
    console.log(
      `[web-rs] ${name}: ${(content.length / 1024).toFixed(0)} KB, ${(small.length / 1024).toFixed(0)} KB compressed`,
    );
    return name;
  };
  const wasmName = write('wasm', readFileSync(wasm));
  const glue = readFileSync(join(work, 'site.js'), 'utf8');
  const islands = [...glue.matchAll(/^export function (\w+_\d+)\(el\)/gm)].map(([, name]) => name);
  if (!islands.length) throw new Error('wasm-bindgen exported no island');
  const start = START.replace('WASM', JSON.stringify(wasmName)).replace('ISLANDS', islands.join(', '));
  const js = write('js', Buffer.from(glue + start));
  writeFileSync(join(out, 'entry.json'), JSON.stringify({ js, wasm: wasmName }));
} finally {
  rmSync(work, { recursive: true, force: true });
}
