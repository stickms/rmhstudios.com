/**
 * What `lane.ts` and `swing.ts` answer for seeded inputs, for `tests.rs` to hold the Rust to.
 *
 *   pnpm exec tsx web-rs/games/temple-of-joy/src/lane/trace.ts > web-rs/games/temple-of-joy/src/lane/cases.json
 */
import { bowlBallRadius } from '../../../../../lib/temple-of-joy/bowling';
import { PIN_SPOTS, hookForce, pinStanding, release } from '../../../../../lib/temple-of-joy/lane';
import { createSwing, feedSwing, resetSwing } from '../../../../../lib/temple-of-joy/swing';
import { mulberry32 } from '../../../../../lib/core/rng';

const next = mulberry32(7);
const between = (lo: number, hi: number) => lo + next() * (hi - lo);

const releases = Array.from({ length: 60 }, () => {
  const input = [between(-1.4, 1.4), between(-0.3, 1.3), between(-1.4, 1.4), Math.floor(between(0, 11))] as const;
  const radius = bowlBallRadius(input[3]);
  return { input: [input[0], input[1], input[2], radius], out: release(...input) };
});

const hooks = Array.from({ length: 20 }, (_, i) => {
  const spin = between(-34, 34);
  return { spin, onLane: i % 3 > 0, out: hookForce(spin, i % 3 > 0) };
});

const pins = Array.from({ length: 200 }, () => {
  const raw = [between(-0.3, 0.3), between(-1, 1), between(-0.3, 0.3), between(0.3, 1)];
  const size = Math.hypot(...raw);
  const [x, y, z, w] = raw.map((v) => v / size) as [number, number, number, number];
  const at = [between(-1.1, 1.1), between(-0.05, 0.4), between(17, 21)] as const;
  return { turn: [x, y, z, w], at, out: pinStanding({ x, y, z, w }, { x: at[0], y: at[1], z: at[2] }) };
});

/** Streams of samples: rests, swings and fidgets, with and without gravity taken out. */
const swings = Array.from({ length: 24 }, (_, run) => {
  const state = createSwing();
  const gravityFree = run % 2 === 0;
  let t = between(1, 5000);
  let strength = 1;
  return Array.from({ length: 220 }, (_, i) => {
    if (next() < 0.06) strength = next() < 0.5 ? between(0, 3) : between(6, 34);
    t += next() < 0.02 ? between(300, 1400) : between(12, 22);
    const sample = {
      x: between(-1, 1) * strength,
      y: between(-1, 1) * strength + (gravityFree ? 0 : 9.81),
      z: between(-1, 1) * strength,
      gravityFree,
      twist: between(-400, 400),
      t,
    };
    const reset = i % 90 === 89;
    if (reset) resetSwing(state);
    const out = feedSwing(state, sample);
    return { sample, reset, out, peak: state.peak, swinging: state.swinging, gy: state.gy };
  });
});

process.stdout.write(JSON.stringify({ spots: PIN_SPOTS, releases, hooks, pins, swings }) + '\n');
