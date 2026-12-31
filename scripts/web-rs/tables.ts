/**
 * Tables of data for the games in Rust (web-rs/games, docs/rust-games.md): cards, levels, texts and drawings are
 * taken from the game's TypeScript, never typed again. Each game's `tables.ts` says which, and each entry becomes
 * `data/<name>.json` beside it, which the crate includes. A crate of logic (web-rs/crates) may have one too.
 *
 *   pnpm games:tables [<id>…]          # writes them
 *   pnpm games:tables --check          # says which are not what the TypeScript says
 */
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import * as React from 'react';

// tsx compiles a component's JSX to `React.createElement`.
Object.assign(globalThis, { React });
registerHooks({
  load: (url, context, next) =>
    url.endsWith('.css') ? { format: 'module', source: '', shortCircuit: true } : next(url, context),
});

const HOMES = ['games', 'crates'].map((folder) => join(import.meta.dirname, '../../web-rs', folder));
const check = process.argv.includes('--check');
const wanted = process.argv.slice(2).filter((arg) => !arg.startsWith('--'));
const games = HOMES.flatMap((home) => readdirSync(home).map((id) => [id, join(home, id)] as const)).filter(
  ([id, folder]) => existsSync(join(folder, 'tables.ts')) && (!wanted.length || wanted.includes(id)),
);

let stale = 0;
for (const [id, folder] of games) {
  const { default: tables } = (await import(pathToFileURL(join(folder, 'tables.ts')).href)) as {
    default: Record<string, unknown>;
  };
  mkdirSync(join(folder, 'data'), { recursive: true });
  for (const [name, table] of Object.entries(tables)) {
    const file = join(folder, 'data', `${name}.json`);
    const text = `${JSON.stringify(table)}\n`;
    if (existsSync(file) && readFileSync(file, 'utf8') === text) continue;
    stale += 1;
    if (check) console.error(`${id}/data/${name}.json is not what the TypeScript says`);
    else {
      writeFileSync(file, text);
      console.log(`${id}/data/${name}.json: ${(text.length / 1024).toFixed(1)} KB`);
    }
  }
}
if (check && stale) {
  console.error('Run: pnpm games:tables');
  process.exit(1);
}
