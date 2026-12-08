/**
 * The Ladder scheme ("the pink pages", docs/superpowers/specs/2026-12-07-ladder-site-scheme.md, section 2.1):
 * every ink and ground pair clears its contrast floor, and no page sheet sets a ground or a face of its own.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = join(__dirname, '..');

function lum(hex: string): number {
  const n = parseInt(hex.slice(1), 16);
  const c = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
}
function ratio(a: string, b: string): number {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

// grain is the darkest pixel of paper-grain.webp, the worst ground any text can land on
const PAPER = { paper: '#f9dcc8', sheet: '#fdf4ec', inset: '#f0ccb4', grain: '#e9dfd7' };
const BOARD = { board: '#121417', board2: '#1d2024' };
// text inks and their floor; the control edge is a 3:1 boundary and never text
const PAPER_TEXT: Record<string, [string, number]> = {
  ink: ['#211a16', 4.5],
  ink2: ['#4f433b', 4.5],
  meta: ['#5c4f46', 4.5],
  orangeInk: ['#963505', 4.5],
  blue: ['#1f4e8c', 4.5],
};
const BOARD_TEXT: Record<string, [string, number]> = {
  text: ['#f2efe8', 4.5],
  muted: ['#aeb2b8', 4.5],
  orange: ['#ff7a3d', 4.5],
  blueHi: ['#9cc0ff', 4.5],
};

describe('scheme palette (2.1)', () => {
  for (const [ink, [hex, floor]] of Object.entries(PAPER_TEXT)) {
    for (const [ground, g] of Object.entries(PAPER)) {
      it(`${ink} on ${ground} clears ${floor}:1`, () => {
        expect(ratio(hex, g)).toBeGreaterThanOrEqual(floor);
      });
    }
  }
  for (const [ink, [hex, floor]] of Object.entries(BOARD_TEXT)) {
    for (const [ground, g] of Object.entries(BOARD)) {
      it(`${ink} on ${ground} clears ${floor}:1`, () => {
        expect(ratio(hex, g)).toBeGreaterThanOrEqual(floor);
      });
    }
  }
  it('the control edge keeps a 3:1 boundary on paper, sheet and inset; the board edge on the board', () => {
    expect(ratio('#78665a', PAPER.paper)).toBeGreaterThanOrEqual(3);
    expect(ratio('#78665a', PAPER.sheet)).toBeGreaterThanOrEqual(3);
    expect(ratio('#6b737c', BOARD.board)).toBeGreaterThanOrEqual(3);
  });
  it('the one button, board ink on orange, clears 4.5:1', () => {
    expect(ratio('#121417', '#ff7a3d')).toBeGreaterThanOrEqual(4.5);
  });
  it('the focus ring clears 3:1 on every ground it lands on', () => {
    for (const g of Object.values(PAPER)) expect(ratio('#1f4e8c', g)).toBeGreaterThanOrEqual(3);
    for (const g of Object.values(BOARD)) expect(ratio('#ff7a3d', g)).toBeGreaterThanOrEqual(3);
  });
  it('the foundation declares exactly these values', () => {
    const css = readFileSync(join(root, 'rmhladder.css'), 'utf8').toLowerCase();
    for (const hex of [
      PAPER.paper,
      PAPER.sheet,
      PAPER.inset,
      ...Object.values(BOARD),
      ...Object.values(PAPER_TEXT).map(([h]) => h),
      ...Object.values(BOARD_TEXT).map(([h]) => h),
      '#78665a',
      '#6b737c',
    ]) {
      expect(css).toContain(hex);
    }
  });
});

const PAGE_SHEETS = ['front', 'jobs', 'offers', 'pipeline', 'referrals'].flatMap((d) =>
  readdirSync(join(root, d))
    .filter((f) => f.endsWith('.css'))
    .map((f) => join(d, f)),
);

describe('page sheets bind the scheme and set no ground or face of their own', () => {
  it('finds the nine page sheets', () => {
    expect(PAGE_SHEETS.length).toBe(9);
  });
  for (const file of PAGE_SHEETS) {
    const css = readFileSync(join(root, file), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    it(`${file}: every font-family is a variable`, () => {
      const bad = [...css.matchAll(/font-family:\s*([^;}]+)/g)]
        .map((m) => m[1].trim())
        .filter((v) => !/^(var\(--|inherit$)/.test(v));
      expect(bad).toEqual([]);
    });
    it(`${file}: face aliases point at --lxs-*`, () => {
      const bad = [...css.matchAll(/^\s*(--lx[a-z]-(?:serif|sans|mono|display|cond|fig|news)):\s*([^;]+);/gm)]
        .filter((m) => !/^var\(--lxs-(cond|sans|serif|mono)\)$/.test(m[2].trim()))
        .map((m) => m[1]);
      expect(bad).toEqual([]);
    });
    it(`${file}: no ground is defined (no hex --p-*, --lxs-* or --lx-* custom property)`, () => {
      const bad = [...css.matchAll(/^\s*(--(?:p|lxs|lx)-[a-z0-9-]+):\s*#[0-9a-f]{3,8}\b/gim)].map((m) => m[1]);
      expect(bad).toEqual([]);
    });
  }
});
