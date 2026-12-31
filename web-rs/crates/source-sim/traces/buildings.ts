/**
 * Records the TypeScript `GameWorld` with Engineers building, Spies sapping and the rest shooting, for
 * `tests/buildings_traces.rs`. Run with `web-rs/crates/source-sim/traces/run.sh buildings`; `DEBUG=seed,tick`
 * prints a tick.
 */
import { handleBuildCommand, objectsOf, registerBuildings } from '../../../../lib/tf2-game/sim/buildings';
import { BspEntity } from '../../../../lib/tf2-game/formats/keyvalues';
import { boxBrush, BoxWorld } from '../../../../lib/tf2-game/sim/__fixtures__/box-world';
import { createDamageInfo, createRadiusDamageInfo } from '../../../../lib/tf2-game/sim/damage';
import { NET_PLAYER, NET_WEAPON } from '../../../../lib/tf2-game/sim/net-schema';
import { BaseProjectile } from '../../../../lib/tf2-game/sim/physics';
import type { Player } from '../../../../lib/tf2-game/sim/player';
import { requestDisguise } from '../../../../lib/tf2-game/sim/weapons';
import { registerWeapon } from '../../../../lib/tf2-game/sim/weapon-api';
import { STOCK_WEAPON_FACTORIES } from '../../../../lib/tf2-game/sim/weapons';
import { GameWorld } from '../../../../lib/tf2-game/sim/world';
import '../../../../lib/tf2-game/sim/entities/logic';
import '../../../../lib/tf2-game/sim/triggers';
import '../../../../lib/tf2-game/sim/pickups';
import '../../../../lib/tf2-game/sim/entities/brushes';
import { hashNumbers, hashString, rng, writeFixture } from './record';

const num = (v: unknown): number => (typeof v === 'string' ? hashString(v) : v === undefined ? 0 : Number(v));

function valueHash(v: unknown): number {
  if (typeof v === 'boolean') return hashNumbers([1, +v]);
  if (typeof v === 'number') return hashNumbers([2, v]);
  if (typeof v === 'string') return hashNumbers([3, hashString(v)]);
  if (Array.isArray(v)) return hashNumbers([5, v.length, ...v.map(valueHash)]);
  const o = v as Record<string, unknown>;
  if (Object.keys(o).length === 3 && typeof o.x === 'number')
    return hashNumbers([4, o.x, o.y as number, o.z as number]);
  return hashNumbers([
    6,
    ...Object.keys(o)
      .filter((k) => o[k] !== undefined)
      .sort()
      .flatMap((k) => [hashString(k), valueHash(o[k])]),
  ]);
}

for (const name of [
  'scattergun',
  'shotgun_primary',
  'shotgun_soldier',
  'shotgun_hwg',
  'shotgun_pyro',
  'pistol',
  'pistol_scout',
  'smg',
  'syringegun_medic',
  'rocketlauncher',
  'grenadelauncher',
  'revolver',
  'pipebomblauncher',
  'bat',
  'shovel',
  'fireaxe',
  'club',
  'bonesaw',
  'bottle',
  'fists',
  'knife',
  'wrench',
  'minigun',
  'sniperrifle',
  'medigun',
  'invis',
  'pda_spy',
  'flamethrower',
])
  registerWeapon(`tf_weapon_${name}`, STOCK_WEAPON_FACTORIES[`tf_weapon_${name}`]!);
registerBuildings();

const debug = (process.env.DEBUG ?? '').split(',').map(Number);
const BUTTONS = [1, 2, 4, 8, 16, 512, 1024, 2048, 8192];

function run(seed: number) {
  const r = rng(seed * 577 + 11);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const arena = 512 + 64 * (seed % 3);
  const boxes = [
    [-arena, -arena, -64, arena, arena, 0],
    [-arena - 64, -arena, 0, -arena, arena, 512],
    [arena, -arena, 0, arena + 64, arena, 512],
    [-arena, -arena - 64, 0, arena, -arena, 512],
    [-arena, arena, 0, arena, arena + 64, 512],
    [-64, -64, 0, 64, 64, 40],
    [160, 160, 0, 240, 240, 160],
  ];
  const spawns: number[][] = [];
  for (let i = 0; i < 8; i++)
    spawns.push([
      (i % 2 ? 1 : -1) * int(200, arena - 40),
      int(-arena + 40, arena - 40),
      int(1, 100),
      int(-180, 180),
      i % 2 ? 3 : 2,
    ]);
  const volumes: { kv: [string, string][]; size: number[] | null }[] = [];
  const at = () => `${int(-arena + 100, arena - 100)} ${int(-arena + 100, arena - 100)} 0`;
  const add = (cls: string, kv: Record<string, string>, size: number[] | null) =>
    volumes.push({ kv: [['classname', cls], ...Object.entries(kv)], size });
  if (seed % 2 === 0) {
    add(
      'func_nobuild',
      { origin: at(), targetname: 'nobuild', DestroyBuildings: '1', AllowDispenser: pick(['0', '1']) },
      [-120, -120, 0, 120, 120, 100],
    );
    add('trigger_hurt', { origin: at(), spawnflags: '1', damage: '10' }, [-80, -80, 0, 80, 80, 80]);
  }
  const world = new GameWorld({
    collision: new BoxWorld(
      boxes.map(([a, b, c, d, e, f]) => boxBrush({ x: a!, y: b!, z: c! }, { x: d!, y: e!, z: f! })),
    ),
    entities: [
      new BspEntity([['classname', 'worldspawn']]),
      ...spawns.map(
        ([x, y, z, yaw, team]) =>
          new BspEntity([
            ['classname', 'info_player_teamspawn'],
            ['origin', `${x} ${y} ${z}`],
            ['angles', `0 ${yaw} 0`],
            ['TeamNum', `${team}`],
          ]),
      ),
      ...volumes.map((v) => new BspEntity(v.kv)),
    ],
    options: {
      seed: seed * 131,
      rules: { preroundTime: 1, respawnWaveTime: 2, instantRespawn: true },
    },
  });
  const all = () =>
    (world as unknown as { entities: (import('../../../../lib/tf2-game/sim/entity').Entity | undefined)[] }).entities;
  volumes.forEach((v, i) => {
    const e = all()[33 + spawns.length + i]!;
    if (v.size) {
      const [a, b, c, d, e2, f] = v.size;
      e.setSize({ x: a!, y: b!, z: c! }, { x: d!, y: e2!, z: f! });
    }
  });

  const classes = [9, 9, 8, 8, pick([3, 4]), pick([3, 6]), 9, 8];
  const count = classes.length;
  const joins: number[][] = [];
  const players: Player[] = [];
  for (let i = 0; i < count; i++) {
    const team = [2, 3, 2, 3, 2, 3, 3, 2][i]!;
    joins.push([team, classes[i]!]);
    const p = world.addPlayer(`p${i}`, { bot: false });
    p.requestTeam(team);
    p.requestClass(classes[i]!);
    players.push(p);
  }

  const held = players.map(() => ({ buttons: 0, fwd: 0, side: 0, yaw: 0, pitch: 0, aim: -1, lock: 0 }));
  const ticks: unknown[] = [];
  const hashes: number[] = [];
  const stats: Record<string, number> = {};
  for (let t = 0; t < 2400; t++) {
    const pokes: number[][] = [];
    const buildings = () => objectsOf(world).filter((o) => !o.removed);
    for (let a = 0; a < count; a++) {
      const p = players[a]!;
      if (p.playerClass === 9) {
        if (held[a]!.lock === 0 && r() < 0.02) pokes.push([0, a, pick([0, 1, 1, 1, 2, 2]), int(0, 1)]);
        if (r() < 0.002) pokes.push([1, a, int(0, 2), int(0, 1)]);
        if (r() < 0.01) pokes.push([2, a]);
        if (held[a]!.lock === 0 && r() < 0.01) pokes.push([3, a, pick([0, 1, 2, 2, 2, 3])]);
      } else if (p.playerClass === 8) {
        if (r() < 0.04) pokes.push([0, a, 3, 0]);
      }
      const list = buildings();
      if (list.length && r() < 0.012) {
        const o = pick(list);
        pokes.push([
          4,
          a,
          Math.round(o.origin.x + int(-70, 70)),
          Math.round(o.origin.y + int(-70, 70)),
          Math.round(o.origin.z + 1),
        ]);
      }
      if (list.length && r() < 0.008) {
        const o = pick(list);
        if (o.objectType === 1)
          pokes.push([4, a, Math.round(o.origin.x), Math.round(o.origin.y), Math.round(o.origin.z + 14)]);
      }
      // A spell of work: an Engineer beside one of his own, wrench out, hitting it or picking it up.
      if (p.playerClass === 9 && p.alive && held[a]!.lock === 0 && r() < 0.012) {
        const own = list.filter((o) => o.builder === p.id && !o.placing && !o.carried);
        if (own.length) {
          const o = pick(own);
          pokes.push([
            4,
            a,
            Math.round(o.origin.x + pick([-60, 60])),
            Math.round(o.origin.y + int(-15, 15)),
            Math.round(o.origin.z + 1),
          ]);
          pokes.push([2, a]);
          pokes.push([3, a, 2]);
          held[a]!.aim = o.id;
          held[a]!.lock = int(100, 500);
          held[a]!.buttons = r() < 0.15 ? 2048 : 1;
          held[a]!.fwd = held[a]!.side = 0;
        }
      }
      // Someone stands still on a teleporter entrance.
      if (held[a]!.lock === 0 && r() < 0.01) {
        const pads = list.filter(
          (o) => o.objectType === 1 && o.objectMode === 0 && !o.placing && !o.building && !o.carried,
        );
        if (pads.length) {
          const o = pick(pads);
          pokes.push([4, a, Math.round(o.origin.x), Math.round(o.origin.y), Math.round(o.origin.z + 14)]);
          held[a]!.lock = int(60, 300);
          held[a]!.buttons = 0;
          held[a]!.fwd = held[a]!.side = 0;
          held[a]!.aim = -1;
        }
      }
      if (r() < 0.002) pokes.push([5, a, int(0, count - 1), int(20, 200)]);
      if (list.length && r() < 0.003) pokes.push([6, a, int(0, 31), int(5, 120)]);
      if (r() < 0.0004) pokes.push([7, a, pick([9, 9, 8, 3])]);
      if (r() < 0.00015) pokes.push([8, a, pick([2, 3])]);
    }
    if (seed % 2 === 0 && r() < 0.002) pokes.push([9, int(0, 1)]);
    for (const k of pokes) {
      const p = players[k[1]!]!;
      if (k[0] === 0 || k[0] === 1) {
        if (p.alive)
          handleBuildCommand(p, { action: k[0] === 0 ? 'build' : 'destroy', objectType: k[2]!, objectMode: k[3]! });
      } else if (k[0] === 2) p.ammo[3] = 200;
      else if (k[0] === 3) p.switchToSlot(k[2]!);
      else if (k[0] === 4) {
        p.origin.x = k[2]!;
        p.origin.y = k[3]!;
        p.origin.z = k[4]!;
        p.velocity.x = p.velocity.y = p.velocity.z = 0;
      } else if (k[0] === 5 || k[0] === 6) {
        const i = createDamageInfo();
        const from = k[0] === 5 ? players[k[2]!]! : p;
        const list = buildings();
        const victim = k[0] === 5 ? p : list[k[2]! % list.length];
        if (!victim) continue;
        i.attacker = from.id;
        i.inflictor = from.id;
        i.damage = k[3]!;
        i.position.x = from.origin.x;
        i.position.y = from.origin.y;
        i.position.z = from.origin.z;
        world.applyDamage(victim, i);
      } else if (k[0] === 7) p.requestClass(k[2]!);
      else if (k[0] === 8) p.requestTeam(k[2]!);
      else {
        const zone = world.findAllByName('nobuild')[0];
        zone?.acceptInput(k[1] ? 'SetActive' : 'SetInactive', '', null, null);
      }
    }

    const cmds: number[][] = [];
    players.forEach((p, i) => {
      const h = held[i]!;
      const list = buildings();
      if (h.lock > 0) h.lock--;
      if (h.lock === 0 && r() < 0.05) {
        h.buttons = 0;
        for (const bit of BUTTONS) if (r() < 0.04) h.buttons |= bit;
        if (r() < 0.55) h.buttons |= 1;
        if (r() < 0.12) h.buttons |= 2048;
        h.fwd = pick([-450, 0, 0, 0, 450]);
        h.side = pick([-450, 0, 0, 0, 450]);
      }
      if (h.lock === 0 && r() < 0.04) {
        // Aim at a building: one's own for the Engineer, an enemy's for the rest.
        const mine = p.playerClass === 9;
        const of = list.filter((o) => (o.team === p.team) === mine);
        h.aim = of.length && r() < 0.75 ? pick(of).id : -1;
        if (h.aim < 0) {
          h.yaw = int(-180, 180);
          h.pitch = int(-20, 45);
        }
      }
      const aimed = list.find((o) => o.id === h.aim);
      if (aimed) {
        const dx = aimed.origin.x - p.origin.x;
        const dy = aimed.origin.y - p.origin.y;
        const dz = aimed.origin.z + (aimed.mins.z + aimed.maxs.z) / 2 - (p.origin.z + p.move.viewOffsetZ);
        h.yaw = Math.round((Math.atan2(dy, dx) * 180) / Math.PI);
        h.pitch = Math.round((-Math.atan2(dz, Math.hypot(dx, dy)) * 180) / Math.PI);
      }
      const c = [i, h.pitch, h.yaw, h.fwd, h.side, h.buttons, 0, int(0, 1 << 30), t - int(0, 3)];
      cmds.push(c);
      world.queueCommand(p.id, {
        commandNumber: t,
        tickCount: c[8]!,
        viewAngles: { x: c[1]!, y: c[2]!, z: 0 },
        forwardMove: c[3]!,
        sideMove: c[4]!,
        upMove: 0,
        buttons: c[5]!,
        weaponSelect: 0,
        randomSeed: c[7]!,
      });
    });
    world.step();

    const state: [string, number][] = [];
    for (const p of players) {
      const rec: Record<string, unknown> = {};
      p.writeNet(rec as never);
      for (const f of NET_PLAYER.fields) state.push([`${p.id}.${f.name}`, num(rec[f.name])]);
      state.push([`${p.id}.core.health`, p.health], [`${p.id}.stats`, hashNumbers(Object.values(p.stats))]);
      for (const w of p.weapons) {
        if (!w) continue;
        const wr: Record<string, unknown> = {};
        w.writeNet(wr as never);
        for (const f of NET_WEAPON.fields) state.push([`${p.id}.w${w.slot}.${f.name}`, num(wr[f.name])]);
      }
    }
    for (const e of all()) {
      if (!e || e.removed || e.id <= 32) continue;
      const schema = e.netSchema();
      const building = e.isBaseObject();
      if (!building && !(e instanceof BaseProjectile) && e.classname !== 'tf_ammo_pack') continue;
      const rec: Record<string, unknown> = {};
      e.writeNet(rec as never);
      for (const f of schema!.fields) state.push([`${e.classname}${e.id}.${f.name}`, num(rec[f.name])]);
      state.push(
        [`${e.id}.x`, e.origin.x],
        [`${e.id}.y`, e.origin.y],
        [`${e.id}.z`, e.origin.z],
        [`${e.id}.vx`, e.velocity.x],
        [`${e.id}.yaw`, e.angles.y],
        [`${e.id}.health`, e.health],
        [`${e.id}.think`, e.nextThink],
        [`${e.id}.solid`, e.solid],
      );
      if (building) stats[e.classname] = (stats[e.classname] ?? 0) + 1;
      if (building && !(e as unknown as { building: boolean }).building) {
        const o = e as unknown as { level: number; sapped: boolean; carried: boolean };
        stats.built = (stats.built ?? 0) + 1;
        if (o.level > 1) stats.upgraded = (stats.upgraded ?? 0) + 1;
        if (o.sapped) stats.sapped = (stats.sapped ?? 0) + 1;
        if (o.carried) stats.carried = (stats.carried ?? 0) + 1;
      }
    }
    state.push(['rules', world.rules.state]);
    for (const [k, e] of world.drainEvents().entries()) {
      const ev = e as unknown as Record<string, unknown>;
      if (e.type === 'object') stats[`object.${ev.kind}`] = (stats[`object.${ev.kind}`] ?? 0) + 1;
      if (e.type === 'sound' && ev.name === 'Building_Teleporter.Receive')
        stats.teleported = (stats.teleported ?? 0) + 1;
      state.push([
        `event${k}.${e.type}`,
        e.type === 'sound'
          ? valueHash({ name: ev.name, entity: ev.entity ?? 0, pos: ev.pos, volume: ev.volume, notTo: ev.notTo })
          : valueHash(ev),
      ]);
    }
    if (debug[0] === seed && debug[1] === t) console.error(JSON.stringify(state));
    ticks.push([pokes, cmds]);
    hashes.push(hashNumbers(state.map((s) => s[1])));
  }
  console.error(`run ${seed}`, JSON.stringify(stats));
  return { seed: seed * 131, boxes, spawns, volumes, joins, ticks, hashes };
}

writeFixture(process.argv[2]!, { runs: Array.from({ length: Number(process.env.RUNS ?? 6) }, (_, i) => run(i + 1)) });
