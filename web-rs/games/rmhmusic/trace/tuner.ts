/**
 * Plays the tuner's TypeScript machine and writes what it did, for `tests/tuner.rs` to repeat in Rust.
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/rmhmusic/trace/tuner.ts [runs]
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import {
  tunerInitial,
  tunerStep,
  type TunerEvent,
  type TunerPreset,
} from '@/lib/rmhmusic/learn/tuner/machine';
import { readName, readPlacement } from '@/lib/rmhmusic/learn/tuner/read';

/** mulberry32. */
function dice(seed: number) {
  let a = seed | 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const lines: string[] = [];
const runs = Number(process.argv[2] ?? 12);
for (let seed = 1; seed <= runs; seed++) {
  const random = dice(seed);
  const preset: TunerPreset = seed % 2 ? 'chromatic' : 'guitar';
  let state = tunerInitial(preset);
  let time = 1000;
  let midi = 40 + random() * 30;
  const steps: unknown[] = [];
  for (let i = 0; i < 240; i++) {
    const r = random();
    let event: TunerEvent;
    if (r < 0.005) event = { type: 'preset', preset: random() < 0.5 ? 'chromatic' : 'guitar' };
    else if (r < 0.015) event = { type: 'reference', end: time + random() * 1500 };
    else if (r < 0.02) event = { type: 'reset' };
    else {
      time += random() < 0.05 ? 450 : 25;
      // A string held for a while, sometimes near another, sometimes an octave off, mostly in tune.
      if (random() < 0.04) midi = [40, 45, 50, 55, 59, 64, 69, 30 + random() * 60][Math.floor(random() * 8)]!;
      if (random() < 0.1) midi += (random() - 0.5) * 1.2;
      const wobble = (random() - 0.5) * (random() < 0.8 ? 0.08 : 0.5) + (random() < 0.03 ? 12 : 0);
      const freq = random() < 0.12 ? null : 440 * 2 ** ((midi + wobble - 69) / 12);
      event = {
        type: 'frame',
        frame: {
          time,
          freq,
          clarity: random() < 0.9 ? 0.95 : 0.5,
          rms: random() < 0.95 ? 0.1 : 0.005,
        },
      };
    }
    state = tunerStep(state, event);
    steps.push([event, state]);
  }
  lines.push(JSON.stringify({ preset, steps }));
}
const notes: unknown[] = [];
for (let midi = 12; midi <= 110; midi++) {
  notes.push([midi, readName(midi), readPlacement(midi, 'piano'), readPlacement(midi, 'guitar')]);
}
lines.push(JSON.stringify({ notes }));
writeFileSync(join(import.meta.dirname, '../tests/data/tuner.jsonl'), `${lines.join('\n')}\n`);
