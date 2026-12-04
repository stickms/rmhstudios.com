/**
 * The pulses (Sprint 16, 05; REF-F18, E3): seeded columns and speeds are stable per path, the four tail strokes' colours
 * step to the border token, nothing moves while the ambient clock is frozen, and the family stays on the floor.
 */
import { describe, expect, it } from 'vitest';
import { GRID_MAJORS, PULSE_SPEED, PULSE_TAIL } from '../constants';
import {
  hashString,
  pulseColumn,
  pulseHead,
  pulsePhase,
  pulseResidues,
  pulseSpeed,
  seeded,
} from '../families/floor-math';
import { CYCLE, HEAD_LEN, STROKES, createPulses, pulseInk, pulseStrokes, strokeD } from '../families/pulses';
import { INK, frame, makeCtx } from './floor-fakes';

describe('seeded choices', () => {
  it('are stable per path and differ between paths', () => {
    const a = hashString('/');
    expect(hashString('/')).toBe(a);
    expect(hashString('/explore')).not.toBe(a);
    expect(pulseResidues(a)).toEqual(pulseResidues(hashString('/')));
    expect(seeded(a, 7)).toBe(seeded(a, 7));
    expect(seeded(a, 7)).toBeGreaterThanOrEqual(0);
    expect(seeded(a, 7)).toBeLessThan(1);
    const diff = [...Array(20).keys()].some((i) => seeded(a, i) !== seeded(hashString('/explore'), i));
    expect(diff).toBe(true);
  });

  it('put a pulse on floor(GRID_MAJORS / 2) of the major columns, repeating every GRID_MAJORS', () => {
    for (const path of ['/', '/explore', '/post/42', '/u/someone']) {
      const seed = hashString(path);
      const res = pulseResidues(seed);
      expect(res).toHaveLength(Math.floor(GRID_MAJORS / 2));
      expect(new Set(res).size).toBe(res.length);
      const cols = [...Array(24).keys()].map((i) => i - 12);
      expect(cols.filter((c) => pulseColumn(seed, res, c))).toHaveLength(12);
      expect(pulseColumn(seed, res, 3)).toBe(pulseColumn(seed, res, 3 + GRID_MAJORS));
      expect(pulseColumn(seed, res, -2)).toBe(pulseColumn(seed, res, GRID_MAJORS - 2));
    }
  });

  it('give each column PULSE_SPEED ±15 % and a phase inside the cycle, the same on every visit', () => {
    const seed = hashString('/');
    for (let col = -10; col < 10; col += 1) {
      const v = pulseSpeed(seed, col, PULSE_SPEED);
      expect(v).toBeGreaterThanOrEqual(PULSE_SPEED * 0.85);
      expect(v).toBeLessThanOrEqual(PULSE_SPEED * 1.15);
      expect(pulseSpeed(seed, col, PULSE_SPEED)).toBe(v);
      const ph = pulsePhase(seed, col, CYCLE);
      expect(ph).toBeGreaterThanOrEqual(0);
      expect(ph).toBeLessThan(CYCLE);
    }
  });
});

describe('the pulse', () => {
  it('runs up the page (the head row falls) at its speed and repeats every cycle', () => {
    const a = pulseHead(500, 100, CYCLE, 0, 0);
    const b = pulseHead(500, 100, CYCLE, 1, 0);
    expect(a - b).toBeCloseTo(500, 5);
    expect(pulseHead(500, 100, CYCLE, 0, 1) - a).toBe(CYCLE);
    // Wraps: one cycle later is the same row.
    expect(pulseHead(500, 100, CYCLE, CYCLE / 500, 0)).toBeCloseTo(a, 5);
  });

  it('is a head and four tail strokes that cover exactly PULSE_TAIL, never a gradient', () => {
    const s = pulseStrokes(1000);
    expect(s.head).toEqual([1000, 1000 + HEAD_LEN]);
    expect(STROKES).toHaveLength(5);
    const tail = (['t0', 't1', 't2', 't3'] as const).map((k) => s[k]);
    expect(tail[0]![0]).toBe(1000 + HEAD_LEN);
    for (let i = 1; i < 4; i += 1) expect(tail[i]![0]).toBe(tail[i - 1]![1]);
    expect(tail[3]![1] - tail[0]![0]).toBe(PULSE_TAIL);
  });

  it('steps the tail from the muted ink to the border ink, the head in the ink', () => {
    const ink = pulseInk(INK);
    expect(ink.head).toBe(INK.text);
    expect([ink.t0, ink.t1, ink.t2, ink.t3]).toEqual([INK.muted, INK.muted, INK.border, INK.border]);
    expect(ink.t3).toBe(INK.border);
  });

  it('clips a stroke to its tile', () => {
    expect(strokeD(10, 100, 200, 120, 160)).toBe('M10 0V40');
    expect(strokeD(10, 100, 200, 300, 360)).toBe('');
    expect(strokeD(10, 100, 200, 90, 150)).toBe('M10 10V60');
  });
});

describe('the family', () => {
  const lines = (ctx: ReturnType<typeof makeCtx>) =>
    ctx.planes
      .filter((p) => !p.removed && p.node.style.display !== 'none')
      .map((p) => p.node.children.map((c) => c.getAttribute('d')).join('/'))
      .join('|');

  it('is an ambient tier 1 family that asks for the next frame only while ambient runs', () => {
    const fam = createPulses(() => '/');
    expect(fam.ambient).toBe(true);
    expect(fam.minTier).toBe(1);
    const ctx = makeCtx();
    fam.mount(ctx);
    expect(fam.frame(frame({ ambient: true }))).toBe(true);
    expect(fam.frame(frame({ ambient: false }))).toBe(false);
  });

  it('draws in the floor layer, in the five strokes, in the ink', () => {
    const fam = createPulses(() => '/');
    const ctx = makeCtx();
    fam.mount(ctx);
    fam.frame(frame({ time: 3 }));
    const live = ctx.planes.filter((p) => !p.removed);
    expect(live.length).toBeGreaterThan(0);
    expect(live.length).toBeLessThanOrEqual(64);
    expect(live.every((p) => p.layer === 'floor')).toBe(true);
    const strokes = new Set<string>();
    for (const p of live) for (const c of p.node.children) strokes.add(c.getAttribute('stroke') ?? '');
    expect([...strokes].sort()).toEqual(['ink-border', 'ink-muted', 'ink-text']);
    expect(fam.id).toBe('pulses');
  });

  it('moves with the clock, is the same for the same path, and does not move when the clock is frozen', () => {
    const a = createPulses(() => '/');
    const ctxA = makeCtx();
    a.mount(ctxA);
    a.frame(frame({ time: 1 }));
    const first = lines(ctxA);
    a.frame(frame({ time: 1, ambient: false }));
    a.frame(frame({ time: 1, ambient: false, now: 5000 }));
    expect(lines(ctxA)).toBe(first);
    const writes = ctxA.planes.reduce((n, p) => n + p.node.children.reduce((m, c) => m + c.writes, 0), 0);
    a.frame(frame({ time: 1, ambient: false, now: 9000 }));
    expect(ctxA.planes.reduce((n, p) => n + p.node.children.reduce((m, c) => m + c.writes, 0), 0)).toBe(writes);
    a.frame(frame({ time: 2 }));
    expect(lines(ctxA)).not.toBe(first);

    const b = createPulses(() => '/');
    const ctxB = makeCtx();
    b.mount(ctxB);
    b.frame(frame({ time: 1 }));
    expect(lines(ctxB)).toBe(first);

    const c = createPulses(() => '/explore');
    const ctxC = makeCtx();
    c.mount(ctxC);
    c.frame(frame({ time: 1 }));
    expect(lines(ctxC)).not.toBe(first);
  });

  it('removes everything on unmount', () => {
    const fam = createPulses(() => '/');
    const ctx = makeCtx();
    fam.mount(ctx);
    fam.frame(frame({ time: 1 }));
    fam.unmount();
    expect(ctx.layers.floor.children).toHaveLength(0);
  });
});
