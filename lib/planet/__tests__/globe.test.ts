/** The names on the globe (../globe/lay.ts) and what colour a place opens in (../space/sets.ts). */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { SIDEBAR_NAV, SIDEBAR_PINNABLE } from '@/lib/sidebar-nav';
import { HALF, TYPE, lay, lens, wide, type Item } from '../globe/lay';
import { springEasing } from '../spring';
import { setOf, viewOf } from '../space/sets';
import views from '../space/views.json';

const read = (path: string) => readFileSync(join(process.cwd(), path), 'utf8');
const place = (word: string): Item => ({ room: 1, wide: wide(word) });
const words = ['Feed', 'Inbox', 'Explore', 'Create', 'Games & Apps', 'News', 'Library', 'Communities', 'Store'];
const row = (text: string): Item => (text.startsWith('#') ? { room: text === '#' ? 0.35 : 0.8 } : place(text));

describe('the names on the globe', () => {
  it('stand where Rust puts them in the document', () => {
    const kept = JSON.parse(read('web-rs/crates/ui/src/shell/lay.json')) as {
      middle: boolean;
      here: number | null;
      rows: string[];
      stands: [number, number][];
    }[];
    expect(kept.length).toBeGreaterThan(3);
    for (const { middle, here, rows, stands } of kept)
      lay(rows.map(row), { here, middle }).forEach(({ y, size }, i) => {
        expect(y).toBeCloseTo(stands[i]![0], 3);
        expect(size).toBeCloseTo(stands[i]![1], 3);
      });
  });

  it.each([true, false])('follow each other without a gap or an overlap, inside the ball (middle: %s)', (middle) => {
    for (const hand of [null, -0.9, -0.3, 0, 0.55, 0.82]) {
      const stands = lay(words.map(place), { here: 2, hand, middle });
      let end = -HALF;
      stands.forEach(({ y, high, size }, i) => {
        expect(y - high / 2).toBeCloseTo(end, 6);
        end = y + high / 2;
        // A word is no taller than its row and no wider than the ball is there.
        expect(size * TYPE).toBeLessThanOrEqual(high);
        const free = Math.sqrt(1 - y * y) * (middle ? 2 : 1);
        expect((size * TYPE * wide(words[i]!)) / 2).toBeLessThan(free);
      });
      expect(end).toBeCloseTo(HALF, 6);
    }
  });

  it("are where they were seen when a finger gets there, from anywhere on the phone's globe", () => {
    for (let from = -0.8; from <= 0.8; from += 0.1)
      lay(words.map(place), { here: 2, hand: from, middle: true }).forEach(({ y }, i) => {
        const there = lay(words.map(place), { here: 2, hand: y, middle: true })[i]!;
        expect(Math.abs(there.y - y), `${words[i]}, from ${from.toFixed(1)}`).toBeLessThan(there.high / 2);
      });
  });

  it('come nearer under a hand, and what is under it stays under it', () => {
    const rest = lay(words.map(place), { here: 0, middle: false });
    rest.forEach(({ y }, i) => {
      const held = lay(words.map(place), { here: 0, hand: y, middle: false })[i]!;
      expect(Math.abs(held.y - y)).toBeLessThanOrEqual(held.high / 2);
      expect(held.high).toBeGreaterThan(rest[i]!.high);
    });
    expect(lens(0.2, 0.2, 1.9)).toBe(0.2);
    expect(lens(HALF, 0.2, 1.9)).toBeCloseTo(HALF, 9);
    expect(lens(-HALF, 0.2, 1.9)).toBeCloseTo(-HALF, 9);
  });
});

describe('the space a place opens in', () => {
  it('is known for every place the globe carries', () => {
    const leaves = [
      ...SIDEBAR_NAV.flatMap((item) => ('children' in item ? item.children : [item])),
      ...SIDEBAR_PINNABLE,
    ];
    for (const { href } of leaves) expect(viewOf(setOf(href)!), href).toHaveLength(12);
    // One to a place, so that a colour is a place.
    const sets = leaves.map(({ href }) => setOf(href));
    expect(new Set(sets).size).toBe(sets.length);
  });

  it('is what Rust says of the same address, and is not guessed where the page has a colour of its own', () => {
    const arms = [...read('web-rs/crates/ui/src/ground.rs').matchAll(/\(([^()]*), _\) => "(\w+)",/g)];
    const first = (path: string) =>
      arms.find(([, names]) => names!.split('|').some((name) => name.trim() === JSON.stringify(path)))?.[2];
    for (const path of ['', 'games', 'c', 'messages', 'drafts', 'privacy', 'credits', 'explore', 'settings'])
      expect(setOf(`/${path}`), path).toBe(first(path));
    for (const path of ['/u/ada', '/tag/rust', '/altair']) expect(setOf(path)).toBeUndefined();
    expect(setOf('/ar/games')).toBe('games');
    for (const [, , set] of arms) expect(views).toHaveProperty(set!);
  });
});

it('a spring as an easing starts at rest and ends where it is sent', () => {
  const stops = springEasing(240, 24, 0.62)
    .match(/-?[\d.]+(?=[,)\s])/g)!
    .map(Number);
  expect(stops[0]).toBe(0);
  expect(stops.at(-1)).toBe(1);
});
