/**
 * Records whole matches of the TypeScript's `CsWorld` for `tests/match_traces.rs`: a seeded script plays (buying,
 * shooting, throwing, planting, defusing, dying), and every ten ticks leave one hash of everything the world holds.
 * The script is in the test too, word for word, and reads the world it plays in, so the recording needs no inputs.
 * `RUNS=60 TICKS=6000` records more; `DEBUG=seed,block` prints the ticks of a block.
 */
import { BspEntity } from '../../../../lib/tf2-game/formats/keyvalues';
import { boxBrush } from '../../../../lib/tf2-game/sim/__fixtures__/box-world';
import { ClientSnapshotState, SnapshotEncoder, WorldCapture } from '../../../../lib/tf2-game/net/snapshot';
import { ClientStringKnowledge, ServerStringTable } from '../../../../lib/tf2-game/net/string-table';
import { createDamageInfo } from '../../../../lib/tf2-game/sim/damage';
import {
  NET_CS_AREA,
  NET_CS_C4,
  NET_CS_DROPPED,
  NET_CS_GRENADE,
  NET_CS_PLAYER,
  NET_CS_RULES,
  NET_CS_WEAPON,
} from '../../../../lib/csgo-game/net-schema';
import type { Entity } from '../../../../lib/tf2-game/sim/entity';
import type { NetRecord, NetSchema } from '../../../../lib/tf2-game/sim/net-schema';
import type { CsPlayer } from '../../../../lib/csgo-game/player';
import type { CsWeapon } from '../../../../lib/csgo-game/weapons';
import { CsWorld } from '../../../../lib/csgo-game/world';
import { CsServerConsole } from '../../../../lib/csgo-game/console';
import { CsMatchHost, csScore } from '../../../../lib/csgo-game/server/cs-match-host';
import { csBrushes, csEntities, setupCs } from '../../../../lib/csgo-game/__fixtures__/cs-world';
import { BoxWorld } from '../../../../lib/tf2-game/sim/__fixtures__/box-world';
import { WEAPON_DATA_FIXTURE } from '../../../../lib/csgo-game/data/__fixtures__/weapon-data.fixture';
import { csRadiusDamage, flashPlayers } from '../../../../lib/csgo-game/weapons';
import { hashNumbers, hashString, rng, valueHash, writeFixture } from './record';

setupCs();
const debug = (process.env.DEBUG ?? '').split(',').map(Number);
export const num = (v: unknown): number => (typeof v === 'string' ? hashString(v) : v === undefined ? 0 : Number(v));

const WEAPONS = Object.keys(WEAPON_DATA_FIXTURE.items).filter((n) => n.startsWith('weapon_'));
const ITEMS = [
  'ak47',
  'm4a1',
  'awp',
  'deagle',
  'nova',
  'mac10',
  'mp9',
  'usp',
  'glock',
  'vest',
  'vesthelm',
  'defuser',
  'flash',
  'he',
  'smoke',
  'molotov',
  'incendiary',
  'decoy',
  'nonsense',
  'c4',
];
const MATERIALS = [
  'wood/crate',
  'glass/window',
  'metal/door',
  'concrete/wall',
  'plaster/wall',
  'dirt/ground',
  '',
  'metal/grate',
];
const BUTTONS = [1, 2, 4, 8, 16, 32, 512, 1024, 2048, 8192, 1 << 17];
/** Console lines: a cvar and its value, or a command and its argument. */
const CVARS = [
  ['mp_roundtime', '1'],
  ['mp_freezetime', '1'],
  ['mp_buytime', '6'],
  ['mp_maxrounds', '6'],
  ['mp_startmoney', '2000'],
  ['mp_maxmoney', '12000'],
  ['mp_c4timer', '10'],
  ['mp_round_restart_delay', '0.7'],
  ['mp_buy_anywhere', '1'],
  ['mp_teammates_are_enemies', '0'],
  ['mp_respawn_immunitytime', '1.5'],
  ['mp_timelimit', '1'],
] as const;
const COMMANDS = [
  ['buy', 'ak47'],
  ['buy', 'nothing'],
  ['drop', ''],
  ['bot_kill', 't'],
  ['bot_kill', 'p1'],
  ['god', ''],
  ['impulse', '101'],
  ['impulse', '100'],
  ['give', 'awp'],
  ['give', 'weapon_molotov'],
  ['give', 'rock'],
] as const;
/** The engine's own triggers, in every second match: points that a walking player's box passes over. */
const TRIGGERS: Record<string, string>[] = [
  { classname: 'trigger_hurt', origin: '1200 50 30', spawnflags: '1', damage: '10', damagetype: '32' },
  { classname: 'trigger_hurt', origin: '-900 0 30', spawnflags: '64', damage: '-20' },
  { classname: 'trigger_push', origin: '-1200 -150 30', spawnflags: '1', pushdir: '0 45 0', speed: '300' },
  { classname: 'trigger_push', origin: '1300 -50 30', spawnflags: '1', pushdir: '-90 0 0', speed: '400' },
  { classname: 'trigger_push', origin: '-1300 150 30', spawnflags: '129', pushdir: '-45 0 0', speed: '500' },
  { classname: 'trigger_teleport', origin: '900 0 30', spawnflags: '1', target: 'there' },
  { classname: 'info_target', targetname: 'there', origin: '-200 -650 8', angles: '0 90 0' },
  {
    classname: 'trigger_multiple',
    origin: '1300 150 30',
    spawnflags: '4097',
    wait: '1',
    OnTrigger: '!activator,SetHealth,55,0,-1',
  },
  {
    classname: 'trigger_multiple',
    origin: '-1300 -50 30',
    spawnflags: '1',
    wait: '2',
    OnTrigger: 'door,Kill,,0,-1',
    OnStartTouch: '!activator,AddHealth,3,0,-1',
  },
];
const DMG = [0, 2, 4, 8, 32, 64, 2 | 4096];

function run(seed: number, ticks: number) {
  const r = rng(seed * 977 + 3);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const chance = (p: number) => r() < p;

  const mode = seed % 3 === 0 ? 'dm' : 'de';
  // Half of the matches are quiet, so that rounds last long enough for the bomb.
  const calm = seed % 4 === 1 || seed % 4 === 2;
  const settings = {
    freezeTime: pick([0, 1, 2]),
    buyTime: pick([2, 10]),
    roundTime: pick(calm ? [0.5, 1, 1.5] : [0.1, 0.3, 1]),
    maxRounds: pick([2, 4, 6]),
    c4Timer: pick([3, 6, 20]),
    roundRestartDelay: pick([0.5, 1]),
    buyAnywhere: chance(0.5),
    startMoney: pick([800, 16000]),
    dmTimeLimit: pick([0.2, 1]),
  };
  const friendlyFire = chance(0.5);
  const brushes = csBrushes();
  for (let i = 0; i < 8; i++) {
    const x = int(-1200, 1200),
      y = int(-900, 900),
      w = pick([4, 8, 16, 40]),
      d = int(40, 300);
    const along = chance(0.5);
    brushes.push(
      boxBrush(
        { x, y, z: 0 },
        { x: x + (along ? w : d), y: y + (along ? d : w), z: pick([40, 56, 128]) },
        { surfaceName: pick(MATERIALS) },
      ),
    );
  }
  const world = new CsWorld({
    collision: new BoxWorld(brushes),
    entities: [...csEntities(), ...(seed % 2 === 0 ? TRIGGERS.map((t) => new BspEntity(Object.entries(t))) : [])],
    mode,
    settings,
    options: { seed: seed * 131, isServer: true, lagCompensation: true, friendlyFire },
  });

  const count = int(4, 8);
  const players: CsPlayer[] = [];
  for (let i = 0; i < count; i++) {
    const p = world.addPlayer(`p${i}`, { bot: chance(0.3) }) as CsPlayer;
    p.lerpTicks = int(0, 4);
    p.latency = int(0, 30) / 100;
    players.push(p);
  }
  const join = (p: CsPlayer, team: number) => {
    p.requestTeam(team);
    p.requestClass(1);
  };
  players.forEach((p, i) => {
    if (i < count - 1) join(p, i % 2 ? 3 : 2);
  });

  const host = {
    world,
    options: { botCount: 0, botDifficulty: 'normal', maxPlayers: 8 },
    humans: () => [],
    bots: () => players.filter((p) => p.isBot),
  };
  // Its own hooks are for subclasses only.
  const serverConsole = new CsServerConsole(host as never) as unknown as {
    applyGame(name: string, value: string): boolean;
    runGame(hubId: number, p: CsPlayer, name: string, args: string[]): boolean;
  };
  const matchHost = CsMatchHost.prototype as unknown as {
    joinTeam(p: CsPlayer, choice: string): void;
    roundTimeLeft(): number | null;
  };
  const held = players.map(() => ({ buttons: 0, fwd: 0, side: 0, yaw: 0, pitch: 0 }));
  const capture = new WorldCapture(null);
  const encoder = new SnapshotEncoder(new ServerStringTable());
  const client = new ClientSnapshotState(new ClientStringKnowledge());
  const hashes: number[] = [];
  let block = 0x811c9dc5;
  for (let t = 0; t < ticks; t++) {
    while (chance(calm ? 0.05 : 0.12)) {
      const a = pick(players);
      const b = pick(players);
      const kind = int(0, 17);
      if (kind <= 1) {
        const w = a.alive ? a.giveNamedWeapon(pick(WEAPONS)) : null;
        if (w) a.switchToSlot(w.slot);
      } else if (kind <= 3) {
        if (chance(0.3)) a.money = pick([300, 2000, 9000]);
        a.buy(pick(ITEMS));
      } else if (kind === 4) {
        a.dropActive();
      } else if (kind === 5) {
        // Up to somebody, or behind them.
        const at = { x: b.origin.x + int(-60, 60), y: b.origin.y + int(-60, 60), z: b.origin.z + pick([1, 1, 80]) };
        if (a !== b && a.alive) world.teleportEntity(a, at, null, chance(0.5) ? { x: 0, y: 0, z: 0 } : null);
      } else if (kind === 6 || kind === 7) {
        const carrier = players.find((p) => p.hasC4());
        const c4 = world.csRules.plantedC4;
        if (c4) {
          const at = { x: c4.origin.x + int(-40, 40), y: c4.origin.y + int(-40, 40), z: 0.03125 };
          if (a.alive && a.team === 3) world.teleportEntity(a, at, null, { x: 0, y: 0, z: 0 });
        } else if (carrier) {
          const at = { x: int(-100, 100), y: pick([650, -650]) + int(-20, 20), z: 0.03125 };
          world.teleportEntity(carrier, at, null, { x: 0, y: 0, z: 0 });
        }
      } else if (kind === 8) {
        const i = createDamageInfo();
        i.attacker = chance(0.1) ? 0 : b.id;
        i.inflictor = i.attacker;
        i.damageType = pick(DMG);
        i.damage = int(1, 60) + 0.5;
        i.hitGroup = int(0, 7);
        i.weaponDefIndex = pick([-1, 7, 9, 42]);
        i.customKill = pick([0, 1]);
        i.position.x = b.origin.x;
        i.position.y = b.origin.y;
        i.position.z = b.origin.z;
        world.applyDamage(a, i);
      } else if (kind === 9) {
        if (chance(0.3)) a.commitSuicide();
        else {
          const joins = chance(0.3);
          if (joins) join(a, pick([1, 2, 3]));
        }
      } else if (kind === 10) {
        a.armor = pick([0, 3, 50, 100]);
        a.helmet = chance(0.5);
        a.defuser = chance(0.5);
      } else if (kind === 11) {
        a.velocity.x = int(-400, 400);
        a.velocity.y = int(-400, 400);
        a.velocity.z = pick([0, 300, 900]);
      } else if (kind === 12) {
        const at = { x: a.origin.x + int(-200, 200), y: a.origin.y + int(-200, 200), z: a.origin.z + int(5, 90) };
        if (chance(0.5)) flashPlayers(world, at);
        else csRadiusDamage(world, at, int(20, 100), int(50, 400), b.id, pick([44, -1]), 'hegrenade', 64);
      } else if (kind === 13) {
        a.buddha = chance(0.3);
      } else if (kind === 14 && a.alive) {
        // A grenade in hand, the pin already ready to go.
        const w = a.giveNamedWeapon(
          `weapon_${pick(['hegrenade', 'flashbang', 'smokegrenade', 'molotov', 'incgrenade', 'decoy'])}`,
        );
        if (w) a.switchToSlot(3);
      } else if (kind === 15 && !players.some((p) => p.team !== 2 && p.team !== 3)) {
        world.options.friendlyFire = chance(0.5);
      } else if (kind === 16) {
        const last = players[count - 1]!;
        if (last.team === 0) join(last, pick([2, 3]));
        else if (chance(0.3))
          matchHost.joinTeam.call({ csWorld: world }, a, pick(['red', 'blue', 'spectator', 'auto']));
      } else if (kind === 17) {
        if (chance(0.4)) serverConsole.applyGame(...pick(CVARS));
        else {
          const [name, arg] = pick(COMMANDS);
          serverConsole.runGame(0, a, name, [arg]);
        }
      }
    }

    players.forEach((p, i) => {
      const h = held[i]!;
      if (chance(0.06)) {
        h.buttons = 0;
        for (const bit of BUTTONS) if (chance(0.12)) h.buttons |= bit;
        if (chance(0.45)) h.buttons |= 1;
        if (calm && chance(0.93)) h.buttons &= ~2049;
        h.fwd = pick([-450, 0, 450, 450]);
        h.side = pick([-450, 0, 0, 450]);
      }
      if (chance(0.08)) {
        h.yaw = int(-180, 180);
        h.pitch = int(-80, 80);
      }
      const aimAt = (o: { x: number; y: number; z: number }, dz: number) => {
        const dx = o.x - p.origin.x;
        const dy = o.y - p.origin.y;
        h.yaw = (Math.atan2(dy, dx) * 180) / Math.PI;
        h.pitch = (-Math.atan2(o.z + dz - p.origin.z, Math.hypot(dx, dy)) * 180) / Math.PI;
      };
      const other = players[(i + 1 + (t >> 7)) % count]!;
      if (chance(0.6) && other !== p) aimAt(other.origin, pick([2, 0, -20, -45]));
      let buttons = h.buttons;
      let fwd = h.fwd;
      let side = h.side;
      let select = chance(0.02) ? int(1, 6) : 0;
      const c4 = world.csRules.plantedC4;
      if (p.alive && p.hasC4() && p.inBombTarget()) {
        // Plants, now and then interrupted.
        select = p.activeSlot !== 4 ? 5 : 0;
        buttons = chance(0.9985) ? 1 : 0;
        fwd = side = 0;
      } else if (p.alive && c4 && p.team === 3 && Math.hypot(c4.origin.x - p.origin.x, c4.origin.y - p.origin.y) < 90) {
        aimAt(c4.origin, -60);
        buttons = chance(0.9985) ? 32 : 0;
        fwd = side = 0;
      }
      // Now and then none, or a burst.
      const n = chance(0.03) ? 0 : chance(0.02) ? 3 : 1;
      for (let k = 0; k < n; k++)
        world.queueCommand(p.id, {
          commandNumber: t,
          tickCount: world.tickCount + 1 - int(0, 6),
          viewAngles: { x: h.pitch, y: h.yaw, z: 0 },
          forwardMove: fwd,
          sideMove: side,
          upMove: 0,
          buttons,
          weaponSelect: select,
          randomSeed: int(0, 1 << 30),
        });
    });
    world.step();

    const state = stateOf(world, players);
    state.push(
      ['clock', matchHost.roundTimeLeft.call({ csWorld: world, world }) ?? -1],
      ...players.map((p): [string, number] => [`score${p.id}`, csScore(p, world.csMode)]),
    );
    for (const [k, e] of world.drainEvents().entries()) {
      const ev = { ...e } as Record<string, unknown>;
      state.push([`event${k}.${e.type}${ev.name ?? ev.kind ?? ''}`, valueHash(ev)]);
    }
    if (t % 10 === 9) {
      state.push(...captured(capture, world, t));
      // The bytes of the first player's snapshot, over the one before the last or, now and then, whole.
      const viewer = { entityId: 1, eye: null };
      const enc = encoder.encode(client, capture.capture(world, t + 1), null, { tick: t + 1, ackCmd: 0, viewer });
      state.push(['encoded', hashNumbers([...enc.bytes])]);
      if (t % 70 === 9) client.acknowledge(t - 19);
    }
    if (debug[0] === seed && debug[1] === Math.floor(t / 10)) console.error(JSON.stringify(state));
    block = hashNumbers(
      state.map((s) => s[1]),
      block,
    );
    if (t % 10 === 9) hashes.push(block);
  }
  return {
    seed,
    brushes: brushes.map(plain),
    hashes,
  };
}

function fields(state: [string, number][], at: string, schema: NetSchema, write: (rec: NetRecord) => void): void {
  const rec: Record<string, unknown> = {};
  write(rec as never);
  for (const f of schema.fields) state.push([`${at}.${f.name}`, num(rec[f.name])]);
}

const OTHERS: Record<string, NetSchema> = {
  cs_gamerules: NET_CS_RULES,
  planted_c4: NET_CS_C4,
  cs_grenade_projectile: NET_CS_GRENADE,
  cs_area: NET_CS_AREA,
  cs_dropped_weapon: NET_CS_DROPPED,
};

export function stateOf(world: CsWorld, players: readonly CsPlayer[]): [string, number][] {
  const state: [string, number][] = [];
  for (const p of players) {
    fields(state, `${p.id}`, NET_CS_PLAYER, (rec) => p.writeNet(rec));
    state.push(
      [`${p.id}.core.health`, p.health],
      [`${p.id}.core.flags`, p.flags],
      [`${p.id}.core.box`, hashNumbers([p.mins.x, p.mins.z, p.maxs.x, p.maxs.z, p.solid, p.solidFlags, p.effects])],
      [`${p.id}.stats`, hashNumbers(Object.values(p.stats))],
      [`${p.id}.noise`, hashNumbers([p.lastNoiseAt, p.noiseRange])],
      [`${p.id}.from`, hashNumbers([...p.damageFrom].flat())],
      [`${p.id}.spawn`, p.lastSpawnPoint],
    );
    for (const w of p.weapons as (CsWeapon | null)[]) {
      if (!w) continue;
      fields(state, `${p.id}.w${w.slot}`, NET_CS_WEAPON, (rec) => w.writeNet(rec));
      const shot = w as unknown as { lastShotDirs?: Float64Array; lastInaccuracy?: number };
      if (shot.lastShotDirs) state.push([`${p.id}.shot`, hashNumbers([shot.lastInaccuracy!, ...shot.lastShotDirs])]);
    }
  }
  for (const e of world.entities as (Entity | undefined)[]) {
    const schema = e && !e.removed ? OTHERS[e.classname] : undefined;
    if (!e || !schema) continue;
    fields(state, `${e.classname}${e.id}`, schema, (rec) => e.writeNet(rec));
    state.push(
      [`e${e.id}.think`, e.nextThink],
      [`e${e.id}.v`, hashNumbers([e.velocity.x, e.velocity.y, e.velocity.z])],
    );
  }
  const rules = world.csRules;
  state.push(
    ['rules', rules.state],
    ['rules.until', rules.stateTransitionTime],
    ['scores', hashNumbers(rules.teamScores)],
    ['serial', rules.roundSerial],
  );
  return state;
}

/** What the snapshots are made of. */
export function captured(capture: WorldCapture, world: CsWorld, t: number): [string, number][] {
  return capture
    .capture(world, t)
    .list.map((c) => [
      `cap${c.key}.${c.schema.type}`,
      hashNumbers([
        c.key,
        c.serial,
        c.schema.id,
        c.ownerId,
        +c.ownerOnly,
        +c.always,
        c.x,
        c.y,
        c.z,
        c.pub.length,
        ...c.pub.map(num),
        ...(c.own ?? []).map(num),
      ]),
    ]);
}

const plain = (b: ReturnType<typeof boxBrush>) => [
  b.mins.x,
  b.mins.y,
  b.mins.z,
  b.maxs.x,
  b.maxs.y,
  b.maxs.z,
  b.surfaceName,
];
const entities = csEntities().map((e) => e.props);
const first = Number(process.env.FIRST ?? 29);
const runs = Array.from({ length: Number(process.env.RUNS ?? 12) }, (_, i) =>
  run(first + i, Number(process.env.TICKS ?? 2500)),
);
writeFixture(process.argv[2]!, {
  ticks: Number(process.env.TICKS ?? 2500),
  weapons: WEAPONS,
  items: ITEMS,
  materials: MATERIALS,
  entities,
  triggers: TRIGGERS.map((t) => Object.entries(t)),
  brushes: csBrushes().map(plain),
  runs,
});
