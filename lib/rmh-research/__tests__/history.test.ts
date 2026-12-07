import { describe, expect, it } from 'vitest';
import { AUTHORS, PAPERS } from '../catalog';
import { FIELDS } from '../fields';
import { chronicle, eras } from '../history';
import { isSectionId, SECTION_IDS } from '../params';
import { researchSitemapRoutes } from '../sitemap';

describe('chronicle', () => {
  const rows = chronicle();

  it('runs year by year with no gaps', () => {
    for (let i = 1; i < rows.length; i++) expect(rows[i]!.year).toBe(rows[i - 1]!.year + 1);
  });
  it('counts every paper and every appointment once', () => {
    expect(rows.reduce((s, r) => s + r.papers, 0)).toBe(PAPERS.length);
    expect(rows[rows.length - 1]!.total).toBe(PAPERS.length);
    expect(rows.reduce((s, r) => s + r.joined, 0)).toBe(AUTHORS.length);
  });
  it('opens every field that has a paper exactly once', () => {
    const opened = rows.flatMap((r) => r.opened);
    expect(new Set(opened).size).toBe(opened.length);
    for (const f of FIELDS) {
      if (PAPERS.some((p) => p.field === f.id)) expect(opened).toContain(f.id);
    }
  });
  it('never counts more crossings than references', () => {
    for (const r of rows) expect(r.crossings).toBeLessThanOrEqual(r.references);
  });
  it('names a lead paper from its own year', () => {
    for (const r of rows) if (r.lead) expect(r.lead.year).toBe(r.year);
  });
  it('groups into eras that cover every year once', () => {
    const grouped = eras(rows).flatMap((e) => e.rows.map((r) => r.year));
    expect(grouped).toEqual(rows.map((r) => r.year));
  });
});

describe('section ids', () => {
  it('accepts the four sections only', () => {
    for (const s of SECTION_IDS) expect(isSectionId(s)).toBe(true);
    for (const s of ['fields', 'archive', 'authors', 'r-index', 'psychology', 'reports', '']) expect(isSectionId(s)).toBe(false);
  });
  it('are in the sitemap with the cabinet plates', () => {
    const locs = researchSitemapRoutes().map((r) => r.loc);
    for (const s of SECTION_IDS) expect(locs).toContain(`/rmh-research/${s}`);
    for (const f of FIELDS) expect(locs).toContain(`/rmh-research/cabinet/${f.id}`);
    expect(new Set(locs).size).toBe(locs.length);
  });
});
