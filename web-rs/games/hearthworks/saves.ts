/**
 * Saves of Hearthworks and what the TypeScript makes of each, for the Rust reader to repeat (`tests/saves.rs`): towns
 * from `trace.ts` as they are, and the same with things taken out, spoiled or put in, at every version byte. One line
 * each: the version byte, the text after it, and the world as the TypeScript opens it, or its error.
 *
 *   node_modules/.bin/tsx --tsconfig tsconfig.site.json web-rs/games/hearthworks/saves.ts [cases] [file]
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { decodeWorld, encodeWorld } from '@/features/hearthworks/engine/save/format';
import type { World } from '@/features/hearthworks/engine/world';
import { nextRandom } from '@/features/hearthworks/engine/world/rng';
import { trace } from './trace';

const cases = Number(process.argv[2] ?? 150);
const file = process.argv[3] ?? join(import.meta.dirname, 'tests/saves.jsonl');

let s = 99;
const next = () => {
  const r = nextRandom(s);
  s = r.state;
  return r.value;
};
const upTo = (n: number) => Math.floor(next() * n);
const one = <T>(list: readonly T[]): T => list[upTo(list.length)]!;

/** Small towns that have something of everything: customers, farmhands, officers, guns, an event. */
const towns: World[] = [];
const wanted = ['"npcs":[{', '"workers":[{', '"officers":[{', '"guns":{"', '"storage":{"', '"event":{', '"reached":["'];
const have = new Set<string>();
for (let seed = 1; seed <= 400 && (have.size < wanted.length || towns.length < 12); seed++) {
  if (seed % 7 === 0) continue;
  let i = 0;
  for (const [, state] of trace(seed) as Generator<[unknown, { world: World }]>) {
    if (++i % 25 || !state?.world?.players) continue;
    const text = JSON.stringify(state.world);
    if (text.length > 14_000) continue;
    const fresh = wanted.filter((w) => !have.has(w) && text.includes(w));
    if (!fresh.length && !(towns.length < 12 && i === 100)) continue;
    for (const w of fresh) have.add(w);
    towns.push(JSON.parse(text) as World);
  }
}

type Node = Record<string, unknown> | unknown[];
/** Every object and list in a value, the value itself included. */
const nodes = (v: unknown, out: Node[] = []): Node[] => {
  if (v && typeof v === 'object') {
    out.push(v as Node);
    for (const x of Object.values(v)) nodes(x, out);
  }
  return out;
};
const odd: unknown[] = [
  null,
  -1,
  0,
  1.5,
  3,
  8,
  101,
  256,
  1001,
  1e20,
  Number('9007199254740993'),
  '',
  'x',
  'wheat',
  'road',
  'x'.repeat(65),
  true,
  [],
  {},
  [1],
  { wheat: 1 },
  { gold: 1 },
];

/** One thing wrong, or missing, or new. */
function spoil(world: unknown) {
  // Not the long lists of tiles every time: they are most of the nodes' entries.
  const all = nodes(world).filter((n) => !(Array.isArray(n) && typeof n[0] !== 'object') || next() < 0.3);
  const node = one(all);
  const keys = Object.keys(node);
  const roll = upTo(10);
  if (roll < 4 && keys.length) {
    const k = one(keys);
    if (Array.isArray(node)) node.splice(Number(k), 1);
    else delete node[k];
  } else if (roll < 8 && keys.length) (node as Record<string, unknown>)[one(keys)] = structuredClone(one(odd));
  else if (Array.isArray(node)) node.push(node.length ? structuredClone(one(node)) : structuredClone(one(odd)));
  else
    node[one(['extra', 'storage', 'task', 'city', 'arms', 'skin', 'stats', 'event', 'path', 'mode'])] = structuredClone(
      one(odd),
    );
}

/** As a save from before the city: roads were buildings. */
function aged(world: World) {
  const w = JSON.parse(JSON.stringify(world)) as Record<string, unknown> & World;
  const roads = () => {
    for (let i = 0; i < 4; i++) {
      const at = { x: upTo(w.size + 2) - 1, z: upTo(w.size + 2) - 1 };
      w.buildings.push({ id: 900 + i, kind: 'road', ...(next() < 0.9 ? at : { x: 1.5, z: 'a' as never }), rot: 0 });
    }
  };
  const roll = upTo(6);
  if (roll === 0) delete (w as Partial<World>).city;
  if (roll === 1) {
    delete (w as Partial<World>).city;
    roads();
  }
  if (roll === 2) roads();
  if (roll === 3) {
    delete (w.city as Partial<World['city']>).taxRate;
    delete (w.city as Partial<World['city']>).event;
  }
  if (roll === 4) {
    (w as { city: unknown }).city = null;
    roads();
  }
  if (roll === 5) {
    // Before customers walked and skins and guns existed.
    for (const n of w.npcs as unknown as Record<string, unknown>[])
      for (const k of [
        'fromX',
        'fromZ',
        'path',
        'leg',
        'goalX',
        'goalZ',
        'stopWithin',
        'yaw',
        'mode',
        'stallId',
        'serviceX',
        'serviceZ',
        'gateX',
        'gateZ',
        'stuck',
      ])
        delete n[k];
    for (const p of Object.values(w.players) as unknown as Record<string, unknown>[])
      for (const k of ['skin', 'ownedSkins', 'hp', 'heat', 'arms']) delete p[k];
    for (const k of ['foraged', 'npcs', 'workers', 'officers'])
      if (next() < 0.5) delete (w as Record<string, unknown>)[k];
  }
  return w;
}

const lines: string[] = [];
const told = (version: number, text: string) => {
  const bytes = Buffer.concat([Buffer.from([0x48, 0x57, 0x4c, 0x44, version]), Buffer.from(text)]);
  let out: unknown;
  try {
    out = decodeWorld(new Uint8Array(bytes));
  } catch (error) {
    // Only the schema's own errors are answers; anything else is a fault in this script.
    if ((error as Error).name !== 'SaveFormatError') throw error;
    out = (error as Error).message;
  }
  lines.push(JSON.stringify([version, text, out]));
};

for (const town of towns) told(3, Buffer.from(encodeWorld(town)).subarray(5).toString());
for (const text of ['', '{', '[]', 'null', '{"version":3}', '{"a":1,}', '01']) told(3, text);
told(0, '{}');
told(4, '{}');
while (lines.length < cases) {
  const w: unknown = next() < 0.5 ? aged(one(towns)) : JSON.parse(JSON.stringify(one(towns)));
  for (let k = next() < 0.2 ? 0 : 1 + upTo(2); k > 0; k--) spoil(w);
  let text = JSON.stringify(w);
  // A name said twice: the last is meant.
  if (next() < 0.03) text = text.replace('{', '{"size":1,');
  if (next() < 0.02) text = text.slice(0, -1);
  told(one([1, 2, 3, 3, 3]), text);
}
writeFileSync(file, `${lines.join('\n')}\n`);
process.stdout.write(
  `${lines.length} saves, ${lines.filter((l) => !/,"save [^"]*"\]$|,"(not a|unsupported)[^"]*"\]$/.test(l)).length} of them opened, from ${towns.length} towns\n`,
);
