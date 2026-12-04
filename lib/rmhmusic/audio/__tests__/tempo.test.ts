import { describe, expect, it } from 'vitest';
import type { HeardNote } from '../notes-to-score';
import { estimateTempo } from '../tempo';

const at = (t: number): HeardNote => ({ startSec: t, durSec: 0.2, midi: 60, amp: 0.8 });
/** A tiny deterministic jitter, in seconds. */
const jitter = (i: number, size: number) => ((Math.sin(i * 12.9898) * 43758.5453) % 1) * size;

function rhythm(bpm: number, pattern: number[], bars: number, lead = 0.37, wobble = 0.012): HeardNote[] {
  const beat = 60 / bpm;
  const out: HeardNote[] = [];
  let i = 0;
  for (let b = 0; b < bars; b++) for (const p of pattern) out.push(at(lead + (b * 4 + p) * beat + jitter(i++, wobble)));
  return out;
}

describe('estimateTempo', () => {
  it.each([72, 100, 120, 140])('finds %d bpm from quarter and eighth notes, however late the first note is', (bpm) => {
    const got = estimateTempo(rhythm(bpm, [0, 1, 1.5, 2, 3, 3.5], 8));
    expect(got).not.toBeNull();
    expect(Math.abs(got!.bpm - bpm)).toBeLessThanOrEqual(1);
  });

  it('finds the tempo of a steady run of eighths', () => {
    const got = estimateTempo(
      rhythm(
        110,
        Array.from({ length: 8 }, (_, k) => k / 2),
        5,
      ),
    );
    expect(Math.abs(got!.bpm - 110)).toBeLessThanOrEqual(1);
  });

  it('is not thrown by a few stray notes', () => {
    const notes = [...rhythm(120, [0, 1, 2, 3], 8), at(1.23), at(5.71), at(9.07)];
    expect(Math.abs(estimateTempo(notes)!.bpm - 120)).toBeLessThanOrEqual(1);
  });

  it('gives up on too few notes and on notes with no pulse', () => {
    expect(estimateTempo([at(0), at(0.5), at(1)])).toBeNull();
    const scattered = Array.from({ length: 40 }, (_, i) => at(i * 0.61803 + Math.sin(i * 7.3) * 0.2 + (i % 5) * 0.173));
    expect(estimateTempo(scattered)).toBeNull();
  });

  it('ignores very quiet notes', () => {
    const quiet = rhythm(120, [0, 1, 2, 3], 4).map((n) => ({ ...n, amp: 0.05 }));
    expect(estimateTempo(quiet)).toBeNull();
  });
});
