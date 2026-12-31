/** Matches made up record by record and event by event, and what the HUD says of them. */
import {
  buildHudState,
  captionStyle,
  HudEventLog,
  playerLookup,
  VOICE_TOKENS,
  type HudEntity,
  type HudSource,
} from '@/lib/tf2-game/client/hud-adapter';
import { formatClock, isLowHealth, maxBuffedHealth, type HudState } from '@/lib/tf2-game/client/hud-state';
import { MeterBeeps, wornItems } from '@/lib/tf2-game/client/item-meters';
import { CALLER_SECONDS, projectPoint } from '@/lib/tf2-game/client/project';
import { CLASS_DATA } from '@/lib/tf2-game/data/classes';
import { UNLOCK_WEAPON_SCRIPTS } from '@/lib/tf2-game/data/unlock-scripts';
import { WEAPON_SCRIPTS } from '@/lib/tf2-game/data/weapons';
import type { SimEvent } from '@/lib/tf2-game/sim/events';
import { markPlayerSchema, type NetRecord } from '@/lib/tf2-game/sim/net-schema';
import { decodeItems } from '@/lib/tf2-game/sim/items/loadout';
import { catalogItem, setItemCatalog } from '@/lib/tf2-game/sim/items/registry';
import { weaponSpecFor } from '@/lib/tf2-game/sim/loadout';
import { unlockTestCatalog, UNLOCK_ITEMS } from '@/lib/tf2-game/sim/items/__fixtures__/unlock-catalog';
import type { Case } from '../../../../scripts/web-rs/compare';
import { dice, type Dice } from './dice';

export const KEPT = 11;
// As CS:GO's part of the page does.
markPlayerSchema('cs_player');

const ALL_SCRIPTS = [...Object.keys(WEAPON_SCRIPTS), ...Object.keys(UNLOCK_WEAPON_SCRIPTS)];
// One item for each weapon there is, with what its meter goes by.
const ATTRIBUTES: [string, number[]][] = [
  ['set_buff_type', [0, 1, 4]],
  ['killstreak_tier', [1]],
  ['effectbar_recharge_rate', [0.5, 0]],
  ['sapper_kills_collect_crits', [1]],
  ['extra_damage_on_hit', [1]],
  ['melts_in_fire', [1]],
  ['ubercharge_preserved_on_spawn_max', [20]],
  ['decapitate_type', [1]],
  ['set_weapon_mode', [1, 2]],
  ['ubercharge_ammo', [10]],
  ['mult_maxammo_primary', [0.5, 1.33]],
  ['mult_maxammo_secondary', [2]],
  ['set_charge_type', [1, 3]],
  ['add_max_pipebombs', [6]],
  ['stickybomb_charge_rate', [0.5]],
  ['grenade_launcher_mortar_mode', [1, 0]],
  ['mult_clipsize', [0.5]],
];
const FIRST = 50000;
{
  const d = dice(77);
  const catalog = unlockTestCatalog();
  const own = [...ALL_SCRIPTS, 'tf_wearable_demoshield', 'tf_wearable_razorback', 'tf_wearable'].flatMap((ic, i) =>
    [0, 1].map((n) => ({
      id: FIRST + i * 2 + n,
      n: `Item ${i}`,
      t: '',
      q: 'unique',
      s: d.pick(['primary', 'secondary', 'melee']),
      c: 511,
      ic,
      at: ATTRIBUTES.filter(() => d.chance(n ? 0.6 : 0.12)).map(([name, all]) => [
        name,
        d.pick(all),
        name.startsWith('mult') ? 0 : 1,
      ]),
    })),
  );
  setItemCatalog({
    ...catalog,
    items: [...catalog.items, ...(own as never[])],
  });
}
const OWN = Array.from({ length: (ALL_SCRIPTS.length + 3) * 2 }, (_, i) => FIRST + i);
const DEFS = [...UNLOCK_ITEMS.map((item) => item.id), ...OWN, ...OWN];

const NAMES = ['Scout main', 'é <b>', '', 'x'];
const COND_NUMBERS = [
  0, 1, 2, 3, 4, 5, 7, 8, 9, 11, 13, 14, 15, 16, 17, 19, 22, 23, 24, 25, 26, 27, 29, 30, 48, 51, 58, 63, 64, 78, 80,
  123, 124,
];
const conds = (d: Dice) => {
  const words = [0, 0, 0, 0, 0];
  for (const c of COND_NUMBERS) if (d.chance(0.12)) words[c >>> 5]! |= 1 << (c & 31);
  return Object.fromEntries(words.map((word, i) => [`cond${i}`, word >>> 0]));
};
/** Leaves some of the fields out, as nothing says that they are there. */
const sent = (d: Dice, record: NetRecord): NetRecord =>
  Object.fromEntries(Object.entries(record).filter(() => !d.chance(0.04)));
const at = (d: Dice, now: number) => Math.round((now + d.next() * 30 - 12) * 100) / 100;

function player(d: Dice, now: number): NetRecord {
  const cls = d.pick([1, 2, 3, 4, 4, 5, 6, 7, 8, 8, 9, 9, 0, 11]);
  const worn = d.pick(DEFS);
  const items = d.pick([
    '',
    `P${d.pick(DEFS)}/S${d.pick(DEFS)}w/M${worn}`,
    `S131w/M132`,
    `P${d.pick(DEFS)}w/P${d.pick(DEFS)}s2p5f/C105`,
    'P18/?/B9',
    `S${FIRST + ALL_SCRIPTS.length * 2}w/P${FIRST + ALL_SCRIPTS.length * 2 + 2}w`,
  ]);
  return sent(d, {
    ...conds(d),
    cls,
    items,
    ox: d.upTo(4000) - 2000,
    oy: d.upTo(4000) - 2000,
    oz: d.upTo(300),
    team: d.pick([2, 3, 2, 3, 1, 0]),
    health: d.pick([0, 20, 61.5, 125, 185, 300, -4]),
    maxHealth: d.pick([125, 175, 300]),
    lifeState: d.pick([0, 0, 0, 1, 2]),
    activeSlot: d.upTo(5),
    disguiseTeam: d.pick([2, 3]),
    disguiseClass: d.upTo(10),
    disguiseTarget: d.upTo(8),
    cloak: d.pick([0, 33.3, 100, 140]),
    observerMode: d.pick([4, 5]),
    observerTarget: d.upTo(8) - 1,
    respawnAt: at(d, now),
    desiredClass: d.upTo(10),
    unlockState: d.upTo(1 << 19),
    meter0: d.pick([0, 20, 60, 100]),
    meter1: d.pick([0, 50, 100, 120]),
    meter3: d.pick([0, 45, 100]),
    mv_scoutHype: d.pick([0, 50, 100]),
    ammo0: 3,
    ammo1: d.upTo(40),
    ammo2: d.pick([0, 0, 24, 200]),
    ammo3: d.pick([200, 130]),
    ammo4: d.upTo(2),
    ammo5: d.upTo(2),
    ammo6: 0,
    capArea: d.upTo(4) - 1,
    loadoutPending: d.chance(0.2),
    inSpawnRoom: d.chance(0.2),
  });
}
function weapon(d: Dice, slot: number, now: number): NetRecord {
  const stock = Object.values(CLASS_DATA).flatMap((cls) => Object.values(cls!.defaultLoadout));
  return sent(d, {
    defindex: d.chance(0.4) ? d.pick(stock)! : d.pick(DEFS),
    slot,
    clip: d.upTo(22),
    inReload: d.chance(0.2),
    aux0: d.pick([0, 0.4, 1, 3, 75, at(d, now), at(d, now)]),
    aux1: d.pick([0, 1, 3, 8]),
    aux2: d.pick([0, 3, 150, Math.floor(at(d, now))]),
    effectBarRegenTime: d.pick([0, 0, now + 4, now + 12.5]),
  });
}

function entities(d: Dice, now: number, players: Map<number, NetRecord>): HudEntity[] {
  const out: HudEntity[] = [];
  const add = (type: string, id: number, record: NetRecord) => out.push({ id, type, record: sent(d, record) });
  const place = () => ({ ox: d.upTo(4000) - 2000, oy: d.upTo(4000) - 2000 });
  for (const [id, record] of players) if (!d.chance(0.1)) add(d.chance(0.05) ? 'cs_player' : 'player', id, record);
  const type = d.pick(['ctf', 'CP', 'cp_ad', 'koth', 'pl', 'payload_race', 'escort', 'arena', '', 'zi']);
  if (!d.chance(0.1))
    add('objective_resource', 40, {
      gameType: type,
      playingMiniRounds: d.chance(0.2),
      timerInHud: d.pick([-1, 41, 42, 99]),
      redKothTimer: d.pick([43, -1]),
      blueKothTimer: d.pick([44, -1]),
      redFlagCaps: d.upTo(4),
      blueFlagCaps: d.upTo(4),
      flagCapLimit: d.pick([0, 3]),
      capLayout: d.pick(['', '0 1,2']),
      redGoal: '#goal',
      blueGoal: '',
      redRole: d.upTo(3),
      blueRole: d.upTo(3),
      arenaCapEnableAt: at(d, now),
      redZone: d.chance(0.5),
      redZoneX: d.upTo(999),
      redZoneY: -5,
      blueZone: d.chance(0.5),
      blueZoneX: -d.upTo(999),
      blueZoneY: 77,
    });
  for (const id of [41, 42, 43, 44])
    if (d.chance(0.6))
      add('round_timer', id, {
        paused: d.chance(0.3),
        timeRemaining: d.upTo(300),
        endTime: at(d, now),
        kothTeam: id > 42 ? id - 41 : 0,
        active: d.chance(0.5),
        showInHud: d.chance(0.5),
        disabled: d.chance(0.15),
        state: d.upTo(2),
        setupLength: d.pick([0, 60]),
        timerLength: d.pick([0, 180]),
        initialLength: 300,
      });
  for (let i = d.upTo(6); i > 0; i--)
    add('control_point', 50 + i, {
      pointIndex: d.upTo(5),
      printName: d.pick(['#Point', 'é']),
      ownerTeam: d.pick([0, 2, 3]),
      cappingTeam: d.pick([0, 0, 2, 3]),
      capPercent: d.pick([0, 0.25, 1]),
      numRed: d.upTo(4),
      numBlue: d.upTo(4),
      requiredRed: d.upTo(3),
      requiredBlue: 2,
      locked: d.chance(0.3),
      blocked: d.chance(0.2),
      unlockTime: d.pick([-1, at(d, now)]),
      trackDistance: d.pick([-1, 0, 0.3, 1.2]),
      icon: 'sprites/x',
      overlay: '',
      canCapRed: d.chance(0.5),
      canCapBlue: d.chance(0.5),
      visible: d.chance(0.9),
      inMiniRound: d.chance(0.8),
      mayCapRed: d.chance(0.8),
      mayCapBlue: d.chance(0.8),
      group: d.upTo(2),
    });
  for (let i = d.upTo(4); i > 0; i--)
    add('flag', 60 + i, {
      ...place(),
      team: d.pick([2, 3, 0]),
      status: d.upTo(3),
      flagType: d.upTo(6),
      disabled: d.chance(0.1),
      resetTime: at(d, now),
      carrier: d.upTo(8) - 1,
      hudIcon: d.pick(['', '../hud/bomb']),
    });
  for (let i = d.upTo(3); i > 0; i--)
    add('train_watcher', 70 + i, {
      team: d.pick([0, 2, 3]),
      disabled: d.chance(0.2),
      progress: d.pick([0.2, 1.3]),
      speedLevel: d.upTo(5) - 1,
      recedeTime: at(d, now),
      numCappers: d.upTo(5) - 1,
      alarm: d.chance(0.3),
    });
  for (let i = d.upTo(5); i > 0; i--)
    add(d.pick(['sentrygun', 'dispenser', 'teleporter', 'teleporter']), 80 + i, {
      ...place(),
      owner: d.upTo(6),
      objectMode: d.upTo(2),
      placing: d.chance(0.2),
      carried: d.chance(0.2),
      level: d.upTo(3) + 1,
      health: d.pick([0, 100.4, 216]),
      maxHealth: 216,
      building: d.chance(0.3),
      buildProgress: d.next(),
      upgradeMetal: d.upTo(200),
      upgradeMetalRequired: 200,
      sapped: d.chance(0.2),
      disabled: d.chance(0.2),
      kills: d.upTo(9),
      assists: d.upTo(9),
      timesUsed: d.upTo(9),
      teleState: d.pick([0, 2, 6]),
      shells: 9,
      maxShells: 200,
      rockets: 3,
      maxRockets: 20,
      metal: 40,
      charge: d.pick([0.5, 2]),
      matchId: d.pick([-1, 82]),
    });
  if (d.chance(0.4))
    add('sapper', 90, {
      owner: d.upTo(6),
      target: 80 + d.upTo(6),
      health: d.pick([50, 100]),
      maxHealth: d.pick([100, 0]),
    });
  return out;
}

function event(d: Dice): SimEvent {
  const id = () => d.upTo(8) - 1;
  const pos = { x: d.upTo(900), y: d.upTo(900), z: 5 };
  const weapon = d.pick([
    'tf_weapon_scattergun',
    'obj_sentrygun',
    'obj_minisentrygun',
    'rocketlauncher',
    'shotgun',
    'NPC_x',
    'tracktrain',
    'func_y',
    '',
    'world',
  ]);
  const kinds = {
    death: () => ({
      victim: id(),
      attacker: id(),
      assister: id(),
      inflictor: 0,
      weapon,
      weaponDefIndex: d.pick([-1, 13, 18, 56, 61, 225, 638, 996, 5]),
      crit: d.upTo(3),
      customKill: d.pick([0, 0, 0, d.upTo(90)]),
      damageType: d.pick([0, 0, 16, 32, 48, 65536, 1 << 20]),
      deathFlags: d.chance(0.5) ? d.upTo(16) : 0,
      victimClass: 1,
      gib: false,
      burning: false,
    }),
    damage: () => ({
      victim: id(),
      attacker: id(),
      amount: d.pick([0, 12.5, 90, 450]),
      health: 5,
      crit: d.upTo(3),
      customKill: 0,
      pos,
    }),
    object: () => ({
      kind: d.pick(['destroyed', 'destroyed', 'built']),
      object: 5,
      objectType: d.upTo(5),
      owner: id(),
      attacker: d.pick([undefined, 0, 1, 2]),
      assister: d.pick([undefined, 0, 1, 3]),
      weapon: d.pick([undefined, weapon]),
    }),
    capture: () => ({
      kind: d.pick(['captured', 'captured', 'blocked', 'start']),
      point: 1,
      pointName: '#Point',
      team: d.pick([2, 3]),
      cappers: [id(), id(), id()].slice(d.upTo(4)),
    }),
    flag: () => ({
      kind: d.pick(['pickup', 'captured', 'defended', 'dropped', 'returned']),
      player: id(),
      team: d.pick([2, 3, 0]),
      flag: 61,
    }),
    chat: () => ({
      from: id(),
      text: d.pick(['hello', 'é']),
      ...(d.chance(0.3) ? { team: 2 } : {}),
    }),
    hud: () => ({
      kind: d.pick(['text', 'announce', 'center', 'alert', 'training']),
      key: d.pick(['#TF_CTF_Wrong_Goal', '#TF_NoTeleWithFlag', 'Words', '#x']),
      ...(d.chance(0.5) ? { params: ['icon'] } : {}),
      ...(d.chance(0.3) ? { holdTime: 1.5 } : {}),
      ...(d.chance(0.3) ? { team: 3 } : {}),
    }),
    voice: () => ({
      player: id(),
      line: d.pick(['Medic!', 'Medic!', 'Spy!', 'MEDIC: ÜberCharge Ready', 'Else', ...Object.keys(VOICE_TOKENS)]),
    }),
    loadout: () => ({
      player: id(),
      cls: 3,
      status: d.pick(['applied', 'pending', 'refused']),
      reason: d.pick([undefined, 'no']),
    }),
    spawn: () => ({ player: id(), team: 2, cls: 1 }),
    round: () => ({
      kind: d.pick(['start', 'stalemate', 'win']),
      state: 4,
      ...(d.chance(0.5) ? { fullRound: d.chance(0.5) } : {}),
      ...(d.chance(0.5) ? { reason: d.upTo(5) } : {}),
    }),
  } as const;
  const type = d.pick([
    'death',
    'death',
    'death',
    'damage',
    'damage',
    'object',
    'capture',
    'flag',
    'chat',
    'hud',
    'voice',
    'loadout',
    'spawn',
    'round',
  ] as const);
  return { type, ...kinds[type]() } as unknown as SimEvent;
}

/** What `lib/tf2-game` knows of the items in a case. */
function known(lists: { defs: Set<number>; items: Set<string>; classes: Set<number> }) {
  const held: Record<string, unknown> = {};
  const names: Record<string, string> = {};
  const attributes = (all: readonly unknown[][] | undefined) => (all ?? []).filter((a) => typeof a[1] === 'number');
  for (const id of lists.defs) {
    const name = catalogItem(id)?.n;
    if (name !== undefined) names[id] = name;
    for (const cls of lists.classes) {
      const spec = weaponSpecFor(id, cls);
      if (spec)
        held[`${id}:${cls}`] = [spec.classname, spec.stats?.maxClip ?? null, attributes(spec.attributes as never)];
    }
  }
  const worn: Record<string, unknown> = {};
  const primary: Record<string, number> = {};
  for (const items of lists.items) {
    const first = decodeItems(items).weapons.find((w) => w.slot === 'primary' && !w.worn)?.item;
    if (first !== undefined) primary[items] = first;
    for (const cls of lists.classes) {
      const all = wornItems({ items }, cls);
      if (all.length)
        worn[`${items}:${cls}`] = all.map((w) => [
          w.itemClass,
          attributes(catalogItem(w.defindex as number)?.at as never),
        ]);
    }
  }
  return { held, names, worn, primary };
}

/** Without what is not so and what there is none of: the two languages leave different things out. */
export function bare(of: unknown): unknown {
  if (Array.isArray(of)) return of.map(bare);
  if (!of || typeof of !== 'object') return of;
  return Object.fromEntries(
    Object.entries(of).flatMap(([key, value]) =>
      value === null || value === false || value === undefined || (Array.isArray(value) && !value.length)
        ? []
        : [[key, bare(value)]],
    ),
  );
}

/** The states of a match, and each made from what. */
export const states = (d: Dice, few: boolean): HudState[] => played(d, few).states;

function match(d: Dice, few: boolean): Case {
  const { ask, got } = played(d, few);
  return { ask, got };
}

function played(d: Dice, few: boolean) {
  const states: HudState[] = [];
  const log = new HudEventLog();
  const beeps = new MeterBeeps();
  const [steps, got]: unknown[][] = [[], []];
  const used = {
    defs: new Set<number>(),
    items: new Set<string>(),
    classes: new Set<number>(),
  };
  let now = 100;
  const local = d.pick([1, 1, 1, 2, -1]);
  for (let i = few ? 2 : 5; i > 0; i--) {
    now += d.pick([0.1, 1, 2.5, 7]);
    const curtime = now + 50;
    const players = new Map(Array.from({ length: d.upTo(few ? 3 : 7) }, (_, id) => [id + 1, player(d, curtime)]));
    const own = d.chance(0.9) ? (players.get(local) ?? player(d, curtime)) : null;
    const weapons = own
      ? Array.from({ length: d.upTo(5) }, (_, slot) => ({
          slot,
          record: weapon(d, slot, curtime),
        }))
      : [];
    const names = new Map(
      [...players.keys(), 7].filter(() => d.chance(0.9)).map((id) => [id, { name: d.pick(NAMES), bot: d.chance(0.3) }]),
    );
    const scores = new Map(
      [...players.keys()]
        .filter(() => d.chance(0.9))
        .map((id) => [
          id,
          {
            score: d.upTo(20),
            kills: d.upTo(5),
            deaths: d.upTo(5),
            assists: 1,
            pingMs: 30,
            ...(d.chance(0.5) ? { dominating: 2 } : {}),
            ...(id === local ? { stats: [1, 2, 3, 4, 5, 6].slice(d.upTo(6)) } : {}),
          },
        ]),
    );
    const rules = d.chance(0.9)
      ? sent(d, {
          state: d.pick([1, 2, 3, 4, 4, 5, 5, 7, 8, 10]),
          stateEnteredAt: curtime - 3,
          stateEndsAt: at(d, curtime),
          winningTeam: d.pick([0, 2, 3]),
          winReason: d.upTo(5),
          redScore: d.upTo(5),
          blueScore: d.upTo(5),
          inOvertime: d.chance(0.2),
          mode: d.pick(['ctf', 'koth']),
          winLimit: 2,
          roundComplete: d.chance(0.8),
          roundsRemaining: 1,
          scoreAdded: d.chance(0.5),
        })
      : null;
    const source: HudSource = {
      curtime,
      localEntity: local,
      localPlayer: own,
      localWeapons: weapons,
      rules,
      entities: entities(d, curtime, players).filter((one) => !few || one.id < 40 || d.chance(0.6)),
      names,
      scores,
      map: 'cp_x',
      ...(d.chance(0.5) ? { server: 'S' } : {}),
      mapEndsAt: d.pick([0, curtime + 60, 9]),
      ...(d.chance(0.7) ? { view: { origin: { x: 10, y: -20, z: 64 }, yaw: d.upTo(720) - 360 } } : {}),
    };
    for (const { record } of weapons) used.defs.add((record.defindex as number) ?? -1);
    used.classes.add((own?.cls as number) ?? 0);
    for (const record of [own, ...players.values()]) {
      used.items.add((record?.items as string) ?? '');
      const first = decodeItems((record?.items as string) ?? '').weapons.find(
        (w) => w.slot === 'primary' && !w.worn,
      )?.item;
      if (first !== undefined) used.defs.add(first);
    }
    for (const cls of Object.values(CLASS_DATA))
      if (cls!.defaultLoadout.primary !== undefined) used.defs.add(cls!.defaultLoadout.primary);
    const events = Array.from({ length: d.upTo(few ? 3 : 7) }, () => event(d));
    const place = (id: number) =>
      players.get(id)
        ? {
            x: Number(players.get(id)!.ox ?? 0),
            y: Number(players.get(id)!.oy ?? 0),
            z: 3,
          }
        : null;
    const eye = d.pick([undefined, { x: 1, y: 2, z: 3 }]);
    let n = 0;
    Math.random = () => (n++ % 2 ? 0.9 : 0.2);
    for (const ev of events)
      log.onEvent(ev, {
        now,
        localEntity: local,
        lookup: playerLookup(source),
        positionOf: place,
        ...(eye ? { eye } : {}),
        sees: (p) => p.x + p.z > 0,
      });
    const state = buildHudState(source, log, { now, fps: 60 });
    const buildings = state.local?.engineer;
    if (buildings)
      for (const one of [buildings.sentry, buildings.dispenser, buildings.entrance, buildings.exit])
        one.timesUsed ??= one.assists ??= 0;
    const calls = log.calls.slice();
    const heard = state.local ? beeps.update(state.local.id, state.local.alive, state.local.meters.items) : [];
    const reset = d.chance(0.05);
    if (reset) log.reset();
    steps.push({
      now,
      events,
      places: Object.fromEntries([...players.keys()].map((id) => [id, place(id)])),
      eye: eye ?? null,
      reset,
      source: {
        ...source,
        names: Object.fromEntries(names),
        scores: Object.fromEntries(scores),
      },
    });
    got.push([bare(state), calls, heard]);
    states.push(state);
  }
  return { ask: { steps, local, ...known(used) }, got, states };
}

function sums(d: Dice): Case {
  const point = () => ({
    x: d.upTo(4000) - 2000,
    y: d.upTo(4000) - 2000,
    z: d.upTo(400) - 200,
  });
  const [eye, p, angles] = [point(), point(), { x: d.upTo(180) - 90, y: d.upTo(360), z: 0 }];
  const [seconds, health, most] = [d.next() * 4000 - 9, d.upTo(200), d.pick([0, 125, 175, 101])];
  const raw = d.pick([
    '<clr:255,1,20>x',
    'x <CLR:1,2>y<clr:3,4,5><sfx>',
    '<clr:1,2,3,4>',
    '<clr:1234,2,3>',
    'plain',
    '<SFX>',
  ]);
  return {
    ask: { eye, p, angles, seconds, health, most, raw },
    got: [
      projectPoint({ eye, angles, vfov: 75, aspect: 1.6 }, p),
      formatClock(seconds),
      isLowHealth(health, most),
      maxBuffedHealth(most),
      captionStyle(raw),
      CALLER_SECONDS,
    ],
  };
}

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) {
    const d = dice(i * 9973 + 5);
    yield i % 6 === 5 ? sums(d) : match(d, count === KEPT);
  }
}
