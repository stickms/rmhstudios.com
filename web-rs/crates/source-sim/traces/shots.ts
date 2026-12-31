/**
 * Records hitbox traces and lag compensation for `tests/shots_traces.rs`. Run with
 * `web-rs/crates/source-sim/traces/run.sh shots`.
 */
import { LagCompensation } from "../../../../lib/tf2-game/sim/lagcomp";
import {
  createHitboxTraceResult,
  traceHitboxes,
} from "../../../../lib/tf2-game/sim/hitboxes";
import { hashNumbers, rng, writeFixture } from "./record";

const r = rng(21);
const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));

const hits = [];
const out = createHitboxTraceResult();
for (let i = 0; i < 3000; i++) {
  const origin = { x: int(-50, 50), y: int(-50, 50), z: int(0, 20) };
  const yaw = r() * 720 - 360,
    cls = int(0, 10),
    ducked = r() < 0.3;
  const at = () => ({
    x: origin.x + (r() - 0.5) * 200,
    y: origin.y + (r() - 0.5) * 200,
    z: origin.z + r() * 100 - 10,
  });
  const start = at();
  const through = {
    x: origin.x + (r() - 0.5) * 30,
    y: origin.y + (r() - 0.5) * 30,
    z: origin.z + r() * 85,
  };
  const end =
    r() < 0.7
      ? {
          x: start.x + (through.x - start.x) * 1.5,
          y: start.y + (through.y - start.y) * 1.5,
          z: start.z + (through.z - start.z) * 1.5,
        }
      : at();
  const hit = traceHitboxes(origin, yaw, cls, ducked, start, end, out);
  hits.push({
    in: [
      origin.x,
      origin.y,
      origin.z,
      yaw,
      cls,
      +ducked,
      start.x,
      start.y,
      start.z,
      end.x,
      end.y,
      end.z,
    ],
    out: hit
      ? [out.fraction, out.group, out.normal.x, out.normal.y, out.normal.z]
      : [],
  });
}

function lag(seed: number) {
  interface P {
    id: number;
    origin: { x: number; y: number; z: number };
    eyeAngles: { y: number };
    move: { ducked: boolean };
    alive: boolean;
    lerpTicks: number;
    latency: number;
    isBot: boolean;
    removed: boolean;
    setSize(): void;
  }
  const players: P[] = [1, 2, 3].map((id) => ({
    id,
    origin: { x: id * 100, y: 0, z: 0 },
    eyeAngles: { y: 0 },
    move: { ducked: false },
    alive: true,
    lerpTicks: 0,
    latency: 0,
    isBot: false,
    removed: false,
    setSize() {},
  }));
  const entities: (P | undefined)[] = [];
  for (const p of players) entities[p.id] = p;
  const world = {
    curtime: 0,
    tickCount: 0,
    entities,
    tickToTime: (t: number) => t * 0.015,
    forEachPlayer: (f: (p: P) => void) => players.forEach(f),
  };
  const comp = new LagCompensation(world as never);
  const steps = [];
  for (let t = 1; t < 500; t++) {
    world.tickCount = t;
    world.curtime = t * 0.015;
    const moves = players.map((p) => {
      p.origin.x += int(-8, 8);
      p.origin.y += int(-8, 8);
      p.origin.z = int(0, 10);
      if (r() < 0.02) p.origin.x += 200;
      p.eyeAngles.y = r() * 360 - 180;
      p.move.ducked = r() < 0.2;
      p.alive = r() > 0.01;
      return [
        p.origin.x,
        p.origin.y,
        p.origin.z,
        p.eyeAngles.y,
        +p.move.ducked,
        +p.alive,
      ];
    });
    comp.record();
    const reset = r() < 0.01 ? int(1, 3) : 0;
    if (reset) comp.reset(reset);
    const cmdTick = t - int(-3, 90),
      lerp = int(0, 8),
      latency = r() * (r() < 0.1 ? 3 : 0.3);
    const shooter = players[0]!;
    const seen = comp.withRewind(
      shooter as never,
      cmdTick,
      () =>
        players.map((p) => [
          p.origin.x,
          p.origin.y,
          p.origin.z,
          p.eyeAngles.y,
          +p.move.ducked,
        ]),
      { lerpTicks: lerp, latency },
    );
    steps.push({
      moves,
      reset,
      cmdTick,
      lerp,
      latency,
      hash: hashNumbers([
        comp.targetTime(cmdTick, { lerpTicks: lerp, latency }),
        ...seen.flat(),
      ]),
    });
  }
  return { seed, steps };
}

writeFixture(process.argv[2]!, { hits, lag: [lag(1), lag(2), lag(3)] });
