/** What the comparisons share: the files of the game's own HUD, and dice. */
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const BASE = join(import.meta.dirname, '../../../../public/tf2-hud/base');

/** Every text file of the base, by its path in a project. */
export const FILES = readdirSync(BASE, { recursive: true, encoding: 'utf8' })
  .filter((path) => /\.(res|txt|vmt)$/.test(path) && path !== 'manifest.json')
  .sort();
export const PANELS = FILES.filter((path) => path.endsWith('.res'));

/** As the Rust side reads it (`tests/common/mod.rs`): a byte that is no UTF-8 is U+FFFD, a BOM stays. */
export function base(path: string): string | undefined {
  try {
    return new TextDecoder('utf-8', { ignoreBOM: true }).decode(readFileSync(join(BASE, path)));
  } catch {
    return undefined;
  }
}

/** mulberry32. */
export function dice(seed: number) {
  let s = seed | 0;
  const next = () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const upTo = (n: number) => Math.floor(next() * n);
  return { next, upTo, pick: <T>(list: readonly T[]): T => list[upTo(list.length)]! };
}
