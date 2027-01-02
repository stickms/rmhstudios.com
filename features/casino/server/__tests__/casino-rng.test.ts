import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createShoe as createBaccaratShoe } from '../../engine/baccarat/logic';
import { createShoe as createBlackjackShoe } from '../../engine/blackjack/logic';
import { createDeck } from '../../engine/holdem/logic';
import { DOUBLE_ZERO, spin } from '../../engine/roulette/logic';
import { generateRoomId } from '../room-seats';

/**
 * Casino outcomes must come from a CSPRNG. Math.random is V8's xorshift128+, whose state can be
 * recovered from observed outputs: a baccarat shoe is one contiguous run of ~415 draws and every
 * card is dealt face up, so a player who records a few hands could predict the rest of the shoe.
 */

const CASINO_DIR = join(__dirname, '..', '..');

function sourceFiles(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === '__tests__' || entry.name === 'ui') continue;
    const path = join(dir, entry.name);
    if (entry.isDirectory()) out.push(...sourceFiles(path));
    else if (/\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name)) out.push(path);
  }
  return out;
}

describe('casino randomness', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('no casino engine or server module calls Math.random', () => {
    const files = [...sourceFiles(join(CASINO_DIR, 'engine')), ...sourceFiles(join(CASINO_DIR, 'server'))];
    expect(files.length).toBeGreaterThan(10);
    const withoutComments = (src: string) => src.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
    const offenders = files
      .filter((file) => /\bMath\.random\b/.test(withoutComments(readFileSync(file, 'utf8'))))
      .map((file) => relative(CASINO_DIR, file));
    expect(offenders).toEqual([]);
  });

  it('shuffles every shoe and deck with crypto.getRandomValues', () => {
    const getRandomValues = vi.spyOn(globalThis.crypto, 'getRandomValues');
    const mathRandom = vi.spyOn(Math, 'random');

    const baccarat = createBaccaratShoe(8);
    expect(baccarat).toHaveLength(8 * 52);
    // One draw per Fisher-Yates step at least (rejection sampling may draw again).
    expect(getRandomValues.mock.calls.length).toBeGreaterThanOrEqual(8 * 52 - 1);

    getRandomValues.mockClear();
    expect(createBlackjackShoe(6)).toHaveLength(6 * 52);
    expect(getRandomValues.mock.calls.length).toBeGreaterThanOrEqual(6 * 52 - 1);

    getRandomValues.mockClear();
    expect(createDeck()).toHaveLength(52);
    expect(getRandomValues.mock.calls.length).toBeGreaterThanOrEqual(51);

    expect(mathRandom).not.toHaveBeenCalled();
  });

  it('keeps every card exactly once in a shuffled shoe', () => {
    const shoe = createBaccaratShoe(2);
    const counts = new Map<string, number>();
    for (const card of shoe) counts.set(`${card.rank}${card.suit}`, (counts.get(`${card.rank}${card.suit}`) ?? 0) + 1);
    expect(counts.size).toBe(52);
    expect([...counts.values()].every((n) => n === 2)).toBe(true);
  });

  it('spins the wheel with crypto.getRandomValues and maps all 38 pockets', () => {
    const mathRandom = vi.spyOn(Math, 'random');
    const words = [0, 36, 37];
    vi.spyOn(globalThis.crypto, 'getRandomValues').mockImplementation(
      <T extends ArrayBufferView | null>(array: T): T => {
        (array as unknown as Uint32Array)[0] = words.shift() ?? 0;
        return array;
      },
    );
    expect(spin()).toBe(0);
    expect(spin()).toBe(36);
    expect(spin()).toBe(DOUBLE_ZERO);
    expect(mathRandom).not.toHaveBeenCalled();
  });

  it('generates room IDs and join codes without Math.random', () => {
    const mathRandom = vi.spyOn(Math, 'random');
    const ids = new Set(Array.from({ length: 50 }, () => generateRoomId()));
    for (const id of ids) expect(id).toMatch(/^[ABCDEFGHJKLMNPQRSTUVWXYZ23456789]{5}$/);
    expect(ids.size).toBeGreaterThan(40);
    expect(mathRandom).not.toHaveBeenCalled();
  });
});
