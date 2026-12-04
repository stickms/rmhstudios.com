/**
 * Headings stand up (Sprint 16, feature 10): which headings become standing words and the cap, the grapheme split and
 * the scripts that must not be split, the arrival spring's settling, the lean's bound, the wave's reach, the word's fit,
 * and the reading-line rule's geometry. Synthetic planes in node; what needs a browser (the pixels, the V-21 sweep, the
 * click on the floor) is in `testing/e2e/flyover.mjs --case standing-headings`.
 */
import { describe, expect, it } from 'vitest';
import {
  candidatesOf,
  copyMarkup,
  copyTree,
  easeTo,
  EXTRUDE_LAYERS,
  EXTRUDE_LAYERS_LOW,
  farEnough,
  fitWord,
  graphemes,
  GRAPHEME_MAX,
  layersFor,
  LEAN_MAX_DEG,
  LEAN_REACH,
  leanTarget,
  MAX_WORDS,
  noSplit,
  overlaps,
  pickWords,
  piecesOf,
  readingPlanes,
  SPLIT_MAX,
  SPRING_REST,
  springEnergy,
  springStep,
  STACK_GAP,
  uprightStand,
  waveLift,
  WAVE_AMP,
  WAVE_MS,
  WAVE_WIDTH,
  WORD_SHARE,
  WORD_SIZE,
  WORD_SIZE_MIN,
  WORD_SIZE_PHONE,
  wordText,
  type Candidate,
} from '../families/headings';
import type { Band, Plane, PlaneKind } from '../types';

const plane = (id: number, y: number, h: number, kind: PlaneKind = 'row', text = ''): Plane & { text: string } => ({
  id,
  el: null as unknown as HTMLElement,
  kind,
  rect: { x: 300, y, w: 600, h },
  pose: { lift: 0, stand: 0, yaw: 0, raise: 0 },
  band: -1,
  meta: { interactive: false },
  text,
});
const band = (id: string, start: number, label: string): Band => ({ id, start, end: start + 500, label, tone: 0 });
const textOf = (p: Plane): string => (p as Plane & { text: string }).text;

describe('which headings stand', () => {
  it('takes every band by its label, the page title and article h2s, and no station twice', () => {
    const planes = [
      plane(1, 40, 60, 'title', '  Notes   from the road '),
      plane(2, 300, 40, 'station', 'Today'),
      plane(3, 900, 40, 'heading', 'The long argument'),
      plane(4, 1400, 120, 'row', 'a post'),
    ];
    const bands = [band('today', 300, 'Today'), band('earlier', 1200, 'Earlier')];
    const out = candidatesOf(bands, planes, textOf);
    expect(out.map((c) => [c.kind, c.text, c.y])).toEqual([
      ['band', 'Today', 300],
      ['band', 'Earlier', 1200],
      ['title', 'Notes from the road', 40],
      ['heading', 'The long argument', 900],
    ]);
  });

  it('drops a heading that only repeats the band that starts at it, and an empty one', () => {
    const planes = [plane(1, 310, 40, 'heading', 'Today'), plane(2, 900, 40, 'heading', '   ')];
    expect(candidatesOf([band('today', 300, 'Today')], planes, textOf)).toHaveLength(1);
  });

  it('lets a later word give way when two would stand within STACK_GAP of each other (24: a month of two rows)', () => {
    // The question-of-the-day archive: its heading, then December (two rows), then November 70 px further down.
    const planes = [plane(1, 1000, 30, 'heading', 'Past questions')];
    const bands = [band('month-2026-12', 1040, 'December 2026'), band('month-2026-11', 1110, 'November 2026')];
    const out = candidatesOf(bands, planes, textOf);
    expect(out.map((c) => c.text)).toEqual(['Past questions']);
    // Far enough apart, every word stands.
    const apart = [band('a', 0, 'A'), band('b', STACK_GAP, 'B'), band('c', 2 * STACK_GAP, 'C')];
    expect(candidatesOf(apart, [], textOf).map((c) => c.text)).toEqual(['A', 'B', 'C']);
  });

  it('keeps the words inside the window and at most six, nearest the focus row first', () => {
    const cands: Candidate[] = Array.from({ length: 10 }, (_, i) => ({
      key: `b:${i}`,
      text: `Band ${i}`,
      y: 1000 + i * 120,
      kind: 'band' as const,
    }));
    const picked = pickWords(cands, { scrollY: 1000, h: 800 }, 1400, new Set());
    expect(picked).toHaveLength(MAX_WORDS);
    expect(MAX_WORDS).toBe(6);
    const distances = picked.map((c) => Math.abs(c.y - 1400));
    expect(distances).toEqual([...distances].sort((a, b) => a - b));
    expect(picked.map((c) => c.key)).toContain('b:3');
  });

  it('leaves out a word far outside the window, and lets one already standing stay a little longer', () => {
    const edge: Candidate = { key: 'b:a', text: 'Edge', y: 1000 - 0.6 * 800, kind: 'band' };
    const vp = { scrollY: 1000, h: 800 };
    expect(pickWords([edge], vp, 1400, new Set())).toHaveLength(0);
    expect(pickWords([edge], vp, 1400, new Set(['b:a']))).toHaveLength(1);
    expect(pickWords([{ ...edge, y: 20_000 }], vp, 1400, new Set(['b:a']))).toHaveLength(0);
  });

  it('on a phone a word stands only in the far field: its base well above the focus line on the screen', () => {
    expect(farEnough(100, 380, 844)).toBe(true);
    expect(farEnough(300, 380, 844)).toBe(false);
    expect(farEnough(380 - 0.2 * 844, 380, 844)).toBe(true);
  });
});

describe('the word as text', () => {
  it('collapses, trims and ellipsises beyond forty graphemes', () => {
    expect(wordText('  Yester\n day ')).toBe('Yester day');
    const long = 'x'.repeat(60);
    const cut = wordText(long);
    expect(graphemes(cut)).toHaveLength(GRAPHEME_MAX);
    expect(cut.endsWith('…')).toBe(true);
    expect(wordText('x'.repeat(GRAPHEME_MAX))).toBe('x'.repeat(GRAPHEME_MAX));
    expect(wordText('   ')).toBe('');
  });

  it('splits into graphemes, keeping a family emoji and a combined accent whole', () => {
    expect(graphemes('Today')).toEqual(['T', 'o', 'd', 'a', 'y']);
    expect(graphemes('éa')).toEqual(['é', 'a']);
    const family = '\u{1F468}‍\u{1F469}‍\u{1F467}';
    expect(graphemes(`a${family}`)).toEqual(['a', family]);
  });

  it('does not split Arabic or Devanagari (shaping), nor a long heading', () => {
    expect(noSplit('اليوم')).toBe(true);
    expect(noSplit('आज')).toBe(true);
    expect(noSplit('Today')).toBe(false);
    expect(piecesOf('اليوم')).toEqual(['اليوم']);
    expect(piecesOf('आज का दिन')).toEqual(['आज का दिन']);
    expect(piecesOf('Yesterday')).toHaveLength(9);
    expect(piecesOf('x'.repeat(SPLIT_MAX))).toHaveLength(SPLIT_MAX);
    expect(piecesOf('x'.repeat(SPLIT_MAX + 1))).toHaveLength(1);
    expect(piecesOf('')).toEqual([]);
  });

  it('sets a word at the full size when it fits and shrinks it to a share of the strip, never below the least size', () => {
    expect(fitWord('Today', 600, false).size).toBe(WORD_SIZE);
    expect(fitWord('Today', 600, true).size).toBe(WORD_SIZE_PHONE);
    const long = fitWord('A rather long section heading here', 600 * WORD_SHARE, false);
    expect(long.size).toBeLessThan(WORD_SIZE);
    expect(long.size).toBeGreaterThanOrEqual(WORD_SIZE_MIN);
    const huge = fitWord('x'.repeat(40), 120, false);
    expect(huge.size).toBe(WORD_SIZE_MIN);
    expect(huge.text.length).toBeLessThan(40);
  });
});

describe('the arrival spring', () => {
  it('settles: energy under 1e-3 within 1.2 s at 60 fps and at the clamped 30 fps', () => {
    for (const dt of [1 / 60, 1 / 30]) {
      let s = { x: 1, v: 0 };
      let t = 0;
      let first = -1;
      while (t < 1.2) {
        s = springStep(s, dt);
        t += dt;
        if (first < 0 && springEnergy(s) < 1e-3) first = t;
      }
      expect(first).toBeGreaterThan(0);
      expect(first).toBeLessThan(1.2);
      expect(springEnergy(s)).toBeLessThan(1e-3);
    }
  });

  it('starts a quarter turn behind, overshoots once (damping 0.69) and ends exactly at rest', () => {
    let s = { x: 1, v: 0 };
    let min = 1;
    for (let i = 0; i < 200; i += 1) {
      s = springStep(s, 1 / 60);
      min = Math.min(min, s.x);
    }
    expect(min).toBeLessThan(0);
    expect(min).toBeGreaterThan(-0.2);
    expect(s).toEqual({ x: 0, v: 0 });
    expect(SPRING_REST).toBeLessThan(1e-3);
  });

  it('a settled spring stays put and a zero step changes nothing', () => {
    expect(springStep({ x: 0, v: 0 }, 1 / 60)).toEqual({ x: 0, v: 0 });
    expect(springStep({ x: 1, v: 0 }, 0).x).toBeCloseTo(1, 6);
  });
});

describe('how far a word stands', () => {
  it('is a quarter turn on the flat sheet and only as much as keeps it upright where the sheet has curled up', () => {
    expect(uprightStand(0)).toBeCloseTo(Math.PI / 2, 9);
    expect(uprightStand((34 * Math.PI) / 180)).toBeCloseTo((56 * Math.PI) / 180, 9);
    expect(uprightStand((80 * Math.PI) / 180)).toBeCloseTo((10 * Math.PI) / 180, 9);
    // Never leaned over backward, never past the quarter turn.
    expect(uprightStand((95 * Math.PI) / 180)).toBe(0);
    expect(uprightStand(-0.5)).toBeCloseTo(Math.PI / 2, 9);
  });
});

describe('the pointer lean', () => {
  const centre = { x: 640, y: 400 };
  it('is zero without a pointer or beyond 0.4 viewport heights, and bounded by 8 degrees', () => {
    expect(leanTarget(null, centre, 1280, 800)).toBe(0);
    expect(leanTarget({ x: 640, y: 400 + 0.41 * 800 }, centre, 1280, 800)).toBe(0);
    const max = (LEAN_MAX_DEG * Math.PI) / 180;
    expect(leanTarget({ x: 5000, y: 400 }, centre, 1280, 800)).toBeCloseTo(max, 9);
    expect(leanTarget({ x: -5000, y: 400 }, centre, 1280, 800)).toBeCloseTo(-max, 9);
    for (let x = 0; x <= 1280; x += 64) {
      expect(Math.abs(leanTarget({ x, y: 400 + 0.39 * 800 }, centre, 1280, 800))).toBeLessThanOrEqual(max + 1e-12);
    }
    expect(LEAN_REACH).toBe(0.4);
  });

  it('turns toward the pointer: right of the word is positive, left negative, over it zero', () => {
    expect(leanTarget({ x: 900, y: 400 }, centre, 1280, 800)).toBeGreaterThan(0);
    expect(leanTarget({ x: 300, y: 400 }, centre, 1280, 800)).toBeLessThan(0);
    expect(leanTarget({ x: 640, y: 400 }, centre, 1280, 800)).toBe(0);
  });

  it('eases to its target and arrives exactly', () => {
    let v = 0;
    const target = 0.1;
    let t = 0;
    while (v !== target && t < 1) {
      v = easeTo(v, target, 1 / 60);
      t += 1 / 60;
    }
    expect(v).toBe(target);
    expect(t).toBeLessThan(0.5);
    expect(easeTo(0, 0.1, 0.16)).toBeGreaterThan(0.09);
  });
});

describe('the sheet-click wave', () => {
  const n = 9;
  const lifts = (origin: number, u: number): number[] => Array.from({ length: n }, (_, i) => waveLift(i, origin, n, u));

  it('is nothing before it starts and after it ends, and never exceeds the amplitude', () => {
    expect(WAVE_MS).toBe(600);
    expect(lifts(4, 0).every((v) => v === 0)).toBe(true);
    expect(lifts(4, 1).every((v) => v === 0)).toBe(true);
    for (let k = 1; k < 100; k += 1) {
      for (const v of lifts(4, k / 100)) expect(Math.abs(v)).toBeLessThanOrEqual(WAVE_AMP);
    }
  });

  it('travels out from the clicked letter: at first only its neighbours move, and the front never outruns the time', () => {
    const early = lifts(4, 0.1);
    expect(early[4]).not.toBe(0);
    expect(early[0]).toBe(0);
    expect(early[8]).toBe(0);
    // The wave only ever touches letters the front has reached: distance < u * (n + width).
    for (let k = 1; k < 100; k += 1) {
      const u = k / 100;
      lifts(4, u).forEach((v, i) => {
        if (v !== 0) expect(Math.abs(i - 4)).toBeLessThan(u * (n + WAVE_WIDTH));
      });
    }
    // Every letter gets moved by the wave at some time before it ends.
    for (let i = 0; i < n; i += 1) {
      let moved = false;
      for (let k = 1; k < 200; k += 1) if (waveLift(i, 4, n, k / 200) !== 0) moved = true;
      expect(moved).toBe(true);
    }
    expect(WAVE_WIDTH).toBe(3);
  });

  it('moves a word kept in one piece too, and a click at either end reaches the far end', () => {
    let moved = false;
    for (let k = 1; k < 100; k += 1) if (waveLift(0, 0, 1, k / 100) !== 0) moved = true;
    expect(moved).toBe(true);
    for (const origin of [0, n - 1]) {
      for (let i = 0; i < n; i += 1) {
        let any = false;
        for (let k = 1; k < 200; k += 1) if (waveLift(i, origin, n, k / 200) !== 0) any = true;
        expect(any).toBe(true);
      }
    }
  });
});

describe('the reading line', () => {
  const rows = [plane(1, 0, 200), plane(2, 200, 200), plane(3, 400, 200), plane(4, 600, 200)];

  it('finds the row that holds the focus line and the row before it', () => {
    expect(readingPlanes(rows, 450).map((p) => p.id)).toEqual([3, 2]);
    expect(readingPlanes(rows, 50).map((p) => p.id)).toEqual([1]);
  });

  it('never counts a station, the title or a heading as a row', () => {
    const mixed = [plane(1, 0, 100), plane(2, 100, 40, 'station'), plane(3, 140, 200), plane(4, 340, 40, 'heading')];
    expect(readingPlanes(mixed, 200).map((p) => p.id)).toEqual([3, 1]);
    expect(readingPlanes([], 100)).toEqual([]);
  });

  it('tests boxes for overlap with a margin', () => {
    const a = { l: 0, t: 0, r: 100, b: 50 };
    expect(overlaps(a, { l: 50, t: 40, r: 150, b: 90 })).toBe(true);
    expect(overlaps(a, { l: 0, t: 60, r: 100, b: 90 })).toBe(false);
    expect(overlaps(a, { l: 0, t: 60, r: 100, b: 90 }, 20)).toBe(true);
  });
});

describe('the copy', () => {
  it('is the face and six stroked layers stepping back two pixels, in the same pieces', () => {
    const tree = copyTree(['T', 'o']);
    const body = tree.children?.[0];
    const rows = body?.children ?? [];
    expect(rows).toHaveLength(1 + EXTRUDE_LAYERS);
    expect(rows[0]?.attrs.class).toContain('fly-hd-face');
    expect(rows.slice(1).map((r) => r.attrs.style)).toEqual([
      'transform:translateZ(-2px)',
      'transform:translateZ(-4px)',
      'transform:translateZ(-6px)',
      'transform:translateZ(-8px)',
      'transform:translateZ(-10px)',
      'transform:translateZ(-12px)',
    ]);
    for (const r of rows) expect(r.children?.map((c) => c.text)).toEqual(['T', 'o']);
  });

  it('at tier 1 is the face and three layers twice as far apart, as deep as at the higher tiers', () => {
    expect(layersFor(1)).toBe(EXTRUDE_LAYERS_LOW);
    expect(layersFor(0)).toBe(EXTRUDE_LAYERS_LOW);
    expect(layersFor(2)).toBe(EXTRUDE_LAYERS);
    expect(layersFor(3)).toBe(EXTRUDE_LAYERS);
    const rows = copyTree(['T', 'o'], layersFor(1)).children?.[0]?.children ?? [];
    expect(rows).toHaveLength(1 + EXTRUDE_LAYERS_LOW);
    expect(rows.slice(1).map((r) => r.attrs.style)).toEqual([
      'transform:translateZ(-4px)',
      'transform:translateZ(-8px)',
      'transform:translateZ(-12px)',
    ]);
  });

  it('escapes member text and carries no markup of its own from it', () => {
    const html = copyMarkup(copyTree(['<b>', '&"']));
    expect(html).not.toContain('<b>');
    expect(html).toContain('&lt;b&gt;');
    expect(html).toContain('&amp;&quot;'.replace('&quot;', '"'));
  });
});
