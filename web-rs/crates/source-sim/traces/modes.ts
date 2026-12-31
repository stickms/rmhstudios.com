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
import { build } from "./modes-map";
import { hashNumbers, hashString, rng, writeFixture } from "./record";

// The weapons that are in Rust (`game::weapons::stock_kind`).
for (const name of [
  "scattergun",
  "shotgun_primary",
  "shotgun_soldier",
  "shotgun_hwg",
  "shotgun_pyro",
  "pistol",
  "pistol_scout",
  "smg",
  "syringegun_medic",
  "rocketlauncher",
  "grenadelauncher",
  "revolver",
  "pipebomblauncher",
  "bat",
  "shovel",
  "fireaxe",
  "club",
  "bonesaw",
  "bottle",
  "fists",
  "knife",
  "wrench",
  "minigun",
  "sniperrifle",
  "medigun",
  "invis",
  "pda_spy",
  "flamethrower",
])
  registerWeapon(
    `tf_weapon_${name}`,
    STOCK_WEAPON_FACTORIES[`tf_weapon_${name}`]!,
  );

const debug = (process.env.DEBUG ?? "").split(",").map(Number);
const num = (v: unknown): number =>
  typeof v === "string" ? hashString(v) : v === undefined ? 0 : Number(v);

function run(seed: number) {
  const r = rng(seed * 6151 + 29);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const kind = (seed - 1) % 6;
  const map = build(kind, r);
  const collision = new BrushWorld(map.boxes, map.models);
  const world = new GameWorld({
    map: {
      collision,
      entities: map.entities.map((kv) => new BspEntity(kv)),
    } as never,
    options: {
      seed: seed * 131,
      rules: {
        preroundTime: 1,
        respawnWaveTime: 2,
        bonusRoundTime: 3,
        waitingForPlayersTime: 1,
      },
    },
  });
  world.setMode(createGameModeForMap(world));
  const all = () =>
    (world as unknown as { entities: (Entity | undefined)[] }).entities;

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
      const points = all().filter(
        (e): e is Entity =>
          !!e && !e.removed && e.classname === "team_control_point",
      );
      // Mostly walk at a point worth taking.
      const wanted = points.filter(
        (e) => (e as unknown as { ownerTeam: number }).ownerTeam !== p.team,
      );
      const target =
        wanted.length && r() < 0.9
          ? wanted[(h.to + i) % Math.min(2, wanted.length)]!
          : points[h.to % points.length];
      if (r() < 0.06) {
        h.buttons =
          (r() < 0.15 ? 2 : 0) |
          (r() < 0.05 ? 4 : 0) |
          (r() < shooting ? 1 : 0);
        h.fwd = pick([450, 450, 450, 450, 0]);
        h.yaw = int(-180, 180);
      }
      if (target && r() < 0.7) {
        h.yaw = Math.round(
          (Math.atan2(
            target.origin.y - p.origin.y,
            target.origin.x - p.origin.x,
          ) *
            180) /
            Math.PI,
        );
        const d = Math.hypot(
          target.origin.x - p.origin.x,
          target.origin.y - p.origin.y,
        );
        h.fwd = d < 40 ? 0 : 450;
      }
      // Flags, their zones and the cart draw people.
      if (kind >= 4 && r() < 0.8) {
        const of = (cls: string) =>
          all().filter((e): e is Entity => !!e && !e.removed && e.classname === cls);
        let goal: Entity | undefined;
        if (kind === 4) {
          const carried = (p as unknown as { carriedFlag: number }).carriedFlag !== -1;
          goal = carried
            ? of("func_capturezone").find((z) => z.team === p.team)
            : of("item_teamflag").find((f) => f.team !== p.team);
        } else if (p.team === 3 || t % 1000 > 700) goal = of("func_tracktrain")[0];
        if (goal) {
          const at =
            goal.classname === "func_capturezone"
              ? { x: p.team === 2 ? -800 : 800, y: p.team === 2 ? -120 : 120 }
              : goal.origin;
          h.yaw = Math.round((Math.atan2(at.y - p.origin.y, at.x - p.origin.x) * 180) / Math.PI);
          h.fwd = Math.hypot(at.x - p.origin.x, at.y - p.origin.y) < 20 ? 0 : 450;
        }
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
        health: p.health,
        life: p.lifeState,
        area: p.capArea,
        captures: p.stats.captures,
        defenses: p.stats.defenses,
        respawnAt: (p as unknown as { respawnAt: number }).respawnAt,
      }))
        state.push([`p${p.id}.${n}`, v as number]);
    for (const e of all()) {
      if (!e || e.removed || e.id <= 32) continue;
      if (
        ![
          "team_control_point",
          "team_round_timer",
          "tf_objective_resource",
          "item_teamflag",
          "team_train_watcher",
          "func_tracktrain",
          "trigger_capture_area",
          "mapobj_cart_dispenser",
        ].includes(e.classname)
      ) {
        if (e.classname === "math_counter")
          state.push([
            `count${e.id}`,
            (e as unknown as { value: number }).value,
          ]);
        if (e.classname === "info_player_teamspawn")
          state.push([
            `spawn${e.id}`,
            +(e as unknown as { disabled: boolean }).disabled * 8 + e.team,
          ]);
        continue;
      }
      if (!e.netSchema()) continue;
      // Some writers ask whether the record has a field.
      const rec: Record<string, unknown> = Object.fromEntries(e.netSchema()!.fields.map((f) => [f.name, undefined]));
      e.writeNet(rec as never);
      for (const f of e.netSchema()!.fields)
        state.push([`e${e.id}.${f.name}`, num(rec[f.name])]);
    }
    const rules = world.rules;
    for (const [n, v] of Object.entries({
      state: rules.state,
      winner: rules.winningTeam,
      red: rules.teamScores[2]!,
      blue: rules.teamScores[3]!,
      setup: +rules.inSetup,
      overtime: +rules.inOvertime,
      remaining: rules.roundsRemaining,
      played: rules.roundsPlayed,
      waveRed: rules.teamRespawnWaveTimes[2]!,
      waveBlue: rules.teamRespawnWaveTimes[3]!,
    }))
      state.push([`rules.${n}`, v]);
    for (const [k, e] of world.drainEvents().entries()) {
      const ev = e as unknown as Record<string, unknown>;
      let what: string = e.type;
      if (e.type === "sound")
        what += ` ${ev.name} ${ev.entity ?? 0} ${ev.team ?? 0} ${ev.stop ? 1 : 0}`;
      if (e.type === "capture")
        what += ` ${ev.kind} ${ev.point} ${ev.pointName} ${ev.team} ${(ev.cappers as number[]).join(",")}`;
      if (e.type === "round")
        what += ` ${ev.kind} ${ev.state} ${ev.team ?? ""} ${ev.reason ?? ""} ${ev.time ?? ""}`;
      const kindName =
        e.type === "capture"
          ? `capture ${ev.kind}`
          : e.type === "round"
            ? `round ${ev.kind}`
            : e.type;
      reached[kindName] = (reached[kindName] ?? 0) + 1;
      state.push([`event${k}.${e.type}`, hashString(what)]);
    }
    if (debug[0] === seed && debug[1] === t)
      console.error(JSON.stringify(state));
    ticks.push(cmds);
    hashes.push(hashNumbers(state.map((s) => s[1])));
  }
  if (process.env.REACHED) console.log(seed, kind, JSON.stringify(reached));
  return {
    seed: seed * 131,
    boxes: map.boxes,
    models: map.models,
    entities: map.entities,
    joins,
    ticks,
    hashes,
  };
}

writeFixture(process.argv[2]!, {
  runs: Array.from({ length: Number(process.env.RUNS ?? 12) }, (_, i) =>
    run(i + 1),
  ),
});
