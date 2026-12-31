/**
 * Records the TypeScript `GameWorld` playing made KOTH, arena, five-point and attack/defend maps to their round
 * ends, for `tests/modes_traces.rs`. Run with `web-rs/crates/source-sim/traces/run.sh modes`; `DEBUG=seed,tick`
 * prints a tick.
 */
import { BspEntity } from "../../../../lib/tf2-game/formats/keyvalues";
import "../../../../lib/tf2-game/sim/entities";
import { createGameModeForMap } from "../../../../lib/tf2-game/sim/modes";
import { GameWorld } from "../../../../lib/tf2-game/sim/world";
import { registerWeapon } from "../../../../lib/tf2-game/sim/weapon-api";
import { STOCK_WEAPON_FACTORIES } from "../../../../lib/tf2-game/sim/weapons";
import type { Entity } from "../../../../lib/tf2-game/sim/entity";
import type { Player } from "../../../../lib/tf2-game/sim/player";
import { BrushWorld } from "./brush-world";
import { hashNumbers, hashString, rng, writeFixture } from "./record";

// The weapons that are in Rust (`game::weapons::stock_kind`).
for (const name of [
  "scattergun", "shotgun_primary", "shotgun_soldier", "shotgun_hwg", "shotgun_pyro", "pistol", "pistol_scout",
  "smg", "syringegun_medic", "rocketlauncher", "grenadelauncher", "revolver", "pipebomblauncher", "bat",
  "shovel", "fireaxe", "club", "bonesaw", "bottle", "fists", "knife", "wrench", "minigun", "sniperrifle", "medigun", "invis", "pda_spy", "flamethrower",
])
  registerWeapon(`tf_weapon_${name}`, STOCK_WEAPON_FACTORIES[`tf_weapon_${name}`]!);

const debug = (process.env.DEBUG ?? "").split(",").map(Number);
type Kv = [string, string][];

const num = (v: unknown): number =>
  typeof v === "string" ? hashString(v) : v === undefined ? 0 : Number(v);

/** A map of one kind: KOTH, arena, five points, or two attack/defend stages. */
function build(kind: number, r: () => number) {
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const L = 900;
  const boxes = [
    [-L, -256, -64, L, 256, 0],
    [-L - 64, -256, 0, -L, 256, 512],
    [L, -256, 0, L + 64, 256, 512],
    [-L, -320, 0, L, -256, 512],
    [-L, 256, 0, L, 320, 512],
  ];
  const models: number[][] = [];
  const entities: Kv[] = [[["classname", "worldspawn"]]];
  const add = (cls: string, kv: Record<string, string>) => entities.push([["classname", cls], ...Object.entries(kv)]);
  const count = kind === 0 || kind === 1 ? 1 : kind === 2 ? 5 : 4;
  const names = Array.from({ length: count }, (_, i) => `cp${i}`);
  const at = (i: number) => (count === 1 ? 0 : Math.round(-600 + (1200 * i) / (count - 1)));
  for (let i = 0; i < 16; i++) {
    const team = i % 2 ? 3 : 2;
    const side = team === 2 ? -1 : 1;
    add("info_player_teamspawn", {
      origin: `${side * (count === 1 ? int(250, 500) : int(720, 860))} ${int(-200, 200)} ${int(1, 30)}`,
      angles: `0 ${team === 2 ? 0 : 180} 0`,
      TeamNum: `${team}`,
    });
  }
  // Spawns tied to points and to rounds.
  if (kind === 2 || kind === 3) {
    for (let i = 0; i < count; i++)
      for (const team of [2, 3])
        add("info_player_teamspawn", {
          origin: `${at(i) + (team === 2 ? -90 : 90)} ${int(-200, 200)} 8`,
          TeamNum: `${team}`,
          controlpoint: names[i]!,
        });
  }
  if (kind === 3) {
    add("info_player_teamspawn", { origin: "-800 100 8", TeamNum: "2", round_redspawn: "stage_a" });
    add("info_player_teamspawn", { origin: "-500 100 8", TeamNum: "3", round_bluespawn: "stage_b" });
  }
  const unlocked = () => ({
    OnCapTeam1: "count,Add,1,0,-1",
    OnCapTeam2: "count,Add,100,0,-1",
    OnCapReset: "count,Add,3,0,-1",
    OnUnlocked: "count,Add,5,0,-1",
  });
  for (let i = 0; i < count; i++) {
    const owner =
      kind === 2 ? (i < 2 ? 2 : i > 2 ? 3 : 0) : kind === 3 ? 3 : 0;
    const previous: Record<string, string> = {};
    if (kind === 3 && i > 0) previous["team_previouspoint_2_0"] = names[i - 1]!;
    add("team_control_point", {
      targetname: names[i]!,
      origin: `${at(i)} 0 0`,
      point_default_owner: `${owner}`,
      point_index: `${i}`,
      point_printname: pick(["", `Point ${i}`, `Point ${i}`]),
      point_start_locked: kind === 1 ? "1" : "0",
      team_timedpoints_2: "1",
      team_model_2: "models/red.mdl",
      team_capsound_3: "Announcer.Cap",
      team_icon_2: "icon_red",
      spawnflags: `${pick([0, 0, 8])}`,
      ...previous,
      ...unlocked(),
      ...(kind === 0
        ? { OnOwnerChangedToTeam1: "tf_gamerules,SetRedKothClockActive,,0,-1", OnOwnerChangedToTeam2: "tf_gamerules,SetBlueKothClockActive,,0,-1" }
        : {}),
    });
    models.push([at(i) - 80, -100, 0, at(i) + 80, 100, 120]);
    add("trigger_capture_area", {
      model: `*${models.length}`,
      area_cap_point: names[i]!,
      area_time_to_cap: pick(["1", "2", "3"]),
      team_numcap_2: pick(["1", "1", "2"]),
      team_numcap_3: "1",
      team_cancap_2: "1",
      team_cancap_3: kind === 3 ? "1" : pick(["1", "1", "1"]),
      team_startcap_2: "1",
      team_spawn_2: pick(["0", "2", "-1"]),
      OnStartCap: "count,Add,7,0,-1",
      OnBreakCap: "count,Add,11,0,-1",
      OnEndCap: "count,Add,13,0,-1",
    });
  }
  add("math_counter", { targetname: "count" });
  add("team_control_point_master", {
    targetname: "master",
    ...(kind === 3 ? { cpm_restrict_team_cap_win: "3" } : {}),
    score_style: pick(["0", "1"]),
    caplayout: "0 1 2",
    OnWonByTeam1: "count,Add,1000,0,-1",
  });
  if (kind === 0) add("tf_logic_koth", { timer_length: pick(["12", "20"]), unlock_point: pick(["0", "3"]) });
  if (kind === 1) add("tf_logic_arena", { CapEnableDelay: "4", capenabledelay: "4", OnCapEnabled: "cp0,SetLocked,0,0,-1" });
  if (kind === 3) {
    add("team_control_point_round", { targetname: "stage_a", cpr_cp_names: "cp0 cp1", cpr_priority: "2", cpr_restrict_team_cap_win: "3", OnStart: "count,Add,17,0,-1" });
    add("team_control_point_round", { targetname: "stage_b", cpr_cp_names: "cp2 cp3", cpr_priority: "1", cpr_restrict_team_cap_win: "3", OnEnd: "count,Add,19,0,-1" });
  }
  if (kind === 3 || (kind === 2 && r() < 0.6)) {
    add("team_round_timer", {
      targetname: "clock",
      timer_length: `${pick([15, 25, 40])}`,
      max_length: pick(["0", "60"]),
      setup_length: kind === 3 ? "3" : "0",
      show_in_hud: "1",
      start_paused: "0",
      OnFinished: kind === 3 ? "win,RoundWin,,0,-1" : "count,Add,23,0,-1",
      OnSetupFinished: "count,Add,29,0,-1",
      On5SecRemain: "count,Add,31,0,-1",
    });
  }
  add("game_round_win", { targetname: "win", TeamNum: "2", force_map_reset: "1", OnRoundWin: "count,Add,37,0,-1" });
  return { boxes, models, entities, names };
}

function run(seed: number) {
  const r = rng(seed * 6151 + 29);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const kind = (seed - 1) % 4;
  const map = build(kind, r);
  const collision = new BrushWorld(map.boxes, map.models);
  const world = new GameWorld({
    map: { collision, entities: map.entities.map((kv) => new BspEntity(kv)) } as never,
    options: {
      seed: seed * 131,
      rules: { preroundTime: 1, respawnWaveTime: 2, bonusRoundTime: 3, waitingForPlayersTime: 1 },
    },
  });
  world.setMode(createGameModeForMap(world));
  const all = () => (world as unknown as { entities: (Entity | undefined)[] }).entities;

  const count = 8;
  const joins: number[][] = [];
  const players: Player[] = [];
  for (let i = 0; i < count; i++) {
    const team = i % 2 ? 3 : 2;
    // Seeds differ in how much fighting there is.
    const cls = pick([1, 1, 3, 4, 5, 6, 7, 2, 9]);
    joins.push([team, cls]);
    const p = world.addPlayer(`p${i}`);
    p.requestTeam(team);
    p.requestClass(cls);
    players.push(p);
  }
  const held = players.map(() => ({ buttons: 0, fwd: 450, yaw: 0, to: 0 }));
  const shooting = [0, 0.03, 0.15][seed % 3]!;
  const ticks: unknown[] = [];
  const hashes: number[] = [];
  const reached: Record<string, number> = {};
  for (let t = 0; t < 4000; t++) {
    const cmds: number[][] = [];
    players.forEach((p, i) => {
      const h = held[i]!;
      if (r() < 0.008) h.to = int(0, map.names.length - 1);
      const points = all().filter((e): e is Entity => !!e && !e.removed && e.classname === "team_control_point");
      // Mostly walk at a point worth taking.
      const wanted = points.filter((e) => (e as unknown as { ownerTeam: number }).ownerTeam !== p.team);
      const target = wanted.length && r() < 0.9 ? wanted[(h.to + i) % Math.min(2, wanted.length)]! : points[h.to % points.length];
      if (r() < 0.06) {
        h.buttons = (r() < 0.15 ? 2 : 0) | (r() < 0.05 ? 4 : 0) | (r() < shooting ? 1 : 0);
        h.fwd = pick([450, 450, 450, 450, 0]);
        h.yaw = int(-180, 180);
      }
      if (target && r() < 0.7) {
        h.yaw = Math.round((Math.atan2(target.origin.y - p.origin.y, target.origin.x - p.origin.x) * 180) / Math.PI);
        const d = Math.hypot(target.origin.x - p.origin.x, target.origin.y - p.origin.y);
        h.fwd = d < 40 ? 0 : 450;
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
        x: p.origin.x, y: p.origin.y, z: p.origin.z, health: p.health, life: p.lifeState, area: p.capArea,
        captures: p.stats.captures, defenses: p.stats.defenses, respawnAt: (p as unknown as { respawnAt: number }).respawnAt,
      }))
        state.push([`p${p.id}.${n}`, v as number]);
    for (const e of all()) {
      if (!e || e.removed || e.id <= 32) continue;
      if (!["team_control_point", "team_round_timer", "tf_objective_resource"].includes(e.classname)) {
        if (e.classname === "math_counter") state.push([`count${e.id}`, (e as unknown as { value: number }).value]);
        if (e.classname === "info_player_teamspawn")
          state.push([`spawn${e.id}`, +(e as unknown as { disabled: boolean }).disabled * 8 + e.team]);
        continue;
      }
      const rec: Record<string, unknown> = {};
      e.writeNet(rec as never);
      for (const f of e.netSchema()!.fields) state.push([`e${e.id}.${f.name}`, num(rec[f.name])]);
    }
    const rules = world.rules;
    for (const [n, v] of Object.entries({
      state: rules.state, winner: rules.winningTeam, red: rules.teamScores[2]!, blue: rules.teamScores[3]!,
      setup: +rules.inSetup, overtime: +rules.inOvertime, remaining: rules.roundsRemaining,
      played: rules.roundsPlayed, waveRed: rules.teamRespawnWaveTimes[2]!, waveBlue: rules.teamRespawnWaveTimes[3]!,
    }))
      state.push([`rules.${n}`, v]);
    for (const [k, e] of world.drainEvents().entries()) {
      const ev = e as unknown as Record<string, unknown>;
      let what: string = e.type;
      if (e.type === "sound") what += ` ${ev.name} ${ev.entity ?? 0} ${ev.team ?? 0} ${ev.stop ? 1 : 0}`;
      if (e.type === "capture") what += ` ${ev.kind} ${ev.point} ${ev.pointName} ${ev.team} ${(ev.cappers as number[]).join(",")}`;
      if (e.type === "round") what += ` ${ev.kind} ${ev.state} ${ev.team ?? ""} ${ev.reason ?? ""} ${ev.time ?? ""}`;
      const kindName = e.type === "capture" ? `capture ${ev.kind}` : e.type === "round" ? `round ${ev.kind}` : e.type;
      reached[kindName] = (reached[kindName] ?? 0) + 1;
      state.push([`event${k}.${e.type}`, hashString(what)]);
    }
    if (debug[0] === seed && debug[1] === t) console.error(JSON.stringify(state));
    ticks.push(cmds);
    hashes.push(hashNumbers(state.map((s) => s[1])));
  }
  if (process.env.REACHED) console.log(seed, kind, JSON.stringify(reached));
  return { seed: seed * 131, boxes: map.boxes, models: map.models, entities: map.entities, joins, ticks, hashes };
}

writeFixture(process.argv[2]!, { runs: Array.from({ length: Number(process.env.RUNS ?? 12) }, (_, i) => run(i + 1)) });
