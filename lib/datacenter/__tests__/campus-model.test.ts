import { describe, expect, it } from 'vitest';
import { CAMPUSES } from '../campuses';
import {
  STRETCH_MAX,
  STRETCH_MIN,
  TARGET_FRACTION,
  accentVar,
  codeStretch,
  planRows,
  pueFraction,
  rackLayout,
} from '../campus-model';

describe('campus model arithmetic', () => {
  it('lights the committed share of the cabinets, never more than there are', () => {
    for (const c of CAMPUSES) {
      const l = rackLayout(c);
      expect(l.total, c.id).toBe(l.rows * l.perRow);
      expect(l.lit, c.id).toBeLessThanOrEqual(l.total);
      expect(l.lit / l.total, c.id).toBeCloseTo(c.committed, 2);
    }
  });

  it('the biggest hall holds the most cabinets', () => {
    const totals = CAMPUSES.map((c) => rackLayout(c).total);
    expect(Math.max(...totals)).toBe(rackLayout(CAMPUSES[0]!).total);
  });

  it('sets the code wider for a longer hall, inside the face’s range, with no two halls the same', () => {
    const stretches = CAMPUSES.map((c) => codeStretch(c.hall));
    for (const s of stretches) {
      expect(s).toBeGreaterThanOrEqual(STRETCH_MIN);
      expect(s).toBeLessThanOrEqual(STRETCH_MAX);
    }
    expect(new Set(stretches).size).toBe(stretches.length);
    const ash = CAMPUSES.find((c) => c.id === 'ash-01')!;
    const sin = CAMPUSES.find((c) => c.id === 'sin-01')!;
    expect(codeStretch(ash.hall)).toBeGreaterThan(codeStretch(sin.hall));
  });

  it('places the PUE on the 1.00 to 1.40 dial with the 1.20 target at its middle', () => {
    expect(pueFraction(1)).toBe(0);
    expect(pueFraction(1.4)).toBe(1);
    expect(pueFraction(2)).toBe(1);
    expect(TARGET_FRACTION).toBeCloseTo(0.5);
  });

  it('draws the plan rows inside the hall, with the hatch as long as the committed share of a row', () => {
    for (const c of CAMPUSES) {
      const rows = planRows(c);
      expect(rows.length, c.id).toBe(rackLayout(c).rows);
      for (const r of rows) {
        expect(r.x + r.length, c.id).toBeLessThanOrEqual(c.hall.length);
        expect(r.y, c.id).toBeGreaterThan(0);
        expect(r.y, c.id).toBeLessThan(c.hall.width);
        expect(r.lit / r.length, c.id).toBeCloseTo(c.committed, 5);
      }
    }
  });

  it('names the accent variable the chrome defines for each campus', () => {
    expect(accentVar('ash-01')).toBe('var(--dcb-c-ash)');
    expect(accentVar('gru-01')).toBe('var(--dcb-c-gru)');
  });
});
