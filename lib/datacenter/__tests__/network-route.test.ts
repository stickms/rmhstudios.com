import { describe, expect, it } from 'vitest';
import { rtt } from '../network';
import { bestRoute, trunks } from '../network-route';

describe('bestRoute', () => {
  it('is the direct pair when nothing relays faster', () => {
    const r = bestRoute('ASH-01', 'SIN-01');
    expect(r.path).toEqual(['ASH-01', 'SIN-01']);
    expect(r.ms).toBe(214);
    expect(r.relayed).toBe(false);
  });

  it('relays through Frankfurt from Dublin to Singapore, three milliseconds faster than direct', () => {
    const r = bestRoute('DUB-02', 'SIN-01');
    expect(r.path).toEqual(['DUB-02', 'FRA-03', 'SIN-01']);
    expect(r.ms).toBe(183);
    expect(r.direct).toBe(186);
    expect(r.relayed).toBe(true);
  });

  it('is symmetric and never slower than the direct pair', () => {
    const codes = ['ASH-01', 'DUB-02', 'FRA-03', 'GRU-01', 'PDX-01', 'SIN-01'];
    for (const a of codes)
      for (const b of codes) {
        if (a === b) continue;
        const r = bestRoute(a, b);
        expect(r.ms).toBe(bestRoute(b, a).ms);
        expect(r.ms).toBeLessThanOrEqual(rtt(a, b)!);
        expect(r.path[0]).toBe(a);
        expect(r.path.at(-1)).toBe(b);
      }
  });

  it('a campus to itself is a one-stop, zero-millisecond route', () => {
    expect(bestRoute('ASH-01', 'ASH-01')).toMatchObject({ path: ['ASH-01'], ms: 0, direct: null });
  });
});

describe('trunks', () => {
  it('joins all six campuses with five links, the shortest that can', () => {
    const t = trunks();
    expect(t).toHaveLength(5);
    expect(t.map((x) => x.ms).sort((a, b) => a - b)).toEqual([21, 61, 68, 118, 162]);
  });
});
