/**
 * Runs of Nightrail ridden by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`). Every act
 * is a few frames with one input, at the frame times of several screens, or a pause. A simple driver reads the track
 * ahead; one act in ten is blind. Every other run carries so much cargo that it reaches the end, and every third one
 * has assists on.
 *
 * The state after an act is written as a digest of every one of its numbers, bit for bit: the rules use no function
 * whose last bit two machines may disagree on, so nothing is compared "within a distance".
 */
import {
  createRun,
  emptyInput,
  pauseRun,
  resumeRun,
  stepRun,
  type RunEvent,
  type RunState,
} from '@features/nightrail/engine/game';
import { LEVELS, LEVEL_ORDER } from '@features/nightrail/engine/levels';
import { sampleTrack } from '@features/nightrail/engine/track';
import type { InputState, TrickDirection } from '@features/nightrail/engine/types';

const DIRECTIONS: TrickDirection[] = ['up', 'down', 'left', 'right', 'upLeft', 'upRight', 'downLeft', 'downRight'];

const bits = new DataView(new ArrayBuffer(8));

/** As `tests/traces.rs` writes it: keys in order, every number as its sixteen hex digits. */
function exact(value: unknown): string {
  if (typeof value === 'number') {
    if (!Number.isFinite(value)) return 'null';
    bits.setFloat64(0, value === 0 ? 0 : value);
    return bits.getBigUint64(0).toString(16).padStart(16, '0');
  }
  if (Array.isArray(value)) return `[${value.map(exact).join(',')}]`;
  if (value === null || typeof value !== 'object') return JSON.stringify(value);
  const entries = Object.entries(value).filter(([, v]) => v !== undefined);
  entries.sort(([a], [b]) => (a < b ? -1 : 1));
  return `{${entries.map(([k, v]) => `${JSON.stringify(k)}:${exact(v)}`).join(',')}}`;
}

function fnv(text: string): string {
  let h = 0x811c9dc5;
  for (const byte of Buffer.from(text)) h = Math.imul(h ^ byte, 0x01000193);
  return (h >>> 0).toString(16).padStart(8, '0');
}

const projected = ({ level, points: _, ...rest }: RunState) => ({
  ...rest,
  level: level.id,
});
const digest = (run: RunState, events: RunEvent[]) => ({
  d: fnv(exact({ ...projected(run), events })),
});

/** mulberry32, the driver's own. */
function dice(seed: number) {
  let s = seed | 0;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), s | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function drive(run: RunState, r: () => number, held: InputState): InputState {
  const { train, level } = run;
  const input: InputState = { ...emptyInput() };
  const ahead = (rail: number, reach: number) =>
    run.features.filter(
      (f) =>
        !f.consumed &&
        f.s + f.length > train.s - 4 &&
        f.s < train.s + reach &&
        (f.rails.length === 0 || f.rails.includes(rail)),
    );
  const bad = (rail: number) =>
    ahead(rail, 45).filter((f) => f.kind === 'barrier' || f.kind === 'freight' || f.kind === 'gap');
  if (train.mode === 'grinding') {
    input.right = train.grindBalance > 0.15;
    input.left = train.grindBalance < -0.15;
    if (r() < 0.04) input.jump = true;
  } else {
    let want = train.rail;
    const rails = [...Array(level.rails).keys()];
    if (bad(train.rail).length) want = rails.find((x) => !bad(x).length) ?? train.rail;
    else if (r() < 0.15)
      want = rails.find((x) => ahead(x, 60).some((f) => f.kind === 'grindrail' || f.kind === 'charm')) ?? want;
    // Pressed and let go in turn: a rail is one press.
    if (want < train.rail && !held.left) input.left = true;
    if (want > train.rail && !held.right) input.right = true;
  }
  const roof = ahead(train.rail, 70).some((f) => f.kind === 'ceiling');
  const near = ahead(train.rail, 22).some((f) => f.kind === 'gap' || f.kind === 'barrier' || f.kind === 'freight');
  if (!roof && train.mode !== 'airborne') {
    if (near) input.jump = !(held.jump && train.jumpCharge > 0.4);
    else if (held.jump) input.jump = r() < 0.7;
    else input.jump = r() < 0.05;
  }
  const bend = Math.abs(sampleTrack(level.segments, train.s + 10).curvature) > 0.0015;
  input.drift = bend ? r() < 0.9 : r() < 0.05;
  input.boost = r() < 0.15;
  if (train.mode === 'airborne' && !train.trick && r() < 0.5) input.trick = DIRECTIONS[Math.floor(r() * 8)]!;
  else if (r() < 0.01) input.trick = DIRECTIONS[Math.floor(r() * 8)]!;
  return input;
}

function blind(r: () => number): InputState {
  return {
    left: r() < 0.3,
    right: r() < 0.3,
    drift: r() < 0.5,
    jump: r() < 0.4,
    boost: r() < 0.4,
    trick: r() < 0.3 ? DIRECTIONS[Math.floor(r() * 8)]! : null,
    pause: false,
    restart: false,
  };
}

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const r = dice(seed * 7919 + 13);
  const level = LEVELS[LEVEL_ORDER[seed % LEVEL_ORDER.length]!];
  const run = createRun(level, seed % 4 === 0 ? 1 : (seed * 2654435761) | 0);
  if (seed % 2) {
    run.train.cargo = run.train.maxCargo = 40;
    run.train.boostMeter = 1;
  }
  // And some carry one crate, so that the first mistake ends them.
  if (seed % 4 === 2) run.train.cargo = run.train.maxCargo = 1;
  if (seed % 3 === 0) {
    run.assist = {
      active: true,
      speedScale: seed % 6 === 0 ? 0.5 + r() * 0.5 : 1,
      calm: r() < 0.5,
      colorSafe: r() < 0.5,
      holdRepeat: r() < 0.5,
      untimed: r() < 0.7,
    };
  }
  yield [projected(run)];
  let held = emptyInput();
  const rate = [60, 120, 240, 144, 30][seed % 5]!;
  for (let act = 0; act < 700 && run.phase !== 'crashed' && run.phase !== 'runComplete'; act++) {
    if (run.phase === 'paused' ? r() < 0.4 : r() < 0.004) {
      const to = run.phase === 'paused' || r() < 0.2 ? 'resume' : 'pause';
      const done = to === 'resume' ? resumeRun(run) : pauseRun(run);
      yield [to, done ? digest(run, run.events) : null];
      continue;
    }
    // One game in four is driven badly, so that crates are lost and runs end in wrecks.
    const input = r() < (seed % 4 === 2 ? 0.6 : 0.1) ? blind(r) : drive(run, r, held);
    held = input;
    // Now and then a stalled frame.
    const dt = r() < 0.01 ? 0.3 : 1 / rate;
    const n = 1 + Math.floor(r() * (rate / 5));
    const events: RunEvent[] = [];
    let fed = input;
    for (let i = 0; i < n; i++) {
      stepRun(run, fed, dt);
      events.push(...run.events);
      fed = { ...fed, trick: null };
    }
    // Only what is held: the rest is what `Input` begins with.
    const said = Object.fromEntries(Object.entries(input).filter(([, v]) => v));
    yield [{ frames: { dt, n, input: said } }, digest(run, events)];
  }
}
