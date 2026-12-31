/**
 * Records the TypeScript `CsMatchHost` for `tests/host_traces.rs`: humans joining, sending input packets (some late,
 * doubled or missing) and console commands, bots standing, on a made map with brush doors, zones and props; and every
 * packet that goes out. The script is in the test too, word for word, so the recording holds the maps and one hash of
 * the packets for every ten ticks. `RUNS=40 TICKS=6000 FIRST=1` records more; `DEBUG=seed,tick` prints a tick.
 */
import { BspEntity } from '../../../../lib/tf2-game/formats/keyvalues';
import { encodeInputPacket } from '../../../../lib/tf2-game/net/usercmd-codec';
import { decodeReliable } from '../../../../lib/tf2-game/net/protocol';
import { decodeSnapshot, type SnapshotFrame } from '../../../../lib/tf2-game/net/snapshot';
import { ClientStringTable } from '../../../../lib/tf2-game/net/string-table';
import { StandStillBrain } from '../../../../lib/tf2-game/server/tf2-match-host';
import { matchOptions } from '../../../../lib/tf2-game/server/match.test-support';
import { CsMatchHost } from '../../../../lib/csgo-game/server/cs-match-host';
import { setupCs } from '../../../../lib/csgo-game/__fixtures__/cs-world';
import { BrushWorld } from '../../source-sim/traces/brush-world';
import { hashNumbers, rng, valueHash, writeFixture } from './record';

setupCs();
const debug = (process.env.DEBUG ?? '').split(',').map(Number);
type Kv = [string, string][];
const SEED = 0x811c9dc5;

/** The generator with the test's names for what is drawn. */
class Rng {
  private readonly next: () => number;
  constructor(seed: number) {
    this.next = rng(seed);
  }
  int(lo: number, hi: number): number {
    return lo + Math.floor(this.next() * (hi - lo + 1));
  }
  pick<T>(of: readonly T[]): T {
    return of[this.int(0, of.length - 1)]!;
  }
  chance(p: number): boolean {
    return this.next() < p;
  }
}

/** A room with two sites, brush doors in its middle wall, moving and switched brushes, triggers and props. */
function build(r: Rng) {
  const X = 900;
  const Y = 700;
  const boxes = [
    [-X, -Y, -64, X, Y, 0],
    [-X - 64, -Y, 0, -X, Y, 512],
    [X, -Y, 0, X + 64, Y, 512],
    [-X, -Y - 64, 0, X, -Y, 512],
    [-X, Y, 0, X, Y + 64, 512],
    // The wall across the middle, with three gaps.
    [-16, -Y, 0, 16, -400, 256],
    [-16, -272, 0, 16, -64, 256],
    [-16, 64, 0, 16, 272, 256],
    [-16, 400, 0, 16, Y, 256],
    [300, 300, 0, 380, 380, 56],
    [-380, -380, 0, -300, -300, 56],
  ];
  const models: number[][] = [];
  const entities: Kv[] = [[['classname', 'worldspawn']]];
  const add = (cls: string, kv: Record<string, string>) => entities.push([['classname', cls], ...Object.entries(kv)]);
  const model = (...b: number[]) => {
    models.push(b);
    return `*${models.length}`;
  };
  for (let i = 0; i < 6; i++) {
    add('info_player_terrorist', { origin: `-800 ${-250 + i * 100} 8`, angles: '0 0 0' });
    add('info_player_counterterrorist', { origin: `800 ${-250 + i * 100} 8`, angles: '0 180 0' });
    add('info_deathmatch_spawn', {
      origin: `${r.int(-700, 700)} ${r.int(420, 660) * (i % 2 ? 1 : -1)} 8`,
      angles: `0 ${r.int(-180, 180)} 0`,
    });
  }
  add('func_bomb_target', { targetname: 'bombsite_a', model: model(-700, 400, 0, -400, 690, 128) });
  add('func_bomb_target', { targetname: 'bombsite_b', model: model(-600, -690, 0, -300, -400, 128) });
  add('func_buyzone', { TeamNum: '2', model: model(-900, -400, 0, -500, 400, 200) });
  add('func_buyzone', { TeamNum: '3', model: model(500, -400, 0, 900, 400, 200) });
  add('info_map_parameters', { bombradius: '400' });
  const wire = (): Record<string, string> => ({
    OnOpen: `prop,SetAnimation,open,0,-1`,
    OnFullyClosed: `prop,SetAnimation,close,0,-1`,
    OnFullyOpen: `${r.pick(['lift', 'brush', 'prop'])},${r.pick(['Toggle', 'Open', 'TurnOn'])},,${r.pick(['0', '0.5'])},-1`,
  });
  const flags = () => r.pick(['0', '4', '32', '256', '1024', '1280']);
  for (const [name, at] of [
    ['d0', -400],
    ['d1', -64],
  ] as const)
    add('func_door', {
      targetname: name,
      model: model(-8, at, 0, 8, at + 128, 128),
      spawnflags: flags(),
      speed: r.pick(['100', '300']),
      wait: r.pick(['-1', '1', '3']),
      lip: '4',
      dmg: r.pick(['0', '20']),
      movedir: r.pick(['0 90 0', '-90 0 0']),
      ...wire(),
    });
  add('func_door_rotating', {
    targetname: 'd2',
    origin: '0 272 0',
    model: model(-4, 0, 0, 4, 126, 120),
    spawnflags: r.pick(['0', '2', '16', '256']),
    distance: '90',
    speed: '120',
    wait: r.pick(['-1', '2']),
    ...wire(),
  });
  add('func_movelinear', {
    targetname: 'lift',
    model: model(100, -200, 0, 220, -80, 16),
    movedir: '-90 0 0',
    movedistance: '96',
    speed: '80',
    startposition: '0',
  });
  add('func_rotating', {
    targetname: 'spin',
    origin: '-200 0 0',
    model: model(-60, -8, 0, 60, 8, 40),
    spawnflags: r.pick(['0', '1']),
    maxspeed: '60',
  });
  add('func_brush', {
    targetname: 'brush',
    model: model(-200, 100, 0, -100, 200, 80),
    StartDisabled: r.pick(['0', '1']),
  });
  add('trigger_multiple', {
    model: model(-120, -400, 0, 120, -272, 128),
    spawnflags: '1',
    wait: '1',
    OnStartTouch: 'd0,Open,,0,-1',
    OnEndTouchAll: 'd0,Close,,1,-1',
  });
  add('trigger_multiple', {
    model: model(-120, 272, 0, 120, 400, 128),
    spawnflags: '1',
    wait: '2',
    OnTrigger: 'd2,Toggle,,0,-1',
  });
  add('trigger_push', {
    model: model(500, 500, 0, 600, 600, 100),
    spawnflags: '1',
    pushdir: r.pick(['0 180 0', '-60 0 0']),
    speed: '300',
  });
  add('trigger_hurt', { model: model(400, -650, 0, 460, -590, 100), spawnflags: '1', damage: '20' });
  add('trigger_teleport', { model: model(-890, -690, 0, -840, -640, 100), spawnflags: '1', target: 'dest' });
  add('info_target', { targetname: 'dest', origin: '700 0 8', angles: '0 90 0' });
  add('prop_dynamic', {
    targetname: 'prop',
    model: 'models/props/de_dust/door.mdl',
    origin: '0 -340 0',
    angles: '0 90 0',
    DefaultAnim: r.pick(['', 'idle2']),
    OnAnimationBegun: 'brush,Toggle,,0.2,-1',
    modelscale: r.pick(['1', '1.5']),
  });
  add('prop_physics_multiplayer', {
    targetname: 'crate',
    model: 'models/props/de_dust/crate.mdl',
    origin: '340 340 56',
    solid: '6',
    skin: '1',
    StartDisabled: r.pick(['0', '1']),
  });
  add('prop_dynamic_override', {
    model: 'models/props/de_dust/lamp.mdl',
    origin: '-340 -340 56',
    rendercolor: '200 100 50',
  });
  return { boxes, models, entities };
}

const ITEMS = [
  'ak47',
  'm4a1',
  'awp',
  'deagle',
  'nova',
  'mac10',
  'mp9',
  'usp',
  'vest',
  'vesthelm',
  'defuser',
  'flash',
  'he',
  'smoke',
  'molotov',
  'decoy',
  'nonsense',
  'Bad Name!',
  '',
];
/** Console lines: a name, and the arguments it may get. */
const LINES: [string, (string | number | boolean)[][]][] = [
  ['buy', ITEMS.map((i) => [i])],
  ['drop', [[], ['x']]],
  ['kill', [[]]],
  ['explode', [[]]],
  ['status', [[]]],
  ['ping', [[]]],
  ['getpos', [[]]],
  ['sv_cheats', [[], ['1'], ['1'], [true], ['0']]],
  ['sv_gravity', [[], ['400'], [800], ['5000'], ['-3'], ['12.34567'], ['x']]],
  ['host_timescale', [['2'], ['1']]],
  ['mp_roundtime', [['1'], ['0.5'], ['1.5']]],
  ['mp_freezetime', [['1'], ['2.9'], [' 3 '], ['1e1'], ['.5'], ['1.'], ['+2'], ['2x']]],
  ['mp_buytime', [['100'], [], ['60']]],
  ['mp_maxrounds', [['6'], ['200']]],
  ['mp_startmoney', [['5000'], ['16000']]],
  ['mp_c4timer', [['10'], ['3']]],
  ['mp_round_restart_delay', [['1'], ['2.25']]],
  ['mp_buy_anywhere', [['1'], ['1'], ['0'], [false]]],
  ['mp_teammates_are_enemies', [['1'], ['0']]],
  ['mp_respawn_immunitytime', [['0'], ['1']]],
  ['mp_timelimit', [['1'], ['10']]],
  ['mp_friendlyfire', [['1'], ['0']]],
  ['bot_quota', [['2'], ['4'], ['0']]],
  ['bot_difficulty', [['2'], ['7']]],
  ['mp_restartgame', [['1'], ['0'], ['3'], [], ['61'], ['1', '2']]],
  ['bot_add', [[], ['t'], ['ct', 'hard'], ['x'], ['T', 'EASY']]],
  ['bot_add_t', [[], ['hard']]],
  ['bot_add_ct', [[], ['awful']]],
  ['bot_kick', [[], ['t'], ['AimBot'], ['all']]],
  ['bot_kill', [[], ['ct'], ['Dog']]],
  ['noclip', [[]]],
  ['god', [[]]],
  ['buddha', [[]]],
  ['notarget', [[]]],
  ['impulse', [['101'], [101], ['101'], ['5'], ['300']]],
  ['give', [['weapon_ak47'], ['awp'], ['weapon_hegrenade'], ['c4'], ['weapon_nothing']]],
  [
    'setpos',
    [
      ['-500', '500', '10'],
      ['0', '0'],
      ['1', '2', '-20'],
      ['0', '', '3'],
      ['99999', '0'],
      ['340.0078125', '-0.5'],
    ],
  ],
  [
    'setang',
    [
      ['10', '90'],
      ['100', '-45', '3'],
    ],
  ],
  ['hurtme', [[], ['30'], ['-20'], ['500']]],
  [
    'ent_fire',
    [
      ['d0', 'Open'],
      ['d*', 'Toggle', '', '0.5'],
      ['!picker'],
      ['!self', 'SetHealth', '50'],
      ['func_door', 'Close'],
      ['none'],
      ['prop', 'SetAnimation', 'spin'],
      ['crate', 'Break'],
      ['spin', 'Toggle'],
      ['crate', 'DisableCollision'],
      ['prop', 'Disable'],
      ['prop', 'SetBodyGroup', '2'],
    ],
  ],
  ['nonsense', [[]]],
];
const TEAMS = ['red', 'blue', 'auto', 'spectator'] as const;
const NAMES = ['ana', '  bo\u0007b  ', '', 'a name much longer than the thirty-two characters a player keeps', 'Žofie'];

interface Mirror {
  strings: ClientStringTable;
  frames: Map<number, SnapshotFrame>;
}

/**
 * A packet by what the client reads out of it, and its length. Not by its bytes: an event's fields go out in the
 * order the TypeScript happened to write them in, and new strings get their numbers in that order.
 */
function digest(data: Uint8Array, reliable: boolean, m: Mirror, show: boolean): number {
  if (reliable) {
    const d = decodeReliable(data, m.strings)!;
    if (show) console.error(JSON.stringify(d));
    const defs = d.messages.flatMap((x) => (x.kind === 'string' ? [x.value] : [])).sort();
    return hashNumbers([
      data.length,
      d.tick,
      valueHash(defs),
      valueHash(d.messages.filter((x) => x.kind !== 'string')),
    ]);
  }
  const d = decodeSnapshot(
    data,
    (t) => m.frames.get(t) ?? null,
    (id) => m.strings.get(id),
  );
  if (typeof d === 'string') throw new Error(d);
  m.frames.set(d.tick, d.frame);
  if (m.frames.size > 80) m.frames.delete(m.frames.keys().next().value!);
  if (show) console.error(JSON.stringify([d.tick, d.baseTick, d.localEntity, d.ackCmd, d.events]));
  const n = [
    data.length,
    d.tick,
    d.baseTick,
    d.localEntity,
    d.ackCmd,
    valueHash(d.events),
    valueHash(d.created),
    valueHash(d.updated),
    valueHash(d.removed),
  ];
  d.frame.keys.forEach((key, i) => {
    const e = d.frame.states[i]!;
    n.push(key, e.serial, e.schema.id, +e.owner, valueHash(e.values));
    if (show)
      console.error(
        [key, e.schema.id, e.serial, ...e.schema.fields.map((f, k) => `${f.name}=${String(e.values[k])}`)].join(' '),
      );
  });
  return hashNumbers(n);
}

function run(seed: number, ticks: number) {
  const map = build(new Rng(seed * 7717 + 5));
  const loaded = () =>
    ({
      collision: new BrushWorld(map.boxes, map.models),
      entities: map.entities.map((kv) => new BspEntity(kv)),
      bsp: null,
    }) as never;
  const r = new Rng(seed * 9973 + 5);
  const dm = seed % 3 === 0;
  const listen = seed % 4 !== 0;
  const autoTeam = seed % 2 === 0;
  const options = matchOptions({
    game: 'csgo',
    variant: dm ? 'dm' : 'de',
    map: 'de_made',
    mode: (dm ? 'dm' : 'de') as never,
    maxPlayers: r.pick([6, 12]),
    botCount: r.pick([0, 3, 5]),
    botDifficulty: 'normal',
    name: 'A room',
    seed: seed * 131,
  });
  const settings = {
    freezeTime: r.pick([0, 1, 2]),
    buyTime: r.pick([5, 60]),
    roundTime: r.pick([0.3, 1]),
    startMoney: r.pick([800, 16000]),
    roundRestartDelay: r.pick([0.5, 1]),
    c4Timer: r.pick([3, 8]),
  };
  const host = new CsMatchHost(options, {
    map: loaded(),
    botBrain: () => new StandStillBrain(),
    autoTeam,
    console: listen ? { kind: 'listen', ownerId: 1 } : { kind: 'dedicated' },
    settings,
  });
  const seats = new Map<
    number,
    {
      id: number;
      next: number;
      sent: unknown[];
      fwd: number;
      side: number;
      yaw: number;
      pitch: number;
      buttons: number;
      mirror: Mirror;
    }
  >();
  const fresh = (): Mirror => ({ strings: new ClientStringTable(), frames: new Map() });
  let nextId = 1;
  const hashes: number[] = [];
  let block = SEED;
  const join = () => {
    const id = nextId++;
    const name = r.pick(NAMES);
    const spectate = r.chance(0.1) && id > 1;
    host.addPlayer(id, { name, spectate });
    seats.set(id, { id, next: 1, sent: [], fwd: 450, side: 0, yaw: 0, pitch: 0, buttons: 0, mirror: fresh() });
    if (!spectate && !autoTeam) host.onCommand(id, { kind: 'team', team: r.pick(TEAMS.slice(0, 3)) });
  };
  for (let t = 0; t < ticks; t++) {
    if (t === 0) for (let i = 0; i < 4; i++) join();
    if (r.chance(0.004) && seats.size < 8) join();
    if (r.chance(0.0004))
      (host as unknown as { swapLevel(n: string, m: string, l: unknown, nav: null): void }).swapLevel(
        `de_made${t}`,
        dm ? 'dm' : 'de',
        loaded(),
        null,
      );
    for (const s of [...seats.values()]) {
      if (r.chance(0.0015) && s.id > 1) {
        host.removePlayer(s.id);
        seats.delete(s.id);
        continue;
      }
      if (r.chance(0.001)) {
        host.resyncPlayer(s.id);
        s.next = 1;
        s.sent = [];
        s.mirror = fresh();
      }
      while (r.chance(0.03)) {
        const [command, args] = r.pick(LINES);
        host.onCommand(s.id, { kind: 'extra', command, args: r.pick(args) });
      }
      if (r.chance(0.02)) host.onCommand(s.id, { kind: 'extra', command: 'buy', args: [r.pick(ITEMS)] });
      if (r.chance(0.002)) host.onCommand(s.id, { kind: 'team', team: r.pick(TEAMS) });
      if (r.chance(0.002)) host.onCommand(s.id, { kind: 'class', cls: 'scout' });
      if (r.chance(0.002)) host.onCommand(s.id, { kind: 'voice', menu: 0, item: 1 });
      if (r.chance(0.002)) host.onCommand(s.id, { kind: 'chat', text: 'hello', teamOnly: false });
      if (r.chance(0.05)) {
        s.fwd = r.pick([450, 450, 450, -450, 0]);
        s.side = r.pick([0, 0, 450, -450]);
        s.buttons =
          (r.chance(0.2) ? 2 : 0) |
          (r.chance(0.05) ? 4 : 0) |
          (r.chance(0.4) ? 1 : 0) |
          (r.chance(0.05) ? 2048 : 0) |
          (r.chance(0.05) ? 8192 : 0) |
          (r.chance(0.2) ? 32 : 0);
      }
      if (r.chance(0.05)) {
        s.yaw = r.int(-180, 180);
        s.pitch = r.int(-100, 100);
      }
      if (r.chance(0.3)) {
        // At somebody, so that shots tell.
        const me = host.csPlayerOf(s.id);
        const other = host.world.player(r.int(1, 8));
        if (me && other && other !== (me as unknown)) {
          s.yaw = Math.round((Math.atan2(other.origin.y - me.origin.y, other.origin.x - me.origin.x) * 180) / Math.PI);
          s.pitch = 0;
        }
      }
      const select = r.chance(0.01) ? r.int(1, 6) : 0;
      if (r.chance(0.06)) continue; // a lost packet's tick
      const made = r.chance(0.01) ? r.int(3, 8) : r.chance(0.02) ? 0 : 1;
      for (let k = 0; k < made; k++) {
        const n = s.next++;
        s.sent.push({
          commandNumber: n,
          tickCount: Math.max(0, host.world.tickCount + 1 - r.int(0, 6)),
          viewAngles: { x: s.pitch, y: s.yaw, z: 0 },
          forwardMove: s.fwd,
          sideMove: s.side,
          upMove: 0,
          buttons: s.buttons,
          weaponSelect: select,
          randomSeed: (n * 2654435761) >>> 1,
        });
      }
      if (s.sent.length === 0) continue;
      const cmds = r.chance(0.02) ? s.sent.slice(0, 2) : s.sent.slice(-r.int(1, 4));
      const ackTick = Math.max(0, host.world.tickCount - r.int(0, r.chance(0.02) ? 200 : 6));
      const bytes = encodeInputPacket({ ackTick, interpTicks: r.int(0, 7), cmds: cmds as never });
      host.onInput(s.id, r.chance(0.003) ? bytes.slice(0, 3) : bytes);
      if (s.sent.length > 16) s.sent.splice(0, s.sent.length - 8);
    }
    host.tick();
    for (const p of host.drainOutgoing()) {
      const debugging = debug[0] === seed && t <= debug[1]!;
      if (debugging && debug[1] === t) console.error(`packet ${p.to} ${p.reliable}`);
      const what = digest(p.data, p.reliable, seats.get(p.to as number)!.mirror, debugging && debug[1] === t);
      if (debugging) console.error(`tick ${t} ${p.to} ${p.reliable} ${what}`);
      block = hashNumbers([p.to as number, +p.reliable, what], block);
    }
    const s = host.summary();
    block = hashNumbers(
      [
        s.tick,
        ...s.teamScores,
        s.round?.timeLeft ?? -1,
        ...s.players.flatMap((p) => [p.id as number, p.entity, p.team, p.cls, p.score, +p.bot]),
      ],
      block,
    );
    if (t % 10 === 9) hashes.push(block);
  }
  return { seed, ...map, hashes };
}

const runs = Number(process.env.RUNS ?? 6);
const first = Number(process.env.FIRST ?? 1);
const ticks = Number(process.env.TICKS ?? 2500);
writeFixture(process.argv[2]!, {
  ticks,
  items: ITEMS,
  lines: LINES,
  names: NAMES,
  runs: Array.from({ length: runs }, (_, i) => run(first + i, ticks)),
});
