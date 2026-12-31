/**
 * The recorder's half of the tick-by-tick comparison: hashes of f64 bit patterns, a seeded
 * generator for inputs, and writing a fixture. `tests/support` reads what this writes, and draws from the same generator.
 */
import { writeFileSync } from "node:fs";

const buf = new DataView(new ArrayBuffer(8));

/** FNV-1a over the little-endian bytes of each number; -0 counts as 0 and every NaN as one NaN. */
export function hashNumbers(values: readonly number[], h = 0x811c9dc5): number {
  for (const v of values) {
    buf.setFloat64(0, Number.isNaN(v) ? NaN : v + 0, true);
    for (let i = 0; i < 8; i++)
      h = Math.imul(h ^ buf.getUint8(i), 0x01000193) >>> 0;
  }
  return h >>> 0;
}

export const hashString = (s: string): number =>
  hashNumbers([...s].map((c) => c.charCodeAt(0)));

/** mulberry32: inputs only, never part of what is compared. */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export function writeFixture(path: string, value: unknown): void {
  writeFileSync(path, JSON.stringify(value) + "\n");
}
