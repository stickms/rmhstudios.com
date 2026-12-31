/**
 * Records the TypeScript `GameWorld` running players among doors, moving and turning brushes, switched brushes,
 * triggers with brush models and pickups, for `tests/movers_traces.rs`. Run with
 * `web-rs/crates/source-sim/traces/run.sh movers`; `DEBUG=seed,tick` prints a tick.
 */
import { BspEntity } from '../../../../lib/tf2-game/formats/keyvalues';
import '../../../../lib/tf2-game/sim/entities';
import { GameWorld } from '../../../../lib/tf2-game/sim/world';
import type { Entity } from '../../../../lib/tf2-game/sim/entity';
import type { Player } from '../../../../lib/tf2-game/sim/player';
import { registerWeapon } from '../../../../lib/tf2-game/sim/weapon-api';
import { STOCK_WEAPON_FACTORIES } from '../../../../lib/tf2-game/sim/weapons';
import { BrushWorld } from './brush-world';
import { hashNumbers, hashString, rng, writeFixture } from './record';

// The weapons that are in Rust (`game::weapons::stock_kind`).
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
type Kv = [string, string][];

const INPUTS: Record<string, string[]> = {
  func_door: ['Open', 'Close', 'Toggle', 'Lock', 'Unlock', 'SetSpeed', 'SetToggleState'],
  func_water: ['Open', 'Close'],
  func_door_rotating: ['Open', 'Close', 'Toggle', 'Lock', 'Unlock'],
  func_movelinear: ['Open', 'Close', 'SetPosition', 'SetSpeed'],
  func_rotating: ['Start', 'Stop', 'Toggle', 'SetSpeed', 'Reverse', 'StartForward', 'StartBackward'],
  func_brush: ['TurnOn', 'TurnOff', 'Toggle', 'Enable', 'Disable'],
  func_wall_toggle: ['Toggle'],
  func_areaportal: ['Open', 'Close', 'Toggle'],
  trigger_multiple: ['Enable', 'Disable', 'Toggle', 'TouchTest'],
  trigger_hurt: ['Enable', 'Disable', 'SetDamage'],
  trigger_push: ['Toggle'],
  func_respawnroom: ['SetActive', 'SetInactive', 'ToggleActive', 'SetTeam', 'RoundActivate'],
  func_respawnroomvisualizer: ['SetSolid', 'Toggle', 'RoundActivate'],
  func_regenerate: ['Toggle'],
};

function run(seed: number) {
  const r = rng(seed * 7919 + 11);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const A = 512;
  const boxes = [
    [-A, -A, -64, A, A, 0],
    [-A - 64, -A, 0, -A, A, 512],
    [A, -A, 0, A + 64, A, 512],
    [-A, -A - 64, 0, A, -A, 512],
    [-A, A, 0, A, A + 64, 512],
  ];
  const models: number[][] = [];
  const entities: Kv[] = [[['classname', 'worldspawn']]];
  const add = (cls: string, kv: Record<string, string>) => entities.push([['classname', cls], ...Object.entries(kv)]);
  for (let i = 0; i < 8; i++) {
    add('info_player_teamspawn', {
      origin: `${int(-440, 440)} ${int(-440, 440)} ${int(1, 100)}`,
      angles: `0 ${int(-180, 180)} 0`,
      TeamNum: `${i % 2 ? 3 : 2}`,
    });
  }
  /** A brush model in the arena; `local` puts its bounds round the returned origin. */
  const model = (w: number, d: number, h: number, local = false) => {
    const x = int(-400, 400 - w);
    const y = int(-400, 400 - d);
    const z = pick([0, 0, 0, 16]);
    models.push(local ? [-w / 2, -d / 2, 0, w / 2, d / 2, h] : [x, y, z, x + w, y + d, z + h]);
    return { model: `*${models.length}`, ...(local ? { origin: `${x} ${y} ${z}` } : {}) };
  };
  const names = ['d0', 'd1', 'pair', 'pair', 'lift', 'spin', 'brush', 'wall'];
  const flags = () => `${pick([0, 0, 0, 1, 4, 8, 16, 32, 1024, 2048, 4096])}`;
  const wire = () => ({
    OnOpen: `${pick(names)},${pick(['Open', 'Close', 'Toggle'])},,${pick([0, 0.5])},-1`,
    OnFullyClosed: `count,Add,1,0,-1`,
    OnFullyOpen: `count,Add,100,0,-1`,
    OnBlockedClosing: `count,Add,10000,0,-1`,
  });
  for (let i = 0; i < 4; i++)
    add(pick(['func_door', 'func_door', 'func_water']), {
      targetname: names[i]!,
      ...model(int(32, 160), int(16, 160), int(64, 160)),
      spawnflags: flags(),
      speed: pick(['0', '60', '200', '600']),
      wait: pick(['-1', '0', '1', '3']),
      lip: pick(['0', '8']),
      dmg: pick(['0', '0', '30']),
      forceclosed: pick(['0', '0', '1']),
      spawnpos: pick(['0', '0', '1']),
      ignoredebris: pick(['0', '1']),
      movedir: pick(['0 0 0', '-90 0 0', '0 90 0', '90 0 0']),
      ...wire(),
    });
  add('func_door_rotating', {
    targetname: 'd0',
    ...model(128, 16, 120, true),
    spawnflags: `${pick([0, 1, 2, 16, 64, 128, 32])}`,
    distance: pick(['90', '45', '200']),
    speed: pick(['90', '300']),
    wait: pick(['-1', '1']),
    ...wire(),
  });
  add('func_movelinear', {
    targetname: 'lift',
    ...model(int(96, 200), int(96, 200), int(16, 64)),
    movedir: pick(['-90 0 0', '0 180 0']),
    movedistance: pick(['0', '96']),
    startposition: pick(['0', '0.5', '1']),
    speed: pick(['50', '150']),
    blockdamage: pick(['0', '20']),
    startsound: pick(['', 'Lift.Start']),
    stopsound: pick(['', 'Lift.Stop']),
    ...wire(),
  });
  add('func_rotating', {
    targetname: 'spin',
    ...model(int(64, 200), int(16, 64), int(16, 80), true),
    spawnflags: `${pick([0, 1, 1, 3, 5, 9, 65])}`,
    maxspeed: pick(['30', '-90', '200']),
    dmg: pick(['0', '5']),
  });
  add('func_brush', {
    targetname: 'brush',
    ...model(96, 96, 96),
    Solidity: pick(['0', '1', '2']),
    StartDisabled: pick(['0', '1']),
  });
  add('func_wall_toggle', { targetname: 'wall', ...model(96, 32, 96), spawnflags: pick(['0', '1']) });
  add('func_areaportal', {
    targetname: 'portal',
    target: pick(['d0', 'pair']),
    portalnumber: '3',
    startopen: pick(['0', '1']),
  });
  add('math_counter', { targetname: 'count' });
  add('info_target', { targetname: 'dest', origin: '100 100 8', angles: '0 45 0' });
  const touched = {
    OnStartTouch: `${pick(names)},Open,,0,-1`,
    OnEndTouchAll: `${pick(names)},Close,,0.2,-1`,
  };
  for (let i = 0; i < 2; i++)
    add('trigger_multiple', {
      ...model(160, 160, 100),
      spawnflags: '1',
      wait: pick(['0', '2']),
      ...touched,
      OnTrigger: `count,Add,5,0,-1`,
    });
  add('trigger_hurt', {
    ...model(120, 120, 60),
    spawnflags: '1',
    damage: pick(['10', '60', '-10']),
    OnHurtPlayer: 'count,Add,1000,0,-1',
  });
  add('trigger_push', { ...model(100, 100, 80), spawnflags: '1', pushdir: pick(['0 90 0', '-60 0 0']), speed: '400' });
  add('trigger_teleport', { ...model(64, 64, 64), spawnflags: '1', target: 'dest' });
  add('trigger_once', { ...model(100, 100, 100), spawnflags: '1', ...touched });
  for (const team of ['2', '3']) {
    add('func_respawnroom', { targetname: `room${team}`, ...model(200, 200, 150), TeamNum: team });
    add('func_respawnroomvisualizer', {
      respawnroomname: `room${team}`,
      ...model(64, 32, 120),
      solid_to_enemies: '1',
      StartDisabled: pick(['0', '1']),
    });
  }
  add('func_regenerate', { ...model(150, 150, 100), TeamNum: pick(['0', '2', '3']) });
  add('func_nobuild', { ...model(80, 80, 80) });
  for (const what of ['healthkit_small', 'ammopack_medium'])
    add(`item_${what}`, { origin: `${int(-400, 400)} ${int(-400, 400)} 0` });

  const collision = new BrushWorld(boxes, models);
  const world = new GameWorld({
    map: { collision, entities: entities.map((kv) => new BspEntity(kv)) } as never,
    options: { seed: seed * 131, rules: { preroundTime: 1, respawnWaveTime: 2, instantRespawn: true } },
  });
  const all = () => (world as unknown as { entities: (Entity | undefined)[] }).entities;

  const count = 6;
  const joins: number[][] = [];
  const players: Player[] = [];
  for (let i = 0; i < count; i++) {
    const team = i % 2 ? 3 : 2;
    const cls = int(1, 9);
    joins.push([team, cls]);
    const p = world.addPlayer(`p${i}`);
    p.requestTeam(team);
    p.requestClass(cls);
    players.push(p);
  }
  const held = players.map(() => ({ buttons: 0, fwd: 0, yaw: 0, to: -1 }));
  const movers = () => all().filter((e): e is Entity => !!e && !e.removed && e.bspModel > 0);
  const ticks: unknown[] = [];
  const hashes: number[] = [];
  for (let t = 0; t < 1500; t++) {
    const pokes: [number, string, string, number][] = [];
    while (r() < 0.06) {
      const targets = all().filter((e): e is Entity => !!e && !e.removed && INPUTS[e.classname] !== undefined);
      const e = pick(targets);
      const input = r() < 0.01 ? 'Kill' : pick(INPUTS[e.classname]!);
      const value = `${pick(['0', '1', '0.5', '2', '3', '120'])}`;
      const by = r() < 0.5 ? int(0, count - 1) : -1;
      pokes.push([e.id, input, value, by]);
      e.acceptInput(input, value, by < 0 ? null : players[by]!, null);
    }
    const cmds: number[][] = [];
    players.forEach((p, i) => {
      const h = held[i]!;
      if (r() < 0.02) h.to = pick(movers()).id;
      if (r() < 0.06) {
        h.buttons = (r() < 0.15 ? 2 : 0) | (r() < 0.1 ? 4 : 0) | (r() < 0.2 ? 1 : 0);
        h.fwd = pick([450, 450, 450, 0, -450]);
        h.yaw = int(-180, 180);
      }
      const target = h.to >= 0 ? all()[h.to] : undefined;
      if (target && !target.removed && r() < 0.6) {
        const x = target.origin.x + (target.mins.x + target.maxs.x) * 0.5;
        const y = target.origin.y + (target.mins.y + target.maxs.y) * 0.5;
        h.yaw = Math.round((Math.atan2(y - p.origin.y, x - p.origin.x) * 180) / Math.PI);
      }
      cmds.push([i, h.yaw, h.fwd, h.buttons]);
      world.queueCommand(p.id, {
        commandNumber: t,
        tickCount: t,
        viewAngles: { x: 0, y: h.yaw, z: 0 },
        forwardMove: h.fwd,
        sideMove: 0,
        upMove: 0,
        buttons: h.buttons,
        weaponSelect: 0,
        randomSeed: t,
      });
    });
    world.step();

    const state: [string, number][] = [];
    for (const p of players)
      for (const [n, v] of Object.entries({
        x: p.origin.x,
        y: p.origin.y,
        z: p.origin.z,
        vx: p.velocity.x,
        vy: p.velocity.y,
        vz: p.velocity.z,
        health: p.health,
        flags: p.flags,
        ground: p.move.groundEntity,
        rooms: p.respawnTouchCount,
        own: p.ownRespawnRoomCount,
        regen: p.nextRegenTime,
        life: p.lifeState,
      }))
        state.push([`p${p.id}.${n}`, v as number]);
    for (const e of all()) {
      if (!e || e.removed || e.id <= 33 - 1) continue;
      const x = e as unknown as Record<string, unknown>;
      for (const [n, v] of Object.entries({
        x: e.origin.x,
        y: e.origin.y,
        z: e.origin.z,
        ax: e.angles.x,
        ay: e.angles.y,
        az: e.angles.z,
        effects: e.effects,
        solid: e.solidFlags,
        think: e.nextThink,
        toggle: (x.toggleState as number) ?? 0,
        open: +((x.open as boolean) ?? 0),
        value: e.classname === 'math_counter' ? (x.value as number) : 0,
      }))
        state.push([`e${e.id}.${n}`, v]);
    }
    for (const [k, e] of world.drainEvents().entries()) {
      const ev = e as unknown as Record<string, unknown>;
      const what = e.type === 'sound' ? `${ev.name} ${ev.entity ?? 0} ${ev.stop ? 1 : 0}` : '';
      state.push([`event${k}.${e.type}`, hashString(`${e.type} ${what}`)]);
    }
    if (debug[0] === seed && debug[1] === t) console.error(JSON.stringify(state));
    ticks.push([pokes, cmds]);
    hashes.push(hashNumbers(state.map((s) => s[1])));
  }
  return { seed: seed * 131, boxes, models, entities, joins, ticks, hashes };
}

writeFixture(process.argv[2]!, { runs: Array.from({ length: Number(process.env.RUNS ?? 8) }, (_, i) => run(i + 1)) });
