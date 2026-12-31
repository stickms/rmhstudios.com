/**
 * Records whole matches of the TypeScript's bots for `tests/brain_traces.rs`: all that a bot can see of the world, as
 * what changed in each tick and after each thing a bot did, and a hash of the keys each bot pressed.
 * `web-rs/crates/source-bots/traces/run.sh brain`. `RUNS=20 TICKS=6000` records more than is kept, and `DEBUG=1` tells
 * what the bots were at.
 *
 * Places are rounded while the bots think, for shorter files. The world itself goes on unrounded.
 */
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { NAV_HULL_TF, NavGenerator } from "../../../../lib/tf2-game/bots/nav/generate";
import { clearNavCache, getBotManager, provideNavMesh } from "../../../../lib/tf2-game/bots/brain/manager";
import { TFBotBrain } from "../../../../lib/tf2-game/bots/brain/tf-bot-brain";
import { allObjects, builderOf, BS_PLACING } from "../../../../lib/tf2-game/sim/buildings";
import { TF_COND } from "../../../../lib/tf2-game/sim/conditions";
import { objectives, teamMayCapturePoint, type TriggerAreaCapture } from "../../../../lib/tf2-game/sim/entities";
import type { Entity } from "../../../../lib/tf2-game/sim/entity";
import { loadMap } from "../../../../lib/tf2-game/sim/map-loader";
import { BaseProjectile } from "../../../../lib/tf2-game/sim/physics";
import { AmmoPack, HealthKit, TFPowerup } from "../../../../lib/tf2-game/sim/pickups";
import type { Player } from "../../../../lib/tf2-game/sim/player";
import { gameModeForMap, registerAllSimModules } from "../../../../lib/tf2-game/sim/register-all";
import { GR_STATE_RND_RUNNING, GR_STATE_TEAM_WIN } from "../../../../lib/tf2-game/sim/rules";
import type { Weapon } from "../../../../lib/tf2-game/sim/weapon-api";
import { Medigun, SniperRifle, StickybombLauncher } from "../../../../lib/tf2-game/sim/weapons";
import { GameWorld } from "../../../../lib/tf2-game/sim/world";
import { hashNumbers, rng, writeFixture } from "../../source-sim/traces/record";
import { makeMap, type Mode } from "./maps";

const out = process.argv[2]!;
const RUNS = Number(process.env.RUNS ?? 4);
const TICKS = Number(process.env.TICKS ?? 600);
const MODES: Mode[] = ["ctf", "cp", "pl", "koth"];
const LEVELS = ["easy", "normal", "hard", "expert"] as const;
const GAMES = ["none", "ctf", "cp", "cp_ad", "koth", "pl", "arena"];

type View = Map<string, unknown>;
interface Vec {
  x: number;
  y: number;
  z: number;
}
const xyz = (v: Vec) => [v.x, v.y, v.z];

function gun(w: Weapon | null) {
  if (!w) return null;
  const kind = w instanceof Medigun ? 1 : w instanceof SniperRifle ? 2 : w instanceof StickybombLauncher ? 3 : 0;
  // Of a charge only whether it is full is asked.
  const [a, b] =
    kind === 1
      ? [Math.floor((w as Medigun).chargeLevel * 8) / 8, 0]
      : kind === 2
        ? [+(w as SniperRifle).isZoomed(), (w as SniperRifle).chargedDamage]
        : [0, 0];
  return [kind, a, b, w.ammoType, w.clip, w.maxClip, +w.canDeploy()];
}

/** The world by its parts. A part that has not changed is not written again. */
function look(world: GameWorld): View {
  const v: View = new Map();
  const rules = world.rules;
  v.set("time", [world.curtime, world.tickCount]);
  v.set("round", [+(rules.state === GR_STATE_RND_RUNNING), rules.state === GR_STATE_TEAM_WIN ? rules.winningTeam : -1]);
  const has = (p: Player, cond: number) => +p.cond.has(cond);
  const things: number[][] = [];
  const shots: number[][] = [];
  const pickups: number[][] = [];
  world.forEachEntity((e) => {
    if (e.isPlayer()) {
      const p = e as Player;
      v.set(`p${p.id}`, [
        +p.alive,
        +p.isBot,
        p.team,
        p.playerClass,
        p.desiredClass,
        ...xyz(p.origin),
        ...xyz(p.velocity),
        p.eyeAngles.y,
        p.health,
        p.maxHealth,
        p.flags,
        p.move.flags,
        p.move.waterLevel,
        +p.move.ducked,
        p.move.viewOffsetZ,
        p.buttons,
        has(p, TF_COND.AIMING),
        has(p, TF_COND.BURNING),
        has(p, TF_COND.INVULNERABLE),
        has(p, TF_COND.STEALTHED),
        has(p, TF_COND.STEALTHED_BLINK),
        has(p, TF_COND.DISGUISING),
        has(p, TF_COND.DISGUISED),
        p.disguiseTeam,
        Math.ceil(p.cloakMeter),
        +(p.carriedFlag !== -1),
        p.lastDamageTime,
        +(p.healers.length > 0),
        p.healTarget,
        p.activeSlot,
        +p.inRespawnRoom(),
        +rules.isFrozen(p),
      ]);
      v.set(`a${p.id}`, [...p.ammo, ...p.maxAmmo]);
      const active = p.activeWeapon();
      for (let slot = 0; slot < 3; slot++) v.set(`g${p.id}.${slot}`, gun(p.weapons[slot] ?? null));
      const slot = p.weapons.indexOf(active);
      v.set(`h${p.id}`, slot >= 0 && slot < 3 ? slot : gun(active));
      v.set(`d${p.id}`, [p.recentDamager(0, 1)?.id ?? -1, p.recentDamager(0, 2)?.id ?? -1]);
      v.set(
        `m${p.id}`,
        p.healers.filter((h) => !h.dispenser).map((h) => h.id),
      );
      const sticky = p.weapons[1];
      if (sticky instanceof StickybombLauncher) {
        if (sticky.pipebombs.some((bomb) => bomb.removed)) throw new Error("a bomb that is gone");
        v.set(
          `s${p.id}`,
          sticky.pipebombs.flatMap((bomb) => xyz(bomb.origin)),
        );
      }
      const tool = builderOf(p);
      v.set(
        `b${p.id}`,
        tool && [+(active === (tool as unknown)), +(tool.buildState === BS_PLACING && tool.isValidPlacement())],
      );
      return;
    }
    if (e instanceof BaseProjectile) {
      if (/rocket|pipe/.test(e.classname)) shots.push([e.id, e.team, ...xyz(e.origin), ...xyz(e.velocity)]);
    } else if (e instanceof TFPowerup) {
      things.push([e.id, e.serial, ...xyz(e.origin)]);
      if (!e.disabled && !e.respawning)
        pickups.push([e.id, e.serial, ...xyz(e.origin), +(e instanceof HealthKit), +(e instanceof AmmoPack)]);
    }
  });
  const buildings = allObjects(world).filter((o) => !o.removed);
  for (const o of buildings) things.push([o.id, o.serial, ...xyz(o.origin)]);
  v.set(
    "buildings",
    buildings.map((o) => [
      o.id,
      o.serial,
      o.objectType,
      o.objectMode,
      o.team,
      o.builder,
      ...xyz(o.origin),
      +o.placing,
      +o.carried,
      +o.building,
      +o.sapped,
      o.health,
      o.maxHealth,
      o.level,
    ]),
  );
  v.set("shots", shots);
  v.set("pickups", pickups);

  const all = objectives(world);
  const may = (index: number) => [+teamMayCapturePoint(world, 2, index), +teamMayCapturePoint(world, 3, index)];
  type Point = (typeof all.points)[number];
  const point = (p: Point) => [
    p.pointIndex,
    p.ownerTeam,
    ...xyz(p.origin),
    p.cappingTeam,
    +p.locked,
    +p.isActive(),
    +p.inMiniRound,
    ...may(p.pointIndex),
  ];
  const zero = () => ({ x: 0, y: 0, z: 0 });
  v.set("game", GAMES.indexOf(all.gameType || "none"));
  v.set("points", all.points.filter((p) => !p.removed).map(point));
  v.set(
    "areas",
    all.areas
      .filter((a) => !a.removed)
      .map((a: TriggerAreaCapture) => [
        a.id,
        a.bspModel,
        +a.isActive(),
        +!!a.trainWatcher,
        ...xyz(a.origin),
        ...xyz(a.mins),
        ...xyz(a.maxs),
        +a.teamCanCap(2),
        +a.teamCanCap(3),
        ...(a.point && !a.point.removed ? point(a.point) : []),
      ]),
  );
  v.set(
    "flags",
    all.flags
      .filter((f) => !f.removed && !f.disabled)
      .map((f) => [
        f.team,
        ...xyz(f.origin),
        ...xyz(f.resetPos),
        +f.isHome(),
        +f.isDropped(),
        f.isStolen() ? f.prevOwner : -1,
      ]),
  );
  v.set(
    "zones",
    all.zones
      .filter((z) => !z.removed && !z.disabled)
      .map((z) => {
        const c = z.center(zero());
        return [z.id, z.bspModel, z.team, c.x, c.y, z.origin.z + z.mins.z];
      }),
  );
  const carts = all.watchers.filter((w) => !w.removed && !w.isDisabled() && w.train && !w.train.removed);
  for (const w of carts) things.push([w.train!.id, w.train!.serial, ...xyz(w.train!.origin)]);
  v.set(
    "carts",
    carts.map((w) => [
      w.train!.id,
      w.train!.serial,
      ...xyz(w.train!.origin),
      w.team,
      w.areaCap?.id ?? -1,
      w.numCappers,
      ...w.cpLinks.flatMap((l) => [l.cp.ownerTeam, l.cp.pointIndex, ...xyz(l.cp.origin)]),
    ]),
  );
  v.set("things", things);
  const map = world.brushes!;
  const { contents } = map.captureModelState();
  for (let i = 1; i < map.modelCount; i++) {
    const [origin, angles] = [zero(), zero()];
    map.getModelTransform(i, origin, angles);
    v.set(`model${i}`, [+map.isModelSolid(i), contents[i], ...xyz(origin), ...xyz(angles)]);
  }
  return v;
}

/** What is not the same: a whole part, or for a list as long as before `[at, value, …]`. */
function changes(before: View, now: View) {
  const all: Record<string, unknown> = {};
  for (const key of before.keys()) if (!now.has(key)) all[key] = null;
  for (const [key, value] of now) {
    const old = before.get(key);
    if (JSON.stringify(old) === JSON.stringify(value) && before.has(key)) continue;
    if (Array.isArray(old) && Array.isArray(value) && old.length === value.length && typeof value[0] === "number") {
      const parts = value.flatMap((v, i) => (Object.is(old[i], v) || old[i] === v ? [] : [i, v]));
      if (parts.length < value.length) {
        all[`~${key}`] = parts;
        continue;
      }
    }
    all[key] = value;
  }
  return all;
}

/** Rounds what bots see while `f` runs. What was moved meanwhile stays where it is. */
function rounded(world: GameWorld, f: () => void) {
  const undo: (() => void)[] = [];
  const round = (v: Vec, by: number) => {
    for (const k of ["x", "y", "z"] as const) {
      const [old, now] = [v[k], Math.round(v[k] * by) / by];
      v[k] = now;
      undo.push(() => v[k] === now && (v[k] = old));
    }
  };
  world.forEachEntity((e: Entity) => {
    if (!e.isPlayer() && !(e instanceof BaseProjectile) && !(e instanceof TFPowerup)) return;
    round(e.origin, 64);
    round(e.velocity, 4);
    if (e.isPlayer()) round((e as Player).eyeAngles, 64);
  });
  f();
  for (const one of undo) one();
}

function run(seed: number) {
  const r = rng(seed * 131 + 11);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const mode = MODES[seed % 4]!;
  const name = `brain${seed}`;
  const file = makeMap(mode, seed + 100);
  writeFileSync(join(dirname(out), `${name}.bsp`), file);
  const map = loadMap(file, { name });
  clearNavCache();
  // In one of four the mesh is made while they play.
  const alone = seed % 4 === 3;
  const mesh = alone
    ? null
    : (() => {
        const g = new NavGenerator(map.bsp, map.collision, { hull: NAV_HULL_TF });
        while (!g.step(1e9));
        return g.result();
      })();
  const world = new GameWorld({
    map,
    options: {
      seed: seed + 1,
      rules: { waitingForPlayersTime: 0, preroundTime: 1, instantRespawn: seed % 2 === 0, respawnWaveTime: 4 },
    },
  });
  const game = gameModeForMap(world, name, mode as "ctf");
  if (game) world.setMode(game);
  if (mesh) provideNavMesh(world, mesh);
  const mgr = getBotManager(world);
  const settings: Record<string, unknown> = {};
  if (seed % 8 === 5) settings.force = mgr.forceClass = int(1, 9);
  if (seed % 4 === 2)
    for (const team of [2, 3]) {
      const line = Array.from({ length: int(3, 9) }, () => int(1, 9));
      mgr.classPreference.set(team, line);
      settings[`team${team}`] = line;
    }
  const bots: { player: Player; brain: TFBotBrain; level: string; seed: number | null; fixed: number }[] = [];
  const count = seed % 4 === 1 ? 14 : 10;
  for (let i = 0; i < count; i++) {
    const player = world.addPlayer(`Bot ${i}`, { bot: i !== 7 });
    player.requestTeam(2 + (i % 2));
    player.requestClass(int(1, 9));
    const level = LEVELS[(i + seed) % 4]!;
    const own = i % 3 === 0 ? int(1, 1e6) : null;
    const fixed = seed % 4 !== 1 ? [6, 5, 8, 9, 2, 4, 3, 7, 1, 8, 9][(i + seed) % 11]! : 0;
    if (fixed) mgr.fixedClass.set(player.id, fixed);
    bots.push({
      player,
      level,
      seed: own,
      fixed,
      brain: new TFBotBrain(player, { difficulty: level, ...(own === null ? {} : { seed: own }) }),
    });
  }

  let seen: View = new Map();
  let acts: unknown[] = [];
  const act = (id: number, what: number, a: number, b: number, change: () => unknown) => {
    const answer = change();
    const now = look(world);
    acts.push([id, what, a, b, changes(seen, now)]);
    seen = now;
    return answer;
  };
  Object.assign(globalThis, {
    botSpy: {
      build: (f: (p: Player, c: object) => unknown, p: Player, c: { objectType: number; objectMode: number }) =>
        act(p.id, 1, c.objectType, c.objectMode, () => f(p, c)),
      disguise: (f: (p: Player, c: number, t: number) => unknown, p: Player, cls: number, team: number) =>
        act(p.id, 2, cls, team, () => f(p, cls, team)),
    },
  });
  for (const { player } of bots) {
    const own = player.requestClass.bind(player);
    player.requestClass = (cls) => void act(player.id, 0, cls, 0, () => own(cls));
  }

  const ticks: unknown[] = [];
  const labels = new Map<string, number>();
  const done = new Map<string, number>();
  for (let tick = 0; tick < TICKS; tick++) {
    if (tick % 200 === 150 && r() < 0.5) world.brushes!.setModelSolid(world.brushes!.modelCount > 9 ? 9 : 1, r() < 0.5);
    rounded(world, () => {
      const now = look(world);
      const change = changes(seen, now);
      seen = now;
      acts = [];
      const keys: number[] = [];
      const said: unknown[] = [];
      for (const { player, brain } of bots) {
        const heard = world.events.length;
        const cmd = brain.think(world, player);
        keys.push(
          cmd.forwardMove,
          cmd.sideMove,
          cmd.upMove,
          cmd.buttons,
          cmd.weaponSelect,
          cmd.viewAngles.x,
          cmd.viewAngles.y,
        );
        for (const e of world.events.slice(heard))
          if (e.type === "voice" && e.player === player.id) said.push(player.id, e.line);
        labels.set(brain.stats.goalLabel, (labels.get(brain.stats.goalLabel) ?? 0) + 1);
        world.queueCommand(player.id, {
          ...cmd,
          viewAngles: { ...cmd.viewAngles },
          commandNumber: tick + 1,
          tickCount: world.tickCount,
          randomSeed: tick & 0x7fffffff,
        });
      }
      for (const [, what, a] of acts as number[][]) done.set(`${what}:${a}`, (done.get(`${what}:${a}`) ?? 0) + 1);
      const row: unknown[] = [change, hashNumbers(keys)];
      if (acts.length || said.length) row.push(acts);
      if (said.length) row.push(said);
      ticks.push(row);
    });
    world.step();
    // In some matches an Engineer is never short of metal, and a Medic often has a full charge.
    if (seed % 3 === 1)
      for (const { player } of bots) {
        if (player.playerClass === 9) player.ammo[3] = 200;
        const own = player.weapons[1];
        if (own instanceof Medigun && tick % 300 === 0) own.chargeLevel = 1;
      }
    world.events.length = 0;
  }
  const ends = bots.map(({ brain }) => [brain.stats.shots, brain.stats.distanceMoved, brain.stats.goalLabel]);
  if (process.env.DEBUG) {
    const kills = bots
      .map(
        (b) =>
          `${b.player.playerClass}/${b.player.team}:${b.player.stats.kills}/${b.player.stats.deaths}/${b.brain.stats.shots}`,
      )
      .join(" ");
    console.error(
      seed,
      mode,
      Object.fromEntries(labels),
      Object.fromEntries(done),
      kills,
      "mesh after",
      mgr.navGenTicks,
      "buildings",
      allObjects(world).length,
    );
  }
  return {
    map: `${name}.bsp`,
    alone,
    settings,
    bots: bots.map((b) => [b.player.id, b.level, b.seed, b.fixed]),
    genTicks: mgr.navGenTicks,
    ends,
    ticks,
  };
}

registerAllSimModules();
// A file for each: they are large.
for (let i = 0; i < RUNS; i++) writeFixture(out.replace(/\.json$/, `${i}.json`), run(i));
