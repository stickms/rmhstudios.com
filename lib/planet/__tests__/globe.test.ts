/** The tree the site is navigated by (../globe/tree.ts, ../globe/still.ts) and what colour a place opens in (../space/sets.ts). */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { SIDEBAR_NAV, SIDEBAR_PINNABLE } from '@/lib/sidebar-nav';
import { ORBIT, ease } from '../globe/ease';
import { still } from '../globe/still';
import { HALF, MOST, column, crown, limbs, seed, standStyle, wide, type Row } from '../globe/tree';
import { viewOf } from '../space/drawing';
import { setOf } from '../space/sets';
import views from '../space/views.json';

const read = (path: string) => readFileSync(join(process.cwd(), path), 'utf8');
const row = (text: string): Row =>
  text.startsWith('#') ? { room: text === '#' ? 0.42 : 0.8 } : { room: 1, wide: wide(text) };
const words = ['Feed', 'Inbox', 'Explore', 'Create', 'Games & Apps', 'News', 'Library', 'Communities', 'Store'];
const german = [
  'Startseite',
  'Posteingang',
  'Entdecken',
  'Spiele & Anwendungen',
  'Gemeinschaften',
  'Entwicklerbereich',
];

describe('the names on the globe', () => {
  it('stand where Rust puts them in the document, on the picture Rust draws', () => {
    const kept = JSON.parse(read('web-rs/crates/ui/src/shell/tree.json')) as {
      shape: 'column' | 'crown';
      here: number | null;
      rows: string[];
      styles: string[];
      still?: string;
      seed?: string;
    }[];
    expect(kept.length).toBeGreaterThan(3);
    for (const { shape, here, rows, styles, still: picture, seed: small } of kept) {
      const list = rows.map(row);
      const stands =
        shape === 'column'
          ? column(list, here)
          : crown(
              list.map((r) => r.wide!),
              here,
            );
      const css = stands.map((stand, i) =>
        Object.entries(standStyle(shape, stand, i))
          .map(([key, value]) => `${key}:${value}`)
          .join(';'),
      );
      expect(css).toEqual(styles);
      const places = list.flatMap((r, i) => (r.wide === undefined ? [] : [i]));
      const at = here === null ? null : places.indexOf(here);
      const knots = places.map((i) => stands[i]!.knot);
      if (picture) expect(still(shape, knots, at)).toBe(picture);
      if (small) expect(still('seed', seed(knots.length), at)).toBe(small);
    }
  });

  it('follow each other down the column without a gap or an overlap, inside the glass, each behind its light', () => {
    for (const list of [words, german])
      for (const held of [null, 0, 2, 5]) {
        const stands = column(list.map(row), 2, held);
        let end = -HALF;
        stands.forEach(({ y, high, at, size, knot }, i) => {
          expect(y - high / 2).toBeCloseTo(end, 6);
          end = y + high / 2;
          expect(size).toBeLessThanOrEqual(0.108);
          expect(at[0] + size * wide(list[i]!)).toBeLessThanOrEqual(Math.sqrt(1 - y * y));
          // The trunk is at 0.03, and the light's flower is 0.05 wide.
          expect(knot[0]).toBeGreaterThan(0.12);
          expect(at[0] - knot[0]).toBeGreaterThan(0.05);
        });
        expect(end).toBeCloseTo(HALF, 6);
      }
  });

  it('make room for a finger: the row it is on stays under it, and the name on it grows', () => {
    const rest = column(words.map(row), 0);
    rest.forEach((stand, i) => {
      const held = column(words.map(row), 0, i)[i]!;
      expect(Math.abs(held.at[1] - stand.y)).toBeLessThan(held.size * 0.6);
      expect(held.size).toBeGreaterThanOrEqual(stand.size);
    });
  });

  it('stand on a phone either side of the trunk, inside the glass, clear of the names over and under them', () => {
    for (const list of [words, german, [...words, 'Predictions', 'Developer', 'Services', 'Ventures']]) {
      const stands = crown(list.map(wide), 1);
      stands.forEach(({ at: [x, y], size, knot, high }, i) => {
        const half = (wide(list[i]!) * size) / 2;
        expect(Math.sign(x)).toBe(i % 2 ? 1 : -1);
        expect(Math.abs(x) - half, list[i]).toBeGreaterThanOrEqual(0.05 - 1e-9);
        expect(Math.hypot(Math.abs(x) + half, y), list[i]).toBeLessThan(1.02);
        expect(Math.hypot(...knot)).toBeLessThan(1);
        // The narrowest phone, 320px: a ball of 152 by 210. A row is as tall as a finger needs.
        if (list.length === 13) expect(high * 210).toBeGreaterThanOrEqual(44);
      });
    }
  });

  it('have a limb each, in every shape, and the last of a tree are the wild ones', () => {
    for (const many of [1, 2, 9, 13, MOST])
      for (const [x, y, fork, lean] of limbs('seed', seed(many))) {
        for (const number of [x, y, fork, lean]) expect(Number.isFinite(number)).toBe(true);
        expect(Math.hypot(x, y)).toBeLessThan(1);
      }
  });
});

it('the light goes over on the curve the stylesheet moves the ball on', () => {
  expect(read('app/globals/tokens-themes.css') + read('app/globals/base-interaction.css')).toMatch(
    new RegExp(`--ease-orbit: cubic-bezier\\(${ORBIT.join(', ')}\\)`),
  );
  expect([ease(-1), ease(0), ease(1), ease(2)]).toEqual([0, 0, 1, 1]);
  let last = 0;
  for (let t = 0; t <= 1; t += 0.05) {
    expect(ease(t)).toBeGreaterThanOrEqual(last);
    last = ease(t);
  }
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
