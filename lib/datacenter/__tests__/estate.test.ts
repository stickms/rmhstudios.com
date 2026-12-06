import { describe, expect, it } from 'vitest';
import { CAMPUS_IDS, CAMPUS_TITLES, isCampusId } from '../campus-ids';
import {
  campusById,
  CAMPUSES,
  FLEET_RENEWABLE,
  FLEET_WUE,
  TOTAL_HEAT_EXPORT_GWH,
  TOTAL_LAND_BANK_MW,
  TOTAL_MW,
} from '../campuses';
import { CAMPUS_COORDS, plate, rtt, rttPairs } from '../network';
import { datacenterSitemapRoutes } from '../sitemap';
import {
  ASHRAE_HIGH_C,
  COOLING_MODES,
  HALL_RACKS,
  HALL_ROWS,
  hallInlets,
  hallSummary,
  inletC,
  thermalBand,
} from '../thermal';

describe('campus slugs', () => {
  it('match the campus table one to one, in order', () => {
    expect(CAMPUSES.map((c) => c.id)).toEqual([...CAMPUS_IDS]);
    for (const c of CAMPUSES) expect(c.code.toLowerCase()).toBe(c.id);
  });

  it('give every slug an English title', () => {
    for (const id of CAMPUS_IDS) expect(CAMPUS_TITLES[id].length).toBeGreaterThan(0);
  });

  it('validate the route param', () => {
    for (const id of CAMPUS_IDS) expect(isCampusId(id)).toBe(true);
    for (const bad of ['', 'ASH-01', 'ash-1', 'ash-01 ', '../ash-01', 'lon-01', 'constructor', 'toString']) {
      expect(isCampusId(bad), bad).toBe(false);
    }
    expect(campusById('ash-01')?.code).toBe('ASH-01');
    expect(campusById('nope')).toBeUndefined();
  });
});

describe('estate figures', () => {
  it('sum the table', () => {
    expect(TOTAL_MW).toBe(148);
    expect(TOTAL_LAND_BANK_MW).toBe(210);
    expect(TOTAL_HEAT_EXPORT_GWH).toBe(14);
  });

  it('weight renewable share and WUE by contracted power', () => {
    expect(Math.round(FLEET_RENEWABLE * 100)).toBe(91);
    expect(FLEET_WUE.toFixed(2)).toBe('0.31');
  });

  it('keep every per-campus figure in range', () => {
    for (const c of CAMPUSES) {
      expect(c.renewable, c.id).toBeGreaterThanOrEqual(0);
      expect(c.renewable, c.id).toBeLessThanOrEqual(1);
      expect(c.wue, c.id).toBeGreaterThanOrEqual(0);
      expect(c.committed, c.id).toBeLessThanOrEqual(c.megawatts);
      expect(c.opened, c.id).toBeLessThanOrEqual(2026);
      // Spot grid power is reported as zero renewable, whatever the grid mix.
      if (c.supply === 'spot-grid') expect(c.renewable, c.id).toBe(0);
    }
  });
});

describe('backbone latency', () => {
  const codes = CAMPUSES.map((c) => c.code);

  it('covers every pair exactly once and reads the same both ways', () => {
    expect(rttPairs()).toHaveLength((codes.length * (codes.length - 1)) / 2);
    for (const a of codes) {
      expect(rtt(a, a)).toBeNull();
      for (const b of codes) if (a !== b) expect(rtt(a, b), `${a}→${b}`).toBe(rtt(b, a));
    }
    expect(rtt('ASH-01', 'LON-01')).toBeNull();
  });

  it('only names campuses in the table, with positive times', () => {
    for (const { a, b, ms } of rttPairs()) {
      expect(codes).toContain(a);
      expect(codes).toContain(b);
      expect(ms).toBeGreaterThan(0);
    }
  });

  it('plots every campus on the 1000×500 plate', () => {
    for (const code of codes) {
      expect(CAMPUS_COORDS[code], code).toBeDefined();
      const { x, y } = plate(code);
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThanOrEqual(1000);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y).toBeLessThanOrEqual(500);
    }
  });
});

describe('thermal window', () => {
  it('draws a full hall for every mode', () => {
    for (const mode of COOLING_MODES) {
      const grid = hallInlets(mode);
      expect(grid).toHaveLength(HALL_ROWS);
      for (const row of grid) expect(row).toHaveLength(HALL_RACKS);
    }
  });

  it('shows open air failing the dense rows and containment holding them', () => {
    expect(hallSummary('open-air').maxC).toBeGreaterThan(ASHRAE_HIGH_C);
    expect(hallSummary('open-air').inEnvelope).toBeLessThan(1);
    expect(hallSummary('contained-rdhx').inEnvelope).toBe(1);
    expect(hallSummary('direct-liquid').inEnvelope).toBe(1);
  });

  it('runs end-of-row racks hotter than their neighbours', () => {
    expect(inletC('open-air', 2, 0)).toBeGreaterThan(inletC('open-air', 2, 1));
  });

  it('bands temperatures at the envelope edges', () => {
    expect(thermalBand(18)).toBe('cool');
    expect(thermalBand(22.5)).toBe('cool');
    expect(thermalBand(22.6)).toBe('warm');
    expect(thermalBand(27)).toBe('warm');
    expect(thermalBand(27.1)).toBe('hot');
    expect(thermalBand(32.1)).toBe('over');
  });
});

describe('sitemap', () => {
  it('lists one page per campus', () => {
    expect(datacenterSitemapRoutes().map((r) => r.loc)).toEqual(
      CAMPUS_IDS.map((id) => `/rmh-datacenter/facilities/${id}`),
    );
  });
});
