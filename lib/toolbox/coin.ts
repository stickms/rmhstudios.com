/** Coin flips, yes-or-no answers and random numbers, from the browser's secure random source. */

import { cryptoWords, randomInt, type WordSource } from '@/lib/toolbox/random';

export type Side = 'heads' | 'tails';

export function flipCoins(count: number, source: WordSource = cryptoWords): Side[] {
  const n = Math.max(1, Math.min(1000, Math.floor(count)));
  return Array.from({ length: n }, () => (randomInt(2, source) === 0 ? 'heads' : 'tails'));
}

export function tally(flips: readonly Side[]): { heads: number; tails: number; longestRun: number } {
  let heads = 0;
  let longest = 0;
  let run = 0;
  flips.forEach((f, i) => {
    if (f === 'heads') heads++;
    run = i > 0 && flips[i - 1] === f ? run + 1 : 1;
    longest = Math.max(longest, run);
  });
  return { heads, tails: flips.length - heads, longestRun: longest };
}

export type Answer = 'yes' | 'no' | 'maybe';

/** Yes or no, with an optional "maybe" for when the coin should not decide. */
export function decide(allowMaybe: boolean, source: WordSource = cryptoWords): Answer {
  const n = randomInt(allowMaybe ? 3 : 2, source);
  return n === 0 ? 'yes' : n === 1 ? 'no' : 'maybe';
}

export type NumbersResult = { ok: true; numbers: number[] } | { ok: false; reason: 'range' | 'count' | 'unique' };

/** `count` integers in `[min, max]`; with `unique` none repeats. */
export function randomNumbers(min: number, max: number, count: number, unique: boolean, source: WordSource = cryptoWords): NumbersResult {
  if (!Number.isInteger(min) || !Number.isInteger(max) || max < min || max - min + 1 > 2 ** 32) return { ok: false, reason: 'range' };
  if (!Number.isInteger(count) || count < 1 || count > 1000) return { ok: false, reason: 'count' };
  const size = max - min + 1;
  if (unique && count > size) return { ok: false, reason: 'unique' };
  const out: number[] = [];
  if (!unique) {
    for (let i = 0; i < count; i++) out.push(min + randomInt(size, source));
    return { ok: true, numbers: out };
  }
  // Floyd's algorithm: `count` distinct values without building the whole range.
  const chosen = new Set<number>();
  for (let j = size - count; j < size; j++) {
    const t = randomInt(j + 1, source);
    chosen.add(chosen.has(t) ? j : t);
  }
  for (const v of chosen) out.push(min + v);
  return { ok: true, numbers: out };
}
