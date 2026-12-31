/**
 * Records made-up matches in the TypeScript with loadouts beyond stock (`match.ts`), a few runs for each area of
 * the unlocks, for `tests/unlocks_traces.rs`. Run with `web-rs/crates/source-sim/traces/run.sh unlocks`;
 * `AREA=name RUNS=n` records more of one area while mending, `DEBUG=seed,tick` prints a tick.
 */
import { registerBuildings } from '../../../../lib/tf2-game/sim/buildings';
import { unlockTestCatalog } from '../../../../lib/tf2-game/sim/items/__fixtures__/unlock-catalog';
import { setItemCatalog } from '../../../../lib/tf2-game/sim/items/registry';
import { registerStockWeapons } from '../../../../lib/tf2-game/sim/weapons';
import { run, type Arsenal } from './match';
import { writeFixture } from './record';

registerStockWeapons();
registerBuildings();
const catalog = unlockTestCatalog();
setItemCatalog(catalog);

const AREAS: Record<string, number[]> = {
  lunch: [46, 163, 42, 159, 311, 433, 1190, 1002, 44, 355, 317],
  jars: [58, 222, 1180, 812, 40, 751, 232],
  flares: [39, 351, 740, 38, 348, 215, 40, 594],
  banners: [129, 226, 354, 1101, 133, 447, 128, 775, 416, 154],
  charge: [131, 406, 1099, 405, 608, 132, 172, 327, 307, 357, 1150, 1151],
  guns: [448, 772, 45, 1103, 220, 41, 425, 43, 656, 61, 127, 228, 414, 513, 730, 1104, 1153, 265, 349, 648],
  others: [59, 60, 30, 225, 649, 141, 142, 155, 527, 526, 1098, 402, 57, 231, 642, 35, 411, 998, 173, 813, 214],
  bows: [56, 305, 997, 40, 58, 128],
  energy: [441, 442, 588, 595, 215, 40, 39, 351],
  cannon: [996, 405, 327],
  fury: [1178, 39, 351, 38],
  gadgets: [140, 997, 528, 40],
};
AREAS.mixed = Object.values(AREAS).flat();

/** The builder's class order, which its masks count in, and each one's class number. */
const CLASSES: [string, number][] = [
  ['scout', 1],
  ['soldier', 3],
  ['pyro', 7],
  ['demoman', 4],
  ['heavy', 6],
  ['engineer', 9],
  ['medic', 5],
  ['sniper', 2],
  ['spy', 8],
];
const SLOTS = ['primary', 'secondary', 'melee', 'pda2'];

function arsenal(pool: number[], builds = false): Arsenal {
  const items = pool.map((id) => catalog.items.find((i) => i.id === id) ?? fail(id));
  const of = (cls: number, slot: string) => {
    const bit = CLASSES.findIndex((c) => c[1] === cls);
    const name = CLASSES[bit]![0];
    return items.filter(
      (i) => i.c & (1 << bit) && ((i.o as Record<string, string> | undefined)?.[name] ?? i.s) === slot,
    );
  };
  return {
    classes: CLASSES.map((c) => c[1])
      .filter((c) => SLOTS.some((s) => of(c, s).length))
      .flatMap((c) => (builds && c === 9 ? [9, 9, 9, 9] : [c])),
    ticks: 1200,
    builds: builds,
    choose(cls, r) {
      const out: Record<string, { item: number }> = {};
      for (const slot of SLOTS) {
        const a = of(cls, slot);
        if (a.length && r() < 0.85) out[slot] = { item: a[Math.floor(r() * a.length)]!.id };
      }
      return out;
    },
  };
}
function fail(id: number): never {
  throw new Error(`no item ${id}`);
}

const only = process.env.AREA;
const runs: unknown[] = [];
Object.entries(AREAS).forEach(([name, pool], area) => {
  if (only && name !== only) return;
  const n = Number(process.env.RUNS ?? (name === 'mixed' || name === 'gadgets' ? 4 : 2));
  for (let k = 0; k < n; k++) runs.push({ area: name, ...run(1 + k + area * 20, arsenal(pool, name === 'gadgets')) });
});
writeFixture(process.argv[2]!, { catalog: catalog.items, runs });
