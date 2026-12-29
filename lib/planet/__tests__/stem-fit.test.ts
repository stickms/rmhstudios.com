/**
 * Which places the desktop sidebar keeps when its window is short or the open page's index is long
 * (`lib/planet/stem-fit.ts`), and the stylesheet half of it.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { fitStem, stemHeight, type StemRow } from '../stem-fit';

/** The default stem: four words, then two groups behind a 16px hairline each, on 38px rows. */
const NAMES = ['feed', 'inbox', 'explore', 'create', 'games', 'news', 'library', 'developer', 'toolbox', 'services'];
const GROUP = [0, 0, 0, 0, 1, 1, 1, 2, 2, 2];
const HEADS = [0, 16, 16];
const ALL = 10 * 38 + 32;

function shown(open: string | null, room: number, local = 0, more = 0) {
  const rows: StemRow[] = NAMES.map((name, i) => ({
    size: 38,
    group: GROUP[i]!,
    keep: name === 'feed' || name === open,
  }));
  const fit = fitStem(rows, HEADS, room, local, more);
  return { names: NAMES.filter((_, i) => fit.shown[i]), groups: [...fit.groups].sort(), local: fit.local };
}

describe('fitStem', () => {
  it('shows every place when they fit, to the pixel', () => {
    expect(shown('feed', ALL).names).toEqual(NAMES);
    expect(shown('feed', ALL - 1).names).toEqual(NAMES.slice(0, -1));
  });

  it('keeps the open place and its whole index, and gives up the others from the last one up', () => {
    // 12 pinned tools: 8 + 12 * 28.
    const fit = shown('toolbox', 38 + 16 + 38 + 344 + 2 * 38, 344);
    expect(fit.names).toEqual(['feed', 'inbox', 'explore', 'toolbox']);
    expect(fit.local).toBe(344);
  });

  it('keeps Feed and the open place, and caps the index, when even they do not fit', () => {
    const fit = shown('toolbox', 400, 900);
    expect(fit.names).toEqual(['feed', 'toolbox']);
    expect(fit.local).toBe(400 - 38 - 16 - 38);
  });

  it('does the same for a word in the first list (Explore)', () => {
    const fit = shown('explore', 38 * 3 + 232, 232);
    expect(fit.names).toEqual(['feed', 'inbox', 'explore']);
    expect(fit.local).toBe(232);
  });

  it('keeps a hairline only for a group with a place in view', () => {
    expect(shown('toolbox', 300, 100).groups).toEqual([0, 2]);
  });

  it('pays for the "More" row only when a place gives way', () => {
    expect(shown('feed', ALL, 0, 38).names).toEqual(NAMES);
    expect(shown('feed', ALL - 1, 0, 38).names).toEqual(NAMES.slice(0, -2));
  });

  it('measures the whole stem: rows, the heads of the groups in use, and the index', () => {
    const rows: StemRow[] = NAMES.map((_, i) => ({ size: 38, group: GROUP[i]!, keep: false }));
    expect(stemHeight(rows, HEADS, 100)).toBe(ALL + 100);
  });

  it('leaves no hole: nothing after the first place that does not fit comes back', () => {
    for (let room = 0; room < 600; room += 7) {
      const rest = shown('toolbox', room, 120).names.filter((n) => n !== 'toolbox');
      expect(rest).toEqual(NAMES.filter((n) => n !== 'toolbox').slice(0, rest.length));
      expect(rest[0]).toBe('feed');
    }
  });
});

describe('the stylesheet', () => {
  const css = readFileSync(join(__dirname, '../../../components/shell/site-shell.css'), 'utf8');

  it('defines the heights the fit reads, and draws the rows from them', () => {
    for (const name of ['--stem-row', '--stem-break', '--stem-name', '--stem-moon']) {
      expect(css).toMatch(new RegExp(`${name}: \\d+px;`));
    }
    expect(css).toMatch(/\.site-sidebar__link \{[^}]*block-size: var\(--stem-row, 36px\);/);
    expect(css).toMatch(/li\[data-break\] \{\s*padding-block-start: var\(--stem-break\);/);
  });

  it('closes a place that gives way to nothing, and keeps the boxes round the links plain, so they follow the curve', () => {
    expect(css).toMatch(/li\[data-yield\] \{\s*block-size: 0;/);
    // A box that lays out or clips its children stands clear of the float's box instead of its shape.
    for (const box of ['.site-sidebar__sections', '.site-sidebar__more', '.site-sidebar__list']) {
      for (const [, rules] of css.matchAll(new RegExp(`\\n\\${box}(?:,[^{]*)? \\{([^}]*)\\}`, 'g'))) {
        expect(rules, box).not.toMatch(/display|overflow|contain|float/);
      }
    }
  });
});
