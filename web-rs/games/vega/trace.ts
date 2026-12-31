/**
 * Games of Vega played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`). The players
 * are the balance simulation's (`__tests__/strategies.ts`), with waves called early now and then. Some games begin rich,
 * sturdy and far in, so that late specimens, bosses, victory, overtime and the cap come up. One act in ten is picked
 * blind, so that refusals are compared too. Every state holds the step's events, so effects and sounds are compared.
 */
import { MAP_ORDER, TOWER_ORDER } from "@features/vega/engine/data";
import { resetEntityIds } from "@features/vega/engine/Entities";
import { Simulation } from "@features/vega/engine/Simulation";
import { STRATEGIES } from "@features/vega/engine/__tests__/strategies";

type Act =
  | { place: { type: (typeof TOWER_ORDER)[number]; cx: number; cy: number } }
  | { upgrade: number }
  | { sell: number }
  | { mode: { id: number; mode: "first" | "strong" | "last" } }
  | { step: number }
  | "start"
  | "overtime"
  | "resume";

/** The state as Rust writes it. It drains the events. */
function snapshot(sim: Simulation) {
  // As serde writes the enum: `{ kill: { … } }`, and `"victory"` for one with nothing in it.
  const events = sim
    .drain()
    .map(({ t, ...rest }) => (Object.keys(rest).length ? { [t]: rest } : t));
  return {
    map: sim.mapId,
    seed: sim.seed,
    phase: sim.phase,
    wave: sim.wave,
    cleared: sim.cleared,
    serum: sim.serum,
    integrity: sim.integrity,
    score: sim.score,
    victoryShown: sim.victoryShown,
    time: sim.time,
    stats: { ...sim.stats, typesBuilt: [...sim.stats.typesBuilt] },
    active: sim.active.map((w) => ({
      plan: w.plan,
      clock: w.clock,
      next: w.next,
      leaked: w.leaked,
      early: w.early,
    })),
    towers: sim.entities.towers.map((t) => ({
      id: t.id,
      type: t.type,
      cx: t.cx,
      cy: t.cy,
      tier: t.tier,
      mode: t.targetMode,
      cooldown: t.cooldown,
      invested: t.totalInvested,
      dmg: t.damageDealt,
      kills: t.kills,
      buffDamage: t.buffDamage,
      buffRate: t.buffRate,
      stunTimer: t.stunTimer,
      beamTarget: t.beamTarget,
      firedAge: t.firedAge,
    })),
    enemies: sim.entities.enemies.map((e) => {
      const { def, ...rest } = e as unknown as Record<string, unknown>;
      void def;
      return rest;
    }),
    projectiles: sim.entities.projectiles.map((p) => ({
      id: p.id,
      x: p.x,
      y: p.y,
      from: p.from,
      target: p.target,
      duration: p.duration,
      age: p.age,
      tower: p.tower.id,
    })),
    events,
  };
}

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  let s = (seed * 7919 + 13) | 0;
  const next = () => {
    s = (Math.imul(s, 1103515245) + 12345) | 0;
    return ((s >>> 7) % 1_000_000) / 1_000_000;
  };
  const upTo = (n: number) => Math.floor(next() * n);
  const map = MAP_ORDER[seed % 3]!;
  const gameSeed = Math.imul(seed, 265443) >>> 1;
  let sim = new Simulation(map, gameSeed);
  // Every other game is strong; where it begins goes round the late rules.
  const strong = seed % 2 === 0;
  if (strong) {
    sim.serum = 4000 + upTo(20000);
    sim.integrity = 20 + upTo(200);
    sim.wave = sim.cleared = [0, 9, 14, 24, 37, 39, 98, 55][(seed >> 1) % 8]!;
    // Far enough in that only a run that cannot lose sees the cap.
    if (sim.wave === 98) {
      sim.integrity = 1_000_000;
      sim.serum = 60_000;
    }
  }
  yield [snapshot(sim)];
  const strategy =
    STRATEGIES[(["balanced", "balanced", "greedy", "spam"] as const)[upTo(4)]!];

  const out: [unknown, unknown][] = [];
  const run = (act: Act): boolean => {
    let ok = false;
    if (typeof act === "object" && "place" in act)
      ok = sim.place(act.place.type, act.place.cx, act.place.cy).ok;
    else if (
      typeof act === "object" &&
      ("upgrade" in act || "sell" in act || "mode" in act)
    ) {
      const id =
        "upgrade" in act ? act.upgrade : "sell" in act ? act.sell : act.mode.id;
      const t = sim.entities.towers.find((x) => x.id === id);
      if (t && "upgrade" in act) ok = sim.upgrade(t).ok;
      else if (t && "sell" in act) ok = sim.sell(t).ok;
      else if (t && "mode" in act) {
        sim.setTargetMode(t, act.mode.mode);
        ok = true;
      }
    } else if (act === "start") ok = sim.startWave();
    else if (act === "overtime") {
      ok = sim.phase === "victory";
      sim.continueOvertime();
    } else if (act === "resume") {
      const save = sim.save(0);
      if (save) {
        sim = Simulation.restore(JSON.parse(JSON.stringify(save)));
        ok = true;
      }
    } else {
      ok = sim.phase === "wave";
      for (let i = 0; i < act.step; i++) sim.step();
    }
    out.push([act, ok ? snapshot(sim) : null]);
    return ok;
  };

  /** A strategy buys by calling the simulation: each call is an act. */
  const shop = () => {
    const real = sim;
    const place = real.place;
    const upgrade = real.upgrade;
    real.place = (type, cx, cy) => {
      const result = place.call(real, type, cx, cy);
      out.push([
        { place: { type, cx, cy } },
        result.ok ? snapshot(real) : null,
      ]);
      return result;
    };
    real.upgrade = (tower) => {
      const result = upgrade.call(real, tower);
      out.push([{ upgrade: tower.id }, result.ok ? snapshot(real) : null]);
      return result;
    };
    strategy(real);
    real.place = place;
    real.upgrade = upgrade;
  };

  const blind = () => {
    const towers = sim.entities.towers;
    const id =
      towers.length && next() < 0.9
        ? towers[upTo(towers.length)]!.id
        : upTo(400);
    const pick = upTo(8);
    if (pick === 0)
      run({
        place: { type: TOWER_ORDER[upTo(8)]!, cx: upTo(20), cy: upTo(13) },
      });
    else if (pick === 1) run({ upgrade: id });
    else if (pick === 2) run({ sell: id });
    else if (pick === 3)
      run({
        mode: { id, mode: (["first", "strong", "last"] as const)[upTo(3)]! },
      });
    else if (pick === 4) run("start");
    else if (pick === 5) run("overtime");
    else if (pick === 6) run("resume");
    else run({ step: upTo(30) });
  };

  for (
    let turn = 0;
    turn < 700 && sim.phase !== "over" && sim.time < 900;
    turn++
  ) {
    if (next() < 0.1) blind();
    else if (sim.phase === "victory") run("overtime");
    else if (sim.phase === "build") {
      shop();
      // Sometimes the page is closed and opened again between waves.
      if (next() < 0.1) run("resume");
      run("start");
    } else {
      if (sim.canStartWave() && next() < 0.25) run("start");
      else if (next() < 0.03) shop();
      run({ step: 1 + upTo(90) });
    }
    yield* out.splice(0) as [unknown, unknown][];
  }
  resetEntityIds();
}
