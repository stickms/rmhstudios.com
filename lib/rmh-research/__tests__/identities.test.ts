import { describe, expect, it } from 'vitest';
import { AUTHOR_RANKING, citedBy, fieldStats, getPaper, papersByAuthor, PAPERS, ANALYSIS, resonanceOf } from '../catalog';
import { callNumber, folioOf } from '../callnumber';
import { DIVISIONS, FIELDS, fieldsInDivision } from '../fields';
import { CARD_COLOURS, CARD_INK, cardStep, contrastRatio, DIVISION_FILL, FIELD_DEEP, FIELD_GROUND, FIELD_INK, MAP_INK, PAPER_GROUND } from '../palette';
import { buildCore, blockHeight } from '../strata';
import { nestedTreemap, squarify } from '../treemap';
import { citationWaffle, papersToRaise, resonanceWaffle } from '../waffle';
import { buildRiver } from '../river';
import { classifyCitation } from '../r-index';
import { buildSky, nearestStar, SKY_CENTRE, SKY_R_MAX } from '../sky';
import { fanStarts, nudgeLabels, slopeStyle } from '../slope';
import { FIELD_IDS } from '../types';

const fieldOrder = FIELDS.map((f) => f.id);

describe('palette', () => {
  it('gives every field an accent that holds 5.8:1 on the paper ground', () => {
    for (const id of FIELD_IDS) {
      expect(FIELD_DEEP[id], id).toBeTruthy();
      expect(contrastRatio(FIELD_DEEP[id], PAPER_GROUND), id).toBeGreaterThanOrEqual(5.8);
    }
  });
  it('keeps white type legible on every accent', () => {
    for (const id of FIELD_IDS) expect(contrastRatio(FIELD_DEEP[id], '#ffffff'), id).toBeGreaterThanOrEqual(5.8);
  });
});

describe('sky', () => {
  const sky = buildSky(PAPERS, fieldOrder, (id) => resonanceOf(id).score);
  it('has one star per paper and one line per citation, drawn from real data', () => {
    expect(sky.stars).toHaveLength(PAPERS.length);
    const refs = PAPERS.reduce((n, p) => n + new Set(p.refs).size, 0);
    expect(sky.edges.length).toBe(refs);
  });
  it('puts older work nearer the core and keeps every star in its field sector', () => {
    const radius = (s: { x: number; y: number }) => Math.hypot(s.x - SKY_CENTRE, s.y - SKY_CENTRE);
    const oldest = sky.stars.filter((s) => s.year === sky.from);
    const newest = sky.stars.filter((s) => s.year === sky.to);
    const mean = (xs: number[]) => xs.reduce((a, b) => a + b, 0) / xs.length;
    expect(mean(oldest.map(radius))).toBeLessThan(mean(newest.map(radius)));
    for (const s of sky.stars) {
      expect(radius(s)).toBeLessThanOrEqual(SKY_R_MAX + 10);
      const deg = ((Math.atan2(s.y - SKY_CENTRE, s.x - SKY_CENTRE) * 180) / Math.PI + 90 + 360) % 360;
      expect(Math.floor(deg / 30), s.id).toBe(fieldOrder.indexOf(s.field));
    }
  });
  it('sizes a star by resonance and is deterministic', () => {
    const again = buildSky(PAPERS, fieldOrder, (id) => resonanceOf(id).score);
    expect(again.stars).toEqual(sky.stars);
    const big = [...sky.stars].sort((a, b) => b.resonance - a.resonance)[0];
    const none = sky.stars.find((s) => s.resonance === 0);
    expect(big && none && big.r > none.r).toBe(true);
  });
  it('finds the nearest star within reach and none beyond it', () => {
    const s = sky.stars[10] as (typeof sky.stars)[number];
    expect(nearestStar(sky.stars, s.x + 1, s.y + 1, 6)?.id).toBe(s.id);
    expect(nearestStar(sky.stars, -500, -500, 6)).toBeNull();
  });
});

describe('river', () => {
  const sample = PAPERS.find((p) => citedBy(p.id).length >= 3);
  it('ends in a bar as tall as the paper resonance', () => {
    expect(sample).toBeTruthy();
    if (!sample) return;
    const analysis = ANALYSIS;
    const citing = citedBy(sample.id).map((q) => ({ id: q.id, kind: classifyCitation(q, sample, analysis) }));
    const river = buildRiver(citing);
    expect(river.ribbons).toHaveLength(citing.length);
    expect(river.score).toBe(resonanceOf(sample.id).score);
    expect(river.ribbons.filter((r) => r.cut === null)).toHaveLength(citing.filter((c) => c.kind === 'live' || c.kind === 'carried').length);
  });
  it('draws an empty river without throwing', () => {
    const river = buildRiver([]);
    expect(river.ribbons).toEqual([]);
    expect(river.height).toBeGreaterThan(0);
  });
  it('has a river for every paper that matches its resonance', () => {
    for (const p of PAPERS) {
      const citing = citedBy(p.id).map((q) => ({ id: q.id, kind: classifyCitation(q, p, ANALYSIS) }));
      expect(buildRiver(citing).score, p.id).toBe(resonanceOf(p.id).score);
    }
  });
});

describe('slope', () => {
  it('keeps labels apart, inside the bounds, and near what they wanted', () => {
    const wanted = [100, 100, 100, 102, 300, 301, 560];
    const got = nudgeLabels(wanted, 16, 0, 600);
    const sorted = [...got].sort((a, b) => a - b);
    for (let i = 1; i < sorted.length; i++) expect((sorted[i] as number) - (sorted[i - 1] as number)).toBeGreaterThanOrEqual(15.99);
    for (const g of got) {
      expect(g).toBeGreaterThanOrEqual(0);
      expect(g).toBeLessThanOrEqual(600);
    }
    expect(Math.abs((got[6] as number) - 560)).toBeLessThan(1);
  });
  it('handles a stack longer than the room', () => {
    const got = nudgeLabels(Array.from({ length: 10 }, () => 50), 20, 0, 100);
    expect(Math.min(...got)).toBeGreaterThanOrEqual(0);
    expect(Math.max(...got)).toBeLessThanOrEqual(100);
  });
  it('fans equal values around their height', () => {
    const got = fanStarts([2, 2, 2, 5], (v) => v * 10, 4);
    expect(got).toEqual([16, 20, 24, 50]);
  });
  it('names the line style from h and r', () => {
    expect(slopeStyle(2, 3)).toBe('up');
    expect(slopeStyle(3, 2)).toBe('down');
    expect(slopeStyle(2, 2)).toBe('level');
    expect(AUTHOR_RANKING.length).toBeGreaterThan(0);
  });
});

describe('call numbers', () => {
  it('numbers papers within their year from 1 and formats them', () => {
    const p = getPaper(PAPERS[0]?.id ?? '');
    expect(p).toBeTruthy();
    if (!p) return;
    expect(folioOf(p)).toBeGreaterThanOrEqual(1);
    expect(callNumber(p)).toMatch(/^[A-Z]+ \d{4}-\d{3}$/);
    const ids = new Set(PAPERS.map((x) => callNumber(x)));
    expect(ids.size).toBe(PAPERS.length);
  });
});

describe('chunk 2: palette additions', () => {
  it('holds ink at 7:1 on every field ground and every author card', () => {
    for (const id of FIELD_IDS) expect(contrastRatio(FIELD_GROUND[id], FIELD_INK), id).toBeGreaterThanOrEqual(7);
    for (const c of CARD_COLOURS) expect(contrastRatio(c, CARD_INK), c).toBeGreaterThanOrEqual(7);
  });
  it('holds white type at 5.5:1 on the four division fills, and ink on their tints', () => {
    for (const fill of Object.values(DIVISION_FILL)) {
      expect(contrastRatio(fill, '#ffffff'), fill).toBeGreaterThanOrEqual(5.5);
    }
    expect(contrastRatio('#e7e3f4', MAP_INK)).toBeGreaterThanOrEqual(12);
  });
  it('gives an author a stable card from the hash of the id', () => {
    expect(cardStep('amara-okafor')).toBe(cardStep('amara-okafor'));
    const steps = new Set(AUTHOR_RANKING.map((m) => cardStep(m.author.id)));
    expect(steps.size).toBeGreaterThanOrEqual(8);
    for (const s of steps) expect(s).toBeLessThan(CARD_COLOURS.length);
  });
});

describe('treemap', () => {
  const box = { x: 0, y: 0, w: 1000, h: 620 };
  it('tiles the box exactly with areas in proportion to the values', () => {
    const values = [14, 15, 14, 13, 13, 13, 13, 14, 14, 14, 15, 16];
    const rects = squarify(values, box);
    const total = values.reduce((a, b) => a + b, 0);
    const area = (r: { w: number; h: number }) => r.w * r.h;
    expect(rects.reduce((a, r) => a + area(r), 0)).toBeCloseTo(box.w * box.h, 3);
    values.forEach((v, i) => expect(area(rects[i]!) / (box.w * box.h)).toBeCloseTo(v / total, 6));
    for (const r of rects) {
      expect(r.x).toBeGreaterThanOrEqual(-1e-9);
      expect(r.y).toBeGreaterThanOrEqual(-1e-9);
      expect(r.x + r.w).toBeLessThanOrEqual(box.w + 1e-6);
      expect(r.y + r.h).toBeLessThanOrEqual(box.h + 1e-6);
    }
  });
  it('does not overlap any two plots', () => {
    const rects = squarify([9, 7, 6, 5, 3, 2, 1], box);
    for (let i = 0; i < rects.length; i++) {
      for (let j = i + 1; j < rects.length; j++) {
        const a = rects[i]!;
        const b = rects[j]!;
        const overlapW = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
        const overlapH = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
        expect(overlapW > 1e-6 && overlapH > 1e-6, `${i} and ${j}`).toBe(false);
      }
    }
  });
  it('keeps plots reasonably square, and keeps a zero value as a sliver', () => {
    const rects = squarify([40, 30, 20, 10], { x: 0, y: 0, w: 100, h: 100 });
    for (const r of rects) expect(Math.max(r.w / r.h, r.h / r.w)).toBeLessThan(3);
    const withZero = squarify([5, 0], { x: 0, y: 0, w: 100, h: 100 });
    expect(withZero[1]!.w * withZero[1]!.h).toBeGreaterThan(0);
  });
  it('lays the real archive out: four divisions, twelve fields inside their divisions', () => {
    const groups = DIVISIONS.map((d) => ({ values: fieldsInDivision(d).map((f) => fieldStats(f.id)?.papers ?? 0) }));
    const laid = nestedTreemap(groups, box, { top: 34, side: 6 });
    expect(laid).toHaveLength(4);
    laid.forEach(({ group, items }) => {
      for (const it of items) {
        expect(it.x).toBeGreaterThanOrEqual(group.x - 1e-6);
        expect(it.x + it.w).toBeLessThanOrEqual(group.x + group.w + 1e-6);
        expect(it.y).toBeGreaterThanOrEqual(group.y + 34 - 1e-6);
        expect(it.y + it.h).toBeLessThanOrEqual(group.y + group.h + 1e-6);
      }
    });
  });
});

describe('waffle', () => {
  it('builds a column per paper and one unit per resonant citation, doubled when carried', () => {
    const w = resonanceWaffle(
      [
        { live: 5, carried: 2 },
        { live: 3, carried: 0 },
      ],
      2,
    );
    expect(w.cols).toBe(2);
    expect(w.rows).toBe(7);
    const first = w.tiles.filter((t) => t.col === 0);
    expect(first.filter((t) => t.carried)).toHaveLength(2);
    expect(first.reduce((n, t) => n + t.h, 0)).toBe(7);
    expect(w.tiles.filter((t) => t.col === 1)).toHaveLength(3);
  });
  it('marks as the core exactly the tiles inside the r by r square', () => {
    const w = resonanceWaffle([{ live: 4, carried: 0 }, { live: 3, carried: 0 }, { live: 1, carried: 0 }], 2);
    expect(w.tiles.filter((t) => t.inside)).toHaveLength(4);
    expect(w.tiles.every((t) => !t.inside || (t.col < 2 && t.y < 2))).toBe(true);
  });
  it('agrees with the catalogue: the tiles inside an author’s square are r times r', () => {
    for (const m of AUTHOR_RANKING.slice(0, 20)) {
      const cols = papersByAuthor(m.author.id)
        .map((p) => resonanceOf(p.id))
        .sort((a, b) => b.score - a.score)
        .map((r) => ({ live: r.live, carried: r.carried }));
      const w = resonanceWaffle(cols, m.r);
      const inside = w.tiles.filter((t) => t.inside).reduce((n, t) => n + Math.min(t.h, m.r - t.y), 0);
      expect(inside, m.author.id).toBe(m.r * m.r);
    }
  });
  it('draws raw citations one tile each and says what would raise r', () => {
    const w = citationWaffle([3, 2, 2], 2);
    expect(w.tiles).toHaveLength(7);
    expect(w.tiles.filter((t) => t.inside)).toHaveLength(4);
    expect(papersToRaise([5, 3, 3, 1], 3)).toEqual({ next: 4, need: 3 });
    expect(papersToRaise([], 0)).toEqual({ next: 1, need: 1 });
  });
});

describe('strata', () => {
  it('lays a field’s papers in year columns with no gaps, and finds the quiet years', () => {
    for (const f of FIELDS) {
      const core = buildCore(PAPERS, f.id, getPaper, resonanceOf);
      const own = PAPERS.filter((p) => p.field === f.id);
      expect(core.columns.reduce((n, c) => n + c.blocks.length, 0), f.id).toBe(own.length);
      expect(core.columns).toHaveLength(core.last - core.first + 1);
      expect(core.quiet.every((y) => !own.some((p) => p.year === y))).toBe(true);
      expect(core.peak).toBeTruthy();
    }
  });
  it('draws an arc only between papers of the same field, newer to older, and an exit only to another field', () => {
    const f = FIELDS[0]!;
    const core = buildCore(PAPERS, f.id, getPaper, resonanceOf);
    for (const a of core.arcs) {
      expect(getPaper(a.from)!.field).toBe(f.id);
      expect(getPaper(a.to)!.field).toBe(f.id);
      expect(getPaper(a.from)!.year).toBeGreaterThanOrEqual(getPaper(a.to)!.year);
    }
    for (const e of core.exits) expect(e.field).not.toBe(f.id);
    expect(blockHeight(0, 8)).toBeLessThan(blockHeight(4, 8));
    expect(blockHeight(8, 8)).toBeGreaterThan(blockHeight(4, 8));
  });
});
