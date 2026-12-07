import { describe, expect, it } from 'vitest';
import { AUTHOR_RANKING, citedBy, getPaper, PAPERS, ANALYSIS, resonanceOf } from '../catalog';
import { callNumber, folioOf } from '../callnumber';
import { FIELDS } from '../fields';
import { contrastRatio, FIELD_DEEP, PAPER_GROUND } from '../palette';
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
