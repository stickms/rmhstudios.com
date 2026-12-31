/**
 * Rounds of Laundry Sort played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`). An
 * act is what the hand does and how many frames pass after it. The state after it has every number of the score, and
 * every point of every garment and its speed as a hash of their bits: the two are equal to the last bit or not at all.
 * The player is a fair one who sometimes sweeps up an armful, picks the wrong bin, or points at nothing.
 */
import { CAMERA, DIFFICULTIES, FIXED_DT, MATCH_DURATIONS, binCenterX } from '@features/laundry-sort/engine/constants';
import { LaundryMatch } from '@features/laundry-sort/engine/match';
import { createRng } from '@features/laundry-sort/engine/rng';
import type { Ray } from '@features/laundry-sort/engine/solver';

/** A place in the room, in thousandths: whole numbers are read by both as they were written. */
type Place = [number, number, number];
interface Act {
  grab?: Place;
  aim?: Place;
  open?: true;
  finish?: true;
  /** Frames after it, and how long each is, in microseconds. */
  frames: number;
  each: number;
}

const place = (...at: Place) => at.map((v) => Math.round(v * 1000)) as Place;

function rayTo(at: Place): Ray {
  const [ox, oy, oz] = CAMERA.position;
  const [x, y, z] = [at[0] / 1000 - ox, at[1] / 1000 - oy, at[2] / 1000 - oz];
  const length = Math.sqrt(x * x + y * y + z * z);
  return { ox, oy, oz, dx: x / length, dy: y / length, dz: z / length };
}

/** FNV-1a over the bits of single-precision numbers. */
function bits(...all: Float32Array[]): number {
  let h = 0x811c9dc5;
  for (const of of all)
    for (const word of new Uint32Array(of.buffer, of.byteOffset, of.length)) h = Math.imul(h ^ word, 0x01000193);
  return h >>> 0;
}

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const dice = createRng(seed * 7919 + 13);
  const start = {
    seed: Math.imul(seed, 2654435761) >>> 0,
    seconds: MATCH_DURATIONS[seed % 3]!,
    difficulty: DIFFICULTIES[Math.floor(seed / 3) % 3]!,
    untimed: seed % 6 === 0,
  };
  const match = new LaundryMatch({ ...start, durationSec: start.seconds });
  yield [start];
  const state = () => ({
    stats: match.stats,
    finished: match.finished,
    events: match.events.map((e) => [e.type, e.garmentId, e.binIndex, e.points, e.combo]),
    garments: match.world.garments.map((g) => [
      g.id,
      g.kind,
      g.colorIndex,
      g.state,
      bits(g.pos, g.vel),
      match.world.heldIds.has(g.id),
    ]),
  });

  // A quick screen, a usual one, a slow one, and one that gives way.
  const each = [6944, 16667, 33333, 70000][seed % 4]!;
  let plan: Act[] = [];
  let elapsed = 0;
  while (!match.finished) {
    if (!plan.length) {
      const inAir = match.world.garments.filter((g) => g.state === 'falling' && g.cy > 1.2 && g.cy < 4.9);
      const some = () => ({ frames: 1 + dice.int(Math.ceil(400000 / each)), each });
      if (!inAir.length || dice.next() < 0.1) {
        plan = [{ ...(dice.next() < 0.3 && { grab: place(dice.range(-4, 4), dice.range(0, 5), 0) }), ...some() }];
        if (plan[0]!.grab) plan.push({ open: true, ...some() });
      } else {
        const want = dice.pick(inAir);
        const bin = dice.next() < 0.85 ? want.colorIndex : dice.int(4);
        plan.push({ grab: place(want.cx, want.cy, want.cz), frames: 1, each });
        for (let i = 0; i < 2 + dice.int(4); i++) {
          const at = place(binCenterX(bin) + dice.range(-0.3, 0.3), dice.range(1.6, 3.2), dice.range(-0.2, 0.2));
          plan.push({ ...(dice.next() < 0.3 && { grab: at }), aim: at, ...some() });
        }
        if (dice.next() < 0.1) plan.push({ aim: place(dice.range(-9, 9), dice.range(-3, 9), 0), ...some() });
        plan.push({ open: true, ...some() });
      }
    }
    const act = plan.shift()!;
    if (match.untimed && elapsed > 40) act.finish = true;
    if (act.grab) match.beginGrab(rayTo(act.grab));
    if (act.aim) match.moveGrab(rayTo(act.aim));
    if (act.open) match.endGrab();
    if (act.finish) match.finish();
    for (let i = 0; i < act.frames && !match.finished; i++) match.advance(act.each / 1e6);
    elapsed += Math.min((act.frames * act.each) / 1e6, act.frames * 3 * FIXED_DT);
    yield [act, state()];
  }
}
