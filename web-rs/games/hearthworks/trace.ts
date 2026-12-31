/**
 * Towns of Hearthworks played by the TypeScript engine, for the Rust one to repeat (`pnpm games:traces hearthworks`).
 * Each game makes a world from a seed, lets one to three players join, and then builds, farms, trades, hires and gets
 * into trouble with the law. Two in three begin rich, so that the late rules come up; one command in ten is blind, so
 * that refusals are compared too. The state is the world and what the last act said happened.
 */
import {
  BUILDING_IDS,
  CROP_IDS,
  ITEM_IDS,
  MILESTONES,
  RECIPES,
  WEAPON_IDS,
} from '@/features/hearthworks/engine/content';
import { SKIN_IDS } from '@/features/hearthworks/engine/skins';
import { createWorld, stepWorld, type Command, type WorldEvent } from '@/features/hearthworks/engine/world';
import { nextRandom } from '@/features/hearthworks/engine/world/rng';

interface Boost {
  player: string;
  money: number;
  stock: number;
  heat: number | null;
  reached: boolean;
  population: number | null;
}
type Act = { create: { seed: number; size: number } } | { step: { dt: number; cmds: unknown[] } } | { boost: Boost };

/** A building, a worker or an officer is the live object in the TypeScript's event: only its number is compared. */
const told = (e: WorldEvent): unknown => {
  if (e.type === 'placed') return { type: e.type, building: e.building.id };
  if (e.type === 'hired') return { type: e.type, worker: e.worker.id };
  if (e.type === 'officerSpawned') return { type: e.type, officer: e.officer.id };
  return e;
};

export function* trace(
  seed: number,
  seen?: Map<string, number>,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  let s = (seed * 7919 + 13) >>> 0;
  const next = () => {
    const r = nextRandom(s);
    s = r.state;
    return r.value;
  };
  const upTo = (n: number) => Math.floor(next() * n);
  const one = <T>(list: readonly T[]): T => list[upTo(list.length)]!;
  const chance = (p: number) => next() < p;

  let world = createWorld(1, 8);
  yield [{ world, events: [] }];

  const apply = (act: Act): [unknown, unknown] => {
    let events: WorldEvent[] = [];
    if ('create' in act) world = createWorld(act.create.seed, act.create.size);
    else if ('step' in act) events = stepWorld(world, act.step.dt, act.step.cmds as Command[]);
    else {
      const b = act.boost;
      const p = world.players[b.player]!;
      p.money = b.money;
      for (const item of ITEM_IDS) p.inventory[item] = b.stock;
      if (b.heat !== null) p.heat = b.heat;
      if (b.reached) for (const m of MILESTONES) if (!world.city.reached.includes(m.id)) world.city.reached.push(m.id);
      if (b.population !== null) world.city.population = b.population;
      world.city.dirty = true;
    }
    for (const e of events) {
      const key = e.type === 'rejected' ? `rejected:${e.reason}` : e.type;
      seen?.set(key, (seen.get(key) ?? 0) + 1);
    }
    return [act, { world, events: events.map(told) }];
  };
  const step = (cmds: unknown[], dt = 50) => apply({ step: { dt, cmds } });

  const size = seed % 7 === 0 ? 32 + upTo(33) : 16 + upTo(17);
  yield apply({ create: { seed: (seed * 2654435761) >>> 0, size } });

  const ids = ['ana', 'Bo', 'cy'].slice(0, 1 + (seed % 3));
  yield step(ids.map((playerId) => ({ type: 'join', playerId })));
  const rich = seed % 3 !== 0;
  if (rich) {
    for (const player of ids)
      yield apply({
        boost: {
          player,
          money: 2000 + upTo(60000),
          stock: 5 + upTo(60),
          heat: null,
          reached: chance(0.7),
          population: chance(0.5) ? upTo(120) : null,
        },
      });
  }

  const mid = () => Math.floor(world.size / 2);
  const near = (r: number) => ({ x: mid() - r + upTo(2 * r + 1), z: mid() - r + upTo(2 * r + 1) });
  const anywhere = () => ({ x: upTo(world.size + 2) - 1, z: upTo(world.size + 2) - 1 });
  const beside = (at: { x: number; z: number }, r = 2) => ({
    x: at.x - r + upTo(2 * r + 1),
    z: at.z - r + upTo(2 * r + 1),
  });
  const shore = () => {
    const out: { x: number; z: number }[] = [];
    const n = world.size;
    for (let z = 1; z < n - 1; z++)
      for (let x = 1; x < n - 1; x++) {
        const t = world.terrain[z * n + x];
        if (
          (t === 'grass' || t === 'sand') &&
          [
            world.terrain[z * n + x - 1],
            world.terrain[z * n + x + 1],
            world.terrain[(z - 1) * n + x],
            world.terrain[(z + 1) * n + x],
          ].includes('water')
        )
          out.push({ x, z });
      }
    return out.length ? one(out) : anywhere();
  };
  const forest = () => {
    const out: number[] = [];
    world.terrain.forEach((t, i) => t === 'forest' && out.push(i));
    if (!out.length) return anywhere();
    const i = one(out);
    return { x: i % world.size, z: Math.floor(i / world.size) };
  };

  // A town to begin with: a street through the meadow, lots along it, and what keeps them.
  const founder = ids[0]!;
  const town: unknown[] = [];
  const c = mid();
  town.push({ type: 'placeRoad', playerId: founder, x: c - 5, z: c, x2: c + 5, z2: c });
  if (chance(0.7)) town.push({ type: 'placeRoad', playerId: founder, x: c, z: c - 5, x2: c, z2: c + 5 });
  for (const [zone, x, z] of [
    ['homes', c - 5, c - 1],
    ['market', c + 1, c - 1],
    ['homes', c - 5, c + 1],
    ['workshop', c + 1, c + 1],
  ] as const)
    town.push({ type: 'zone', playerId: founder, zone, x, z, x2: x + 3, z2: z });
  for (const kind of ['well', 'windmill', 'well', 'windmill'])
    town.push({ type: 'placeUtility', playerId: founder, kind, ...near(3) });
  for (const kind of ['pump', 'waterwheel']) town.push({ type: 'placeUtility', playerId: founder, kind, ...shore() });
  for (const kind of [
    'stall',
    'kitchen',
    'plot',
    'plot',
    'plot',
    'plot',
    'cottage',
    'cottage',
    'harvester',
    'park',
    'park',
    'stall',
  ])
    town.push({ type: 'place', playerId: founder, kind, ...near(4), rot: upTo(5) });
  yield step(town);

  const command = (playerId: string): unknown[] => {
    const p = world.players[playerId];
    if (!p) return [{ type: 'join', playerId }];
    const building = (kind: string) => {
      const of = world.buildings.filter((b) => b.kind === kind);
      return of.length ? one(of) : null;
    };
    const goto = (at: { x: number; z: number }) => ({ type: 'move', playerId, ...beside(at, 1) });
    // A fight: buy a gun if need be, walk up to an officer and fire.
    if (world.officers.length && chance(0.3)) {
      const o = one(world.officers);
      const weapon = one(['pistol', 'revolver', 'shotgun', 'rifle', 'marksman']);
      const at = { x: o.mover.x + next() * 0.4 - 0.2, z: o.mover.z + next() * 0.4 - 0.2 };
      return [
        ...(p.arms.guns[weapon as keyof typeof p.arms.guns] ? [] : [{ type: 'buyWeapon', playerId, weapon }]),
        ...(p.arms.equipped && chance(0.8) ? [] : [{ type: 'equip', playerId, weapon }]),
        goto({ x: Math.round(o.mover.x), z: Math.round(o.mover.z) }),
        { type: 'shoot', playerId, ...at },
      ];
    }
    const roll = upTo(100);
    if (roll < 7) return [{ type: 'place', playerId, kind: one([...BUILDING_IDS]), ...near(6), rot: upTo(4) }];
    if (roll < 9)
      return [
        {
          type: 'remove',
          playerId,
          ...(chance(0.7) && world.buildings.length
            ? { x: one(world.buildings).x, z: one(world.buildings).z }
            : near(6)),
        },
      ];
    if (roll < 17) {
      const plot = building('plot');
      return [{ type: 'plant', playerId, crop: one([...CROP_IDS]), ...(plot ? { x: plot.x, z: plot.z } : near(4)) }];
    }
    if (roll < 22) {
      const crop = world.crops.length ? one(world.crops) : near(4);
      return [{ type: 'harvest', playerId, x: crop.x, z: crop.z }];
    }
    if (roll < 26) return [{ type: 'cook', playerId, recipe: one([...Object.keys(RECIPES), 'soup']) }];
    if (roll < 29)
      return [{ type: 'sell', playerId, item: one([...ITEM_IDS]), qty: upTo(4) + (chance(0.05) ? 0.5 : 0) }];
    if (roll < 34) {
      const at = forest();
      return [goto(at), { type: 'forage', playerId, ...at }];
    }
    if (roll < 41) {
      if (!world.npcs.length) return [{ type: 'serve', playerId, npcId: upTo(20) }];
      const npc = one(world.npcs);
      return [goto({ x: Math.round(npc.x), z: Math.round(npc.z) }), { type: 'serve', playerId, npcId: npc.id }];
    }
    if (roll < 44) {
      const at = building('harvester') ?? near(4);
      return [goto(at), { type: 'collect', playerId, x: at.x, z: at.z }];
    }
    if (roll < 49) {
      const homes = world.city.cells.flatMap((v, i) => (((v >> 1) & 3) === 1 && ((v >> 3) & 3) > 1 ? [i] : []));
      if (homes.length && chance(0.5)) {
        const i = one(homes);
        return [{ type: 'hire', playerId, x: i % world.size, z: Math.floor(i / world.size) }];
      }
      const at = building('cottage') ?? near(4);
      return [{ type: 'hire', playerId, x: at.x, z: at.z }];
    }
    if (roll < 50)
      return [{ type: 'fire', playerId, workerId: world.workers.length ? one(world.workers).id : upTo(30) }];
    if (roll < 52) return [{ type: 'buySkin', playerId, skin: one([...SKIN_IDS, 'nobody']) }];
    if (roll < 53) return [{ type: 'setSkin', playerId, skin: one([...p.ownedSkins, one([...SKIN_IDS])]) }];
    if (roll < 56) return [{ type: 'hustle', playerId, item: one([...ITEM_IDS]), qty: 1 + upTo(chance(0.2) ? 30 : 5) }];
    if (roll < 59) return [{ type: 'buyWeapon', playerId, weapon: one([...WEAPON_IDS]) }];
    if (roll < 63)
      return [
        {
          type: 'equip',
          playerId,
          weapon: chance(0.35) ? null : one([...Object.keys(p.arms.guns), one([...WEAPON_IDS])]),
        },
      ];
    if (roll < 72) {
      const o = world.officers.length ? one(world.officers) : null;
      const at = o
        ? { x: o.mover.x + next() * 0.4 - 0.2, z: o.mover.z + next() * 0.4 - 0.2 }
        : chance(0.1)
          ? { x: p.x, z: p.z }
          : anywhere();
      return [{ type: 'shoot', playerId, ...at }];
    }
    if (roll < 73) return [{ type: 'reload', playerId }];
    if (roll < 77) {
      const at = near(7);
      const length = upTo(6);
      const run = chance(0.5) ? { x2: at.x + length, z2: at.z } : { x2: at.x, z2: at.z - length };
      return [{ type: chance(0.75) ? 'placeRoad' : 'removeRoad', playerId, ...at, ...(chance(0.8) ? run : {}) }];
    }
    if (roll < 81) {
      const at = near(7);
      return [
        {
          type: 'zone',
          playerId,
          zone: one(['homes', 'market', 'workshop']),
          ...at,
          x2: at.x + upTo(4),
          z2: at.z + upTo(2),
        },
      ];
    }
    if (roll < 82) {
      const at = near(7);
      return [{ type: 'unzone', playerId, ...at, x2: at.x + upTo(3), z2: at.z + upTo(3) }];
    }
    if (roll < 85)
      return [
        {
          type: 'placeUtility',
          playerId,
          kind: one(['well', 'windmill', 'pump', 'waterwheel', 'sun']),
          ...(chance(0.5) ? shore() : near(6)),
        },
      ];
    if (roll < 86) {
      const used = world.city.cells.flatMap((v, i) => (v >> 5 ? [i] : []));
      const i = used.length ? one(used) : 0;
      return [{ type: 'removeUtility', playerId, x: i % world.size, z: Math.floor(i / world.size) }];
    }
    if (roll < 88) return [{ type: 'claimMilestone', playerId, id: one([...MILESTONES.map((m) => m.id), 'nowhere']) }];
    if (roll < 89) return [{ type: 'setTaxRate', playerId, rate: upTo(24) - 2 }];
    if (roll < 94) {
      const at = chance(0.5) && world.buildings.length ? beside(one(world.buildings)) : anywhere();
      return [{ type: 'move', playerId, x: at.x + next() - 0.5, z: at.z + next() - 0.5 }];
    }
    const at = near(5);
    return [{ type: 'place', playerId, kind: one(['plot', 'park', 'stall']), ...at }];
  };

  /** A command picked with no thought at all. */
  const blind = (playerId: string): unknown => {
    const at = anywhere();
    const odd = chance(0.3) ? { x: at.x + 0.5, z: at.z } : at;
    return one<unknown>([
      { type: 'move', playerId, ...at },
      { type: 'place', playerId, kind: 'castle', ...odd },
      { type: 'place', playerId: 'nobody', kind: 'plot', ...at },
      { type: 'remove', playerId, ...odd },
      { type: 'plant', playerId, crop: 'rice', ...at },
      { type: 'harvest', playerId, ...odd },
      { type: 'forage', playerId, ...odd },
      { type: 'collect', playerId, ...odd },
      { type: 'hire', playerId, ...at },
      { type: 'sell', playerId, item: 'gold', qty: 1 },
      { type: 'sell', playerId, item: 'wheat', qty: -2 },
      { type: 'hustle', playerId, item: 'corn', qty: 1.5 },
      { type: 'buyWeapon', playerId, weapon: 'bow' },
      { type: 'equip', playerId, weapon: 'bow' },
      { type: 'placeRoad', playerId, ...at, x2: at.x + 3 },
      { type: 'placeRoad', playerId, ...at, x2: at.x + 60, z2: at.z },
      { type: 'placeRoad', playerId, ...at, x2: at.x + 2, z2: at.z + 2 },
      { type: 'removeRoad', playerId, ...at, x2: at.x, z2: at.z + 9 },
      { type: 'zone', playerId, zone: 'homes', ...at, x2: at.x + 40, z2: at.z + 40 },
      { type: 'zone', playerId, zone: 'workshop', ...odd },
      { type: 'unzone', playerId, ...odd },
      { type: 'placeUtility', playerId, kind: 'pump', ...at },
      { type: 'setTaxRate', playerId, rate: 3.5 },
    ]);
  };

  const acts = 260 + upTo(120);
  for (let i = 0; i < acts; i++) {
    const playerId = one(ids);
    if (rich && chance(0.015))
      yield apply({
        boost: {
          player: playerId,
          money: 500 + upTo(20000),
          stock: upTo(20),
          heat: chance(0.5) ? 40 + upTo(61) : null,
          reached: false,
          population: chance(0.2) ? upTo(150) : null,
        },
      });
    const cmds: unknown[] = [];
    const many = upTo(3);
    for (let k = 0; k <= many; k++) cmds.push(...(chance(0.1) ? [blind(playerId)] : command(one(ids))));
    const pace = upTo(100);
    const dt =
      pace < 25
        ? 50
        : pace < 55
          ? 100 + next() * 400
          : pace < 90
            ? 500 + upTo(3000)
            : pace < 98
              ? 10000 + upTo(20000)
              : 0;
    yield step(cmds, dt);
    // Now and then everyone waits, long enough for days to pass.
    if (chance(0.03)) yield step([], 60_000);
    // A firefight runs on: several short steps with a shot in each.
    if (world.officers.length && chance(0.05)) for (let k = 0; k < 6; k++) yield step(command(playerId), 700);
  }
  yield step([], 0);
}
