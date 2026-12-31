/**
 * Records the TypeScript `GameWorld` running players with stock loadouts (movement, the weapon base,
 * damage, death, healing, afterburn, respawning) for `tests/players_traces.rs`. The weapons that are in Rust are
 * registered (the rest stay `StubWeapon`s). Run with `web-rs/crates/source-sim/traces/run.sh players`; `DEBUG=seed,tick` prints a tick.
 */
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

const DMG = [
  0,
  2,
  8,
  64,
  128,
  1 << 29,
  2 | (1 << 21),
  64 | (1 << 21),
  8 | (1 << 24),
  2 | (1 << 20),
  64 | (1 << 18),
  1 << 11,
];
const WEAPON_IDS = [0, 16, 17, 18, 22, 23, 24, 41, 61];
const CONDS = [27, 29, 123, 5, 7, 11, 16, 19, 20, 22, 24, 26, 30, 32, 33, 46, 48, 52, 56, 58, 60, 61, 81, 123, 125];
const BUTTONS = [1, 2, 4, 8, 16, 512, 1024, 2048, 8192];

// The weapons that are in Rust (`game::weapons::stock_kind`); the rest stay `StubWeapon`s in both.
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

const debug = (process.env.DEBUG ?? '').split(',').map(Number);

function run(seed: number) {
  const r = rng(seed * 977 + 3);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const arena = 384 + 64 * (seed % 3);
  const boxes = [
    [-arena, -arena, -64, arena, arena, 0],
    [-arena - 64, -arena, 0, -arena, arena, 512],
    [arena, -arena, 0, arena + 64, arena, 512],
    [-arena, -arena - 64, 0, arena, -arena, 512],
    [-arena, arena, 0, arena, arena + 64, 512],
    [-64, -64, 0, 64, 64, 40],
    [96, 96, 0, 200, 200, 160],
  ];
  const spawns: number[][] = [];
  for (let i = 0; i < 8; i++)
    spawns.push([
      (i % 2 ? 1 : -1) * int(120, arena - 40),
      int(-arena + 40, arena - 40),
      int(1, 400),
      int(-180, 180),
      i % 2 ? 3 : 2,
    ]);
  // The later runs add triggers, filters and pickups, sized after the world is made (there are no brush models).
  const volumes: { kv: [string, string][]; size: number[] | null }[] = [];
  if (seed > 8) {
    const at = () => `${int(-arena + 60, arena - 60)} ${int(-arena + 60, arena - 60)} ${pick([0, 0, 0, 40, 160])}`;
    const box = () => {
      const w = int(40, 180),
        d = int(40, 180),
        h = int(48, 200);
      return [-w, -d, 0, w, d, h];
    };
    const add = (cls: string, kv: Record<string, string>, size: number[] | null) =>
      volumes.push({ kv: [['classname', cls], ...Object.entries(kv)], size });
    add('math_counter', { targetname: 'count' }, null);
    add('math_counter', { targetname: 'other' }, null);
    add('filter_activator_tfteam', { targetname: 'red', TeamNum: '2' }, null);
    add('filter_activator_tfteam', { targetname: 'blue', TeamNum: '3', Negated: '0' }, null);
    add('filter_activator_class', { targetname: 'isplayer', filterclass: 'player' }, null);
    add('filter_multi', { targetname: 'both', FilterType: `${seed % 2}`, Filter01: 'red', Filter02: 'isplayer' }, null);
    add('info_target', { targetname: 'dest', origin: at(), angles: '0 90 0' }, null);
    add('info_target', { targetname: 'mark', origin: at() }, null);
    const wired = {
      OnStartTouch: 'count,Add,1,0,-1',
      OnEndTouch: 'count,Add,100,0.1,-1',
      OnStartTouchAll: 'other,Add,1,0,-1',
      OnEndTouchAll: 'other,Add,1000,0,-1',
    };
    for (let i = 0; i < 2; i++)
      add(
        'trigger_multiple',
        {
          origin: at(),
          spawnflags: pick(['1', '64', '4097']),
          wait: pick(['0', '1', '-1']),
          filtername: pick(['', 'red', 'both']),
          ...wired,
          OnTrigger: 'count,Add,10,0,-1',
        },
        box(),
      );
    add('trigger_once', { origin: at(), spawnflags: '1', ...wired, OnTrigger: 'other,Add,5,0,-1' }, box());
    for (let i = 0; i < 2; i++)
      add(
        'trigger_hurt',
        {
          origin: at(),
          spawnflags: pick(['1', '64', '9']),
          damage: pick(['10', '40', '-20', '200']),
          damagetype: pick(['0', '8', '32']),
          damagemodel: pick(['0', '1']),
          damagecap: '80',
          filtername: pick(['', 'blue']),
          OnHurtPlayer: 'count,Add,1000,0,-1',
        },
        box(),
      );
    add(
      'trigger_push',
      {
        origin: at(),
        spawnflags: pick(['1', '1', '129', '64']),
        pushdir: pick(['0 90 0', '-90 0 0', '-45 180 0']),
        speed: pick(['0', '300', '900']),
      },
      box(),
    );
    add(
      'trigger_teleport',
      {
        origin: at(),
        spawnflags: pick(['1', '33']),
        target: 'dest',
        landmark: pick(['', 'mark']),
        filtername: pick(['', 'red']),
      },
      box(),
    );
    for (const team of ['2', '3'])
      add('func_respawnroom', { origin: at(), TeamNum: pick([team, team, '0']), ...wired }, box());
    add('func_regenerate', { origin: at(), TeamNum: pick(['0', '2', '3']) }, box());
    add('func_nobuild', { origin: at() }, box());
    for (const size of ['small', 'medium', 'full']) {
      for (const what of ['healthkit', 'ammopack'])
        add(
          `item_${what}_${size}`,
          {
            origin: at(),
            TeamNum: pick(['0', '0', '2']),
            OnPlayerTouch: 'count,Add,1,0,-1',
            ...(r() < 0.3 ? { spawnflags: `${1 << 30}` } : {}),
          },
          null,
        );
    }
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
      friendlyFire: seed % 4 === 0,
      rules: { preroundTime: 1, respawnWaveTime: 2, instantRespawn: seed % 2 === 0 },
    },
  });

  const first = (world as unknown as { entities: (import('../../../../lib/tf2-game/sim/entity').Entity | undefined)[] })
    .entities;
  // The map's entities take the slots after the players', in the lump's order.
  volumes.forEach((v, i) => {
    const e = first[33 + spawns.length + i]!;
    if (v.size) {
      const [a, b, c, d, e2, f] = v.size;
      e.setSize({ x: a!, y: b!, z: c! }, { x: d!, y: e2!, z: f! });
    }
  });

  const count = 6;
  const joins: number[][] = [];
  const players: Player[] = [];
  for (let i = 0; i < count; i++) {
    const team = i % 2 ? 3 : 2;
    const cls = seed <= 2 ? ((i + (seed - 1) * 3) % 9) + 1 : int(1, 9);
    const bot = r() < 0.3;
    const lerp = int(0, 4);
    const latency = int(0, 30) / 100;
    joins.push([team, cls, +bot, lerp, latency]);
    const p = world.addPlayer(`p${i}`, { bot });
    p.lerpTicks = lerp;
    p.latency = latency;
    p.requestTeam(team);
    p.requestClass(cls);
    players.push(p);
  }

  const held = players.map(() => ({ buttons: 0, fwd: 0, side: 0, yaw: 0, pitch: 0 }));
  const ticks: unknown[] = [];
  const hashes: number[] = [];
  for (let t = 0; t < 1400; t++) {
    const pokes: number[][] = [];
    while (r() < 0.12) {
      const a = int(0, count - 1);
      const b = int(0, count - 1);
      const kind = int(0, 15);
      let poke: number[];
      if (kind <= 4) {
        const self = r() < 0.2;
        poke = [
          0,
          a,
          self ? a : b,
          pick(DMG),
          int(1, 90),
          pick(WEAPON_IDS),
          pick([0, 0, 0, 1, 2, 8]),
          r() < 0.08 ? 2 : r() < 0.08 ? 1 : 0,
        ];
        const i = createDamageInfo();
        i.attacker = players[poke[2]!]!.id;
        i.inflictor = i.attacker;
        i.damageType = poke[3]!;
        i.damage = poke[4]!;
        i.weaponId = poke[5]!;
        i.customKill = poke[6]!;
        i.critType = poke[7] as 0;
        const o = players[poke[2]!]!.origin;
        i.position.x = o.x;
        i.position.y = o.y;
        i.position.z = o.z;
        const w = players[poke[2]!]!.activeWeapon();
        poke.push(w && r() < 0.6 ? w.defindex : -1);
        i.weaponDefIndex = poke[8]!;
        world.applyDamage(players[a]!, i);
      } else if (kind === 5) {
        poke = [1, a, pick(CONDS), pick([1, 2, 5, -1]), b];
        players[a]!.cond.add(poke[2]!, poke[3]!, players[b]!.id);
      } else if (kind === 6) {
        poke = [2, a, b, int(6, 40), +(r() < 0.3), +(r() < 0.3)];
        if (poke[5]) players[a]!.removeHealer(players[b]!.id);
        else players[a]!.addHealer(players[b]!.id, poke[3]!, 1.5, !!poke[4]);
        players[b]!.healTarget = poke[5] ? 0 : players[a]!.id;
      } else if (kind === 7) {
        poke = [3, a, int(1, 9)];
        players[a]!.requestClass(poke[2]!);
      } else if (kind === 8) {
        if (r() < 0.6) continue;
        poke = [4, a, r() < 0.1 ? 1 : pick([2, 3]), +(r() < 0.5)];
        if (poke[3]) players[a]!.commitSuicide(r() < 0.5 && false);
        else players[a]!.requestTeam(poke[2]!);
      } else if (kind === 9) {
        poke = [5, a, +(r() < 0.5)];
        players[a]!.regenerate(!!poke[2]);
      } else if (kind === 10) {
        const o = players[a]!.origin;
        poke = [
          6,
          b,
          o.x + int(-60, 60),
          o.y + int(-60, 60),
          o.z + int(-10, 40),
          int(20, 120),
          int(60, 180),
          pick([0, 100]),
          pick([64, 64 | (1 << 21), 64 | (1 << 18)]),
        ];
        const i = createDamageInfo();
        i.attacker = players[b]!.id;
        i.inflictor = i.attacker;
        i.damage = poke[5]!;
        i.damageType = poke[8]!;
        i.weaponId = 22;
        const rd = createRadiusDamageInfo(i, { x: poke[2]!, y: poke[3]!, z: poke[4]! }, poke[6]!);
        rd.rjRadius = poke[7]!;
        world.radiusDamage(rd);
      } else if (kind === 11) {
        poke = [7, a, int(-300, 300), int(-300, 300), int(100, 900)];
        players[a]!.velocity.x = poke[2]!;
        players[a]!.velocity.y = poke[3]!;
        players[a]!.velocity.z = poke[4]!;
      } else if (r() < 0.6) {
        poke = [9, a, int(1, 9), pick([2, 3])];
        requestDisguise(players[a]!, poke[2]!, poke[3]!);
      } else {
        poke = [8, a, int(0, 1)];
        players[a]!.buddha = !!poke[2];
      }
      pokes.push(poke);
    }

    const cmds: number[][] = [];
    players.forEach((p, i) => {
      const h = held[i]!;
      if (r() < 0.08) {
        h.buttons = 0;
        for (const bit of BUTTONS) if (r() < 0.12) h.buttons |= bit;
        if (r() < 0.45) h.buttons |= 1;
        h.fwd = pick([-450, 0, 450, 450]);
        h.side = pick([-450, 0, 0, 450]);
      }
      if (r() < 0.1) {
        h.yaw = int(-180, 180);
        h.pitch = int(-80, 80);
      }
      const other = players[(i + 1 + (t >> 7)) % count]!;
      if (r() < 0.5 && other !== p) {
        const dx = other.origin.x - p.origin.x;
        const dy = other.origin.y - p.origin.y;
        const dz = other.origin.z - p.origin.z;
        h.yaw = Math.round((Math.atan2(dy, dx) * 180) / Math.PI);
        h.pitch = Math.round((-Math.atan2(dz, Math.hypot(dx, dy)) * 180) / Math.PI);
      }
      // Now and then none, or a burst.
      const n = r() < 0.03 ? 0 : r() < 0.02 ? 3 : 1;
      for (let k = 0; k < n; k++) {
        const c = [
          i,
          h.pitch,
          h.yaw,
          h.fwd,
          h.side,
          h.buttons,
          r() < 0.015 ? int(1, 4) : 0,
          int(0, 1 << 30),
          t - int(0, 5),
        ];
        cmds.push(c);
        world.queueCommand(p.id, {
          commandNumber: t,
          tickCount: c[8]!,
          viewAngles: { x: c[1]!, y: c[2]!, z: 0 },
          forwardMove: c[3]!,
          sideMove: c[4]!,
          upMove: 0,
          buttons: c[5]!,
          weaponSelect: c[6]!,
          randomSeed: c[7]!,
        });
      }
    });
    world.step();

    const state: [string, number][] = [];
    for (const p of players) {
      const rec: Record<string, unknown> = {};
      p.writeNet(rec as never);
      for (const f of NET_PLAYER.fields) state.push([`${p.id}.${f.name}`, num(rec[f.name])]);
      state.push(
        [`${p.id}.core.health`, p.health],
        [`${p.id}.core.max`, p.maxHealth],
        [`${p.id}.core.solid`, p.solid],
        [`${p.id}.core.flags`, p.flags],
        [`${p.id}.stats`, hashNumbers(Object.values(p.stats))],
        [`${p.id}.burn`, p.afterburnDuration],
      );
      for (const w of p.weapons) {
        if (!w) continue;
        const wr: Record<string, unknown> = {};
        w.writeNet(wr as never);
        for (const f of NET_WEAPON.fields) state.push([`${p.id}.w${w.slot}.${f.name}`, num(wr[f.name])]);
      }
    }
    for (const e of (world as unknown as { entities: (object | null)[] }).entities) {
      if (!(e instanceof BaseProjectile) || e.removed) continue;
      for (const [n, v] of Object.entries({
        x: e.origin.x,
        y: e.origin.y,
        z: e.origin.z,
        vx: e.velocity.x,
        vy: e.velocity.y,
        vz: e.velocity.z,
        ax: e.angles.x,
        ay: e.angles.y,
        az: e.angles.z,
        damage: e.damage,
        crit: e.critType,
      }))
        state.push([`e${e.id}.${n}`, v as number]);
    }
    for (const e of (
      world as unknown as { entities: (import('../../../../lib/tf2-game/sim/entity').Entity | undefined)[] }
    ).entities) {
      if (e?.classname !== 'env_sniperdot' || e.removed) continue;
      state.push([
        `dot${e.id}`,
        hashNumbers([
          e.origin.x,
          e.origin.y,
          e.origin.z,
          e.angles.x,
          e.angles.y,
          e.angles.z,
          (e as unknown as { chargeStartTime: number }).chargeStartTime,
        ]),
      ]);
    }
    for (const e of (
      world as unknown as { entities: (import('../../../../lib/tf2-game/sim/entity').Entity | undefined)[] }
    ).entities) {
      if (e?.classname !== 'tf_flame_manager' || e.removed) continue;
      const pts = (
        e as unknown as {
          points: { pos: { x: number; y: number; z: number }; vel: { x: number; y: number; z: number } }[];
        }
      ).points;
      state.push([
        `fm${e.id}`,
        hashNumbers([pts.length, ...pts.flatMap((q) => [q.pos.x, q.pos.y, q.pos.z, q.vel.x, q.vel.y, q.vel.z])]),
      ]);
    }
    for (const e of (
      world as unknown as { entities: (import('../../../../lib/tf2-game/sim/entity').Entity | undefined)[] }
    ).entities) {
      if (e?.classname === 'math_counter' && !e.removed)
        state.push([`count${e.id}`, (e as unknown as { value: number }).value]);
      else if (e && !e.removed && /^item_/.test(e.classname)) {
        const p = e as unknown as { respawning: boolean; disabled: boolean };
        state.push([`item${e.id}`, hashNumbers([+p.respawning, +p.disabled, e.effects, e.nextThink])]);
      }
    }
    state.push(['rules', world.rules.state]);
    for (const [k, e] of world.drainEvents().entries()) {
      const ev = e as unknown as Record<string, unknown>;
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
  return {
    seed: seed * 131,
    friendlyFire: seed % 4 === 0,
    instant: seed % 2 === 0,
    boxes,
    spawns,
    volumes,
    joins,
    ticks,
    hashes,
  };
}

writeFixture(process.argv[2]!, { runs: Array.from({ length: Number(process.env.RUNS ?? 14) }, (_, i) => run(i + 1)) });
