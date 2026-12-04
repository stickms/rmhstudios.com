/**
 * The people and discovery bands (Sprint 16, 21): discovery reuses 06's time bands unless the page stands its own
 * stations; a follow list sorted by name has one band per letter. Pure functions on synthetic planes.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { discoveryBands, profileBands, setPeopleBandLabels } from '../bands/people-bands';
import { timeBands } from '../bands/time-bands';
import type { Plane, PlaneKind } from '../types';

const NOW = Date.parse('2026-12-02T12:00:00Z');

function plane(y: number, opts: { time?: number; kind?: PlaneKind; letter?: string } = {}): Plane {
  const meta: Plane['meta'] = { interactive: false };
  if (opts.time !== undefined) meta.time = opts.time;
  const attrs: Record<string, string> = opts.letter ? { 'data-fly-letter': opts.letter } : {};
  return {
    id: y,
    el: { getAttribute: (n: string) => attrs[n] ?? null } as unknown as HTMLElement,
    kind: opts.kind ?? 'row',
    rect: { x: 0, y, w: 600, h: 100 },
    pose: { lift: 0, stand: 0, yaw: 0, raise: 0 },
    band: -1,
    meta,
  };
}

afterEach(() => setPeopleBandLabels({}));

describe('discoveryBands', () => {
  it("is 06's time bands for a list of posts", () => {
    const planes = [plane(0, { time: NOW - 1000 }), plane(100, { time: NOW - 3 * 86_400_000 })];
    expect(discoveryBands(planes, NOW, 'UTC')).toEqual(timeBands(planes, NOW, 'UTC'));
    expect(discoveryBands(planes, NOW, 'UTC').map((b) => b.id)).toEqual(['last-hour', 'this-week']);
  });

  it('derives nothing where the page stands its own stations (the stations are the bands)', () => {
    const planes = [plane(0, { kind: 'station' }), plane(100, { time: NOW - 1000 })];
    expect(discoveryBands(planes, NOW, 'UTC')).toEqual([]);
  });

  it('is empty for no planes', () => {
    expect(discoveryBands([], NOW, 'UTC')).toEqual([]);
  });
});

describe('profileBands', () => {
  it('has no band of its own for a profile (its stations are drawn by the engine)', () => {
    expect(profileBands([plane(0, { kind: 'station' }), plane(100, { time: NOW })])).toEqual([]);
  });

  it('is one band per letter, a band ending where the next begins and the last at its own foot', () => {
    const planes = [
      plane(300, { letter: 'B' }),
      plane(0, { letter: 'A' }),
      plane(100, { letter: 'A' }),
      plane(200, { letter: 'B' }),
      plane(400, { letter: '#' }),
    ];
    const bands = profileBands(planes);
    expect(bands.map((b) => [b.id, b.label, b.start, b.end, b.tone])).toEqual([
      ['letter-A', 'A', 0, 200, 0],
      ['letter-B', 'B', 200, 400, 1],
      ['letter-#', '#', 400, 500, 0],
    ]);
  });

  it('a letter that comes back later is a second band with the same id', () => {
    const bands = profileBands([plane(0, { letter: 'A' }), plane(100, { letter: 'B' }), plane(200, { letter: 'A' })]);
    expect(bands.map((b) => b.label)).toEqual(['A', 'B', 'A']);
  });

  it('fills the translated template with each letter', () => {
    setPeopleBandLabels({ 'people-band-letter': 'Letra {{letter}}' });
    expect(profileBands([plane(0, { letter: 'Ñ' })])[0]?.label).toBe('Letra Ñ');
    setPeopleBandLabels({ 'people-band-letter': 'broken' });
    expect(profileBands([plane(0, { letter: 'Ñ' })])[0]?.label).toBe('Ñ');
  });

  it('is empty when no row is lettered (not sorted by name)', () => {
    expect(profileBands([plane(0), plane(100)])).toEqual([]);
  });
});
