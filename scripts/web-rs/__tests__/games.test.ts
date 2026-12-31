/**
 * The games in Rust (web-rs/games, docs/rust-games.md), held to their TypeScript: the tables they include, the games
 * their engine repeats, and their words. What a game does is tested in its crate.
 */
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, onTestFinished, vi } from 'vitest';
import type { FeatureManifest } from '@/lib/core/feature';
import { KEPT, line, type Trace } from '../trace-lines';

// Slice It's trace hears the scores a match sends by standing in for its network module, with a Node hook that Vite's
// loader does not run. The same stand-in for this one.
vi.mock('@features/slice-it/engine/net/client', () => {
  const heard = (kind: string) => (report: unknown) =>
    (globalThis as unknown as { __sliceFx: unknown[] }).__sliceFx.push([kind, report]);
  return { reportScore: heard('score'), reportFinish: heard('finish') };
});

const ROOT = join(import.meta.dirname, '../../..');
const GAMES = join(ROOT, 'web-rs/games');
const read = (...path: string[]) => readFileSync(join(...path), 'utf8');

const tables = import.meta.glob<Record<string, unknown>>('/web-rs/games/*/tables.ts', { import: 'default' });
const traces = import.meta.glob<Trace>('/web-rs/games/*/trace.ts', { import: 'trace' });
const features = import.meta.glob<FeatureManifest>('/features/*/feature.ts', { import: 'default' });

const games = readdirSync(GAMES).filter((id) => existsSync(join(GAMES, id, 'page.json')));

/** What the site knows of a game: its `feature.ts`, or for an app that is not under `features/` yet, its page.json. */
async function known(id: string) {
  const { app, namespaces: more = [] } = JSON.parse(read(GAMES, id, 'page.json')) as {
    app?: { path: string; namespaces: string[] };
    namespaces?: string[];
  };
  const { basePath, namespaces } = app
    ? { basePath: app.path, namespaces: app.namespaces }
    : await features[`/features/${id}/feature.ts`]!();
  return { basePath, namespaces: [...namespaces, ...more] };
}

/** A colour, or one the game's sheet changes with the mode, with the colour it has until then. */
const COLOR = /^(#[\da-f]{6}|var\(--[\w-]+, #[\da-f]{6}\))$/;

/** A Rust string literal's value. */
const unquote = (literal: string) =>
  JSON.parse(
    literal.replace(/\\\n\s*/g, '').replace(/\\u\{(\w+)\}/g, (_, hex) => String.fromCodePoint(parseInt(hex, 16))),
  ) as string;
const STRING = String.raw`"(?:[^"\\]|\\[\s\S])*"`;

/** Every `t.s("key", "English")`, `.with(…)` and `.count("key", "one", "other", n)` of a crate. */
function calls(folder: string) {
  const files = readdirSync(folder, {
    recursive: true,
    encoding: 'utf8',
  }).filter((file) => file.endsWith('.rs'));
  const code = files
    .map((file) =>
      read(folder, file)
        .split('#[cfg(test)]')[0]!
        .replace(/^\s*\/\/.*$/gm, ''),
    )
    .join('\n');
  const pattern = new RegExp(String.raw`\.(s|with|count)\(\s*(${STRING}),\s*(${STRING})(?:,\s*(${STRING}))?`, 'g');
  // A sentence handed to a function that says it (`say(yes, "key", "English", n)`).
  const handed = new RegExp(String.raw`\bsay\([^";]*?(${STRING}),\s*(${STRING})`, 'g');
  return [
    ...[...code.matchAll(pattern)].flatMap(([, kind, key, one, other]) =>
      kind === 'count'
        ? [
            [`${unquote(key!)}_one`, unquote(one!)],
            [`${unquote(key!)}_other`, unquote(other!)],
          ]
        : [[unquote(key!), unquote(one!)]],
    ),
    ...[...code.matchAll(handed)].map(([, key, english]) => [unquote(key!), unquote(english!)]),
  ] as [string, string][];
}

describe.each(games)('%s in Rust', (id) => {
  it('has a page of a game the site knows', async () => {
    const feature = await known(id);
    expect(feature.basePath).toMatch(/^\/[\w/-]+$/);
    const page = JSON.parse(read(GAMES, id, 'page.json')) as { ground: string; ink: string };
    expect([page.ground, page.ink].filter((color) => !COLOR.test(color))).toEqual([]);
  });

  it('says what the English catalog says, under the same key', async () => {
    const { namespaces } = await known(id);
    // Any catalog the page loads may hold the key (two may, with words of their own), and `common`, which is where the
    // extractor files what a component says through a `t` it was handed.
    const english = [...namespaces, 'shared', 'common'].map(
      (ns) => JSON.parse(read(ROOT, 'locales/en', `${ns}.json`)) as Record<string, string>,
    );
    // `words` in page.json names the folders of web-rs that hold what several games say.
    const { words: shared = [] } = JSON.parse(read(GAMES, id, 'page.json')) as { words?: string[] };
    const all = [join(GAMES, id, 'src'), ...shared.map((folder) => join(ROOT, 'web-rs', folder))].flatMap(calls);
    expect(all.length).toBeGreaterThan(10);
    // `.with` a count picks the plural, as i18next does.
    const says = (words: Record<string, string>, key: string, text: string) =>
      words[key] === text || (text.includes('{{count}}') && words[`${key}_other`] === text);
    const { pages } = JSON.parse(read(GAMES, id, 'page.json')) as { pages?: { waits?: string }[] };
    // One that is React's for now may have words that are on their way.
    if (pages?.length && pages.every((page) => page.waits)) return;
    expect(all.filter(([key, text]) => !english.some((words) => says(words, key, text)))).toEqual([]);
  });

  it('includes the tables the TypeScript has (pnpm games:tables)', async () => {
    const now = (await tables[`/web-rs/games/${id}/tables.ts`]?.()) ?? {};
    const stale = Object.keys(now).filter(
      (name) => read(GAMES, id, 'data', `${name}.json`) !== `${JSON.stringify(now[name])}\n`,
    );
    expect(stale).toEqual([]);
  });

  it('repeats games the TypeScript engine plays as it is now (pnpm games:traces <id>)', async () => {
    // A trace gives its engine a browser's things and sums of its own by changing what is global: the next begins without
    // them, and loads anew what makes such a change as it is loaded.
    const changed = [globalThis, Math, Date, crypto].map((of) => [of, Object.getOwnPropertyDescriptors(of)] as const);
    onTestFinished(() => {
      for (const [of, before] of changed)
        for (const name of Object.getOwnPropertyNames(of)) {
          const had = (before as Record<string, PropertyDescriptor>)[name];
          if (!had) Reflect.deleteProperty(of, name);
          else if (had.configurable) Object.defineProperty(of, name, had);
        }
      vi.resetModules();
    });
    const trace = await traces[`/web-rs/games/${id}/trace.ts`]?.();
    if (!trace) return;
    const kept = read(GAMES, id, 'tests/traces.jsonl').split('\n');
    expect(kept).toHaveLength(KEPT + 1);
    const stale: number[] = [];
    for (let seed = 1; seed <= KEPT; seed += 1)
      if (`${kept[seed - 1]}\n` !== (await line(trace, seed))) stale.push(seed);
    expect(stale).toEqual([]);
    // The longest games take a busy CI machine half a minute.
  }, 120_000);
});

it("the kit's own words are the site's", () => {
  const english = {
    ...JSON.parse(read(ROOT, 'locales/en/games-hub.json')),
  } as Record<string, string>;
  expect(calls(join(GAMES, 'kit/src')).filter(([key, text]) => english[key] !== text)).toEqual([]);
  // What the server writes around a game (crates/server/src/play.rs).
  const shared = JSON.parse(read(ROOT, 'locales/en/shared.json')) as Record<string, string>;
  const play = read(ROOT, 'web-rs/crates/server/src/play.rs').split('#[cfg(test)]')[0]!;
  const said = [...play.matchAll(new RegExp(String.raw`shared\((${STRING}), (${STRING})\)`, 'g'))];
  expect(said.length).toBeGreaterThan(4);
  expect(said.map(([, key, text]) => [unquote(key!), unquote(text!)]).filter(([k, t]) => shared[k!] !== t)).toEqual([]);
});
