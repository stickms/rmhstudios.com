/**
 * Tables of data for the games in Rust (web-rs/games, docs/rust-games.md): cards, levels, texts and drawings are
 * taken from the game's TypeScript, never typed again. Each game's `tables.ts` says which, and each entry becomes
 * `web-rs/games/<id>/data/<name>.json`, which the crate includes.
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

const GAMES = join(import.meta.dirname, '../../web-rs/games');
const check = process.argv.includes('--check');
const wanted = process.argv.slice(2).filter((arg) => !arg.startsWith('--'));
const games = readdirSync(GAMES).filter(
  (id) => existsSync(join(GAMES, id, 'tables.ts')) && (!wanted.length || wanted.includes(id)),
);

let stale = 0;
for (const id of games) {
  const { default: tables } = (await import(pathToFileURL(join(GAMES, id, 'tables.ts')).href)) as {
    default: Record<string, unknown>;
  };
  mkdirSync(join(GAMES, id, 'data'), { recursive: true });
  for (const [name, table] of Object.entries(tables)) {
    const file = join(GAMES, id, 'data', `${name}.json`);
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
