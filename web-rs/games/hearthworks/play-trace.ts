/**
 * What the TypeScript's store-side sums give for seeded inputs, for the Rust ones to repeat (`tests/play.rs`): the
 * camera, the walking, the drags, the trigger and what each tool does to a tile. One line a case.
 *
 *   node_modules/.bin/tsx --tsconfig tsconfig.site.json web-rs/games/hearthworks/play-trace.ts [cases] [file]
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { buildRoadMesh, buildZoneMesh } from '@/features/hearthworks/engine/art/city-mesh';
import { buildTerrainMesh } from '@/features/hearthworks/engine/art/terrain-mesh';
import { locomotionBlend, stepAvatar } from '@/features/hearthworks/engine/avatar/controller';
import { blendPose, easeProgress, isoPose, stepViewProgress, thirdPose } from '@/features/hearthworks/engine/camera';
import { brushRect, roadCommands, roadTiles, zoneCommand } from '@/features/hearthworks/engine/city-input';
import { createCombatControls } from '@/features/hearthworks/engine/combat-input';
import { cameraRelativeMove } from '@/features/hearthworks/engine/runtime';
import { applyToolAt, interactAt, tileInFront } from '@/features/hearthworks/engine/tools';
import type { World } from '@/features/hearthworks/engine/world';
import { nextRandom } from '@/features/hearthworks/engine/world/rng';
import { trace } from './trace';

const cases = Number(process.argv[2] ?? 300);
const file = process.argv[3] ?? join(import.meta.dirname, 'tests/play.jsonl');

let s = 4242;
const next = () => {
  const r = nextRandom(s);
  s = r.state;
  return r.value;
};
const upTo = (n: number) => Math.floor(next() * n);
const one = <T>(list: readonly T[]): T => list[upTo(list.length)]!;
const between = (a: number, b: number) => a + next() * (b - a);

/** Built-up towns out of the games the engine's traces play. */
const towns: World[] = [];
for (let seed = 1; towns.length < 6 && seed < 200; seed++) {
  let world: World | undefined;
  for (const step of trace(seed)) world = ((step.length === 1 ? step[0] : step[1]) as { world: World }).world;
  if (world && world.size <= 24 && world.buildings.length > 3) towns.push(JSON.parse(JSON.stringify(world)) as World);
}

const lines: string[] = towns.map((world) => JSON.stringify({ k: 'town', world }));
const put = (line: object) => lines.push(JSON.stringify(line));

const TOOLS = [
  { kind: 'inspect' },
  { kind: 'build', building: 'cottage' },
  { kind: 'build', building: 'road' },
  { kind: 'remove' },
  { kind: 'hire' },
  { kind: 'plant', crop: 'corn' },
  { kind: 'harvest' },
  { kind: 'road' },
  { kind: 'zone', zone: 'market' },
  { kind: 'utility', utility: 'well' },
];

// The ground, roads and pads of each town, and of one with roads over steps and every zone.
const fine = (all: ArrayLike<number>) => Array.from(all, (n) => Math.round(n * 1e5) / 1e5);
const hilly = JSON.parse(JSON.stringify(towns[0])) as World;
for (let i = 0; i < hilly.city.cells.length; i++) {
  if (hilly.terrain[i] === 'water') continue;
  const x = i % hilly.size;
  const z = Math.floor(i / hilly.size);
  // Bit 0 is a road; bits 1 and 2 the zone (`city-cells.ts`).
  hilly.city.cells[i] = x % 4 === 0 || z % 5 === 0 ? 1 : (1 + ((x + z) % 3)) << 1;
}
put({ k: 'town', world: hilly });
for (let town = 0; town <= towns.length; town += 3) {
  const world = town === towns.length ? hilly : towns[town]!;
  for (const [which, build] of [
    ['terrain', buildTerrainMesh],
    ['roads', buildRoadMesh],
    ['zones', buildZoneMesh],
  ] as const) {
    const m = build(world);
    put({
      k: 'mesh',
      town,
      which,
      positions: fine(m.positions),
      normals: fine(m.normals),
      colors: fine(m.colors),
      indices: Array.from(m.indices),
    });
  }
}

for (let i = 0; i < cases; i++) {
  const progress = one([0, 1, next(), next()]);
  const dt = one([0, -5, 16, between(1, 2000)]);
  const target = one(['iso', 'third'] as const);
  const avatar = {
    x: between(0, 31),
    z: between(0, 31),
    yaw: between(-7, 7),
    y: between(0, 3),
  };
  const distance = between(40, 330);
  const center = { x: between(0, 31), z: between(0, 31) };
  put({
    k: 'camera',
    progress,
    dt,
    target,
    stepped: stepViewProgress(progress, target, dt),
    eased: easeProgress(progress),
    center,
    distance,
    avatar,
    pose: blendPose(isoPose(center, distance), thirdPose(avatar), easeProgress(progress)),
    iso: isoPose(center, distance),
  });

  const yaw = between(-7, 7);
  const speed = between(-1, 4);
  const forward = between(-1, 1);
  const right = between(-1, 1);
  put({
    k: 'sums',
    x: avatar.x,
    z: avatar.z,
    yaw,
    speed,
    front: tileInFront(avatar.x, avatar.z, yaw),
    blend: Object.values(locomotionBlend(speed)),
  });
  const rel = cameraRelativeMove({ forward, right }, yaw);
  put({ k: 'relative', forward, right, yaw, out: [rel.x, rel.z] });

  const a = { x: upTo(32), z: upTo(32) };
  const b = one([
    { x: upTo(32), z: upTo(32) },
    { x: a.x, z: upTo(32) },
    { x: upTo(96), z: upTo(96) },
  ]);
  const remove = next() < 0.5;
  put({
    k: 'drag',
    a,
    b,
    remove,
    tiles: roadTiles(a, b),
    roads: roadCommands(a, b, remove).map((c) => ({ ...c, playerId: 'local' })),
    rect: brushRect(a, b),
    zone: { ...zoneCommand('homes', a, b), playerId: 'local' },
  });

  // A walk about one of the towns, many frames long.
  const town = upTo(towns.length);
  const world = towns[town]!;
  let walker = {
    x: between(1, world.size - 2),
    z: between(1, world.size - 2),
    yaw: between(-3, 3),
    speed: 0,
  };
  const start = walker;
  const steps: unknown[] = [];
  let input = { x: 0, z: 0, run: false };
  for (let f = 0; f < 60; f++) {
    if (f % 15 === 0)
      input = {
        x: between(-1.2, 1.2),
        z: between(-1.2, 1.2),
        run: next() < 0.4,
      };
    const ms = one([16, 33, between(1, 140)]);
    walker = stepAvatar(world, walker, input, ms);
    steps.push([input.x, input.z, input.run, ms, walker.x, walker.z, walker.yaw, walker.speed]);
  }
  put({
    k: 'walk',
    town,
    start: [start.x, start.z, start.yaw, start.speed],
    steps,
  });

  // What each tool asks for at a tile that has something on it, as often as not.
  const things = [
    ...world.buildings,
    ...world.crops,
    ...world.npcs.map((n) => ({ x: Math.round(n.x), z: Math.round(n.z) })),
  ];
  const occupied = world.city.cells.flatMap((c, at) =>
    c ? [{ x: at % world.size, z: Math.floor(at / world.size) }] : [],
  );
  const tile = one([
    one(things.length ? things : [{ x: 1, z: 1 }]),
    one(occupied.length ? occupied : [{ x: 2, z: 2 }]),
    { x: upTo(world.size), z: upTo(world.size) },
  ]);
  const tool = one(TOOLS);
  for (const how of ['apply', 'interact'] as const) {
    const sent: unknown[] = [];
    const store = {
      getState: () => ({
        world,
        tool,
        dispatch: (c: object) => sent.push({ ...c, playerId: 'local' }),
      }),
    } as never;
    (how === 'apply' ? applyToolAt : interactAt)(store, tile.x, tile.z);
    put({ k: 'tool', town, how, tool, x: tile.x, z: tile.z, sent });
  }

  // The trigger, held down over some time.
  const gun = one(['pistol', 'smg', 'shotgun', null]);
  const me = { x: between(1, 10), z: between(1, 10), arms: { equipped: gun } };
  const at = {
    x: one([me.x, me.x + 0.04, me.x + 1]),
    z: me.z,
    yaw: between(-3, 3),
    speed: 0,
  };
  const shots: unknown[] = [];
  let now = 1000;
  const sent: unknown[] = [];
  const controls = createCombatControls(
    {
      getState: () => ({
        world: { players: { local: me } },
        playerId: 'local',
        dispatch: (c: object) => sent.push({ ...c, playerId: 'local' }),
      }),
    } as never,
    { avatar: at } as never,
    () => now,
  );
  for (let f = 0; f < 12; f++) {
    now += upTo(400);
    shots.push([now, controls.fire()]);
  }
  put({
    k: 'fire',
    gun,
    player: [me.x, me.z],
    avatar: [at.x, at.z, at.yaw],
    shots,
    sent,
  });
}

writeFileSync(file, lines.join('\n') + '\n');
process.stdout.write(`${lines.length} cases\n`);
