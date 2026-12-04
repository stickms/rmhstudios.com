/**
 * The question-of-the-day archive's month bands and the collection band source (Sprint 16, 24): runs by calendar month in
 * UTC, a plane without a time, an empty list, a year boundary, locale names, and the choice between month and time bands.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { collectionBands } from '../bands/collection-bands';
import { monthBands, monthKey, monthLabel, setMonthBandFallback } from '../bands/month-bands';
import type { Plane, PlaneKind } from '../types';

const at = (iso: string) => Date.parse(iso);

let nextId = 1;
function plane(
  y: number,
  time: number | undefined,
  opts: { kind?: PlaneKind; h?: number; month?: boolean } = {},
): Plane {
  const meta: Plane['meta'] = { interactive: false };
  if (time !== undefined) meta.time = time;
  const el = {
    closest: (sel: string) => (opts.month && sel === '[data-fly-bands="month"]' ? ({} as Element) : null),
  } as unknown as HTMLElement;
  return {
    id: nextId++,
    el,
    kind: opts.kind ?? 'row',
    rect: { x: 0, y, w: 600, h: opts.h ?? 60 },
    pose: { lift: 0, stand: 0, yaw: 0, raise: 0 },
    band: -1,
    meta,
  };
}

afterEach(() => setMonthBandFallback({}));

describe('monthKey and monthLabel', () => {
  it('reads the month in UTC, at its boundaries', () => {
    expect(monthKey(at('2026-11-30T23:59:59Z'))).toBe('2026-11');
    expect(monthKey(at('2026-12-01T00:00:00Z'))).toBe('2026-12');
    expect(monthKey(at('2026-01-01'))).toBe('2026-01');
  });

  it('names the month with the date formatter in the given language', () => {
    expect(monthLabel(at('2026-11-28'), 'en')).toBe('November 2026');
    expect(monthLabel(at('2026-11-28'), 'fr')).toBe('novembre 2026');
    expect(monthLabel(at('2026-11-28'), 'de')).toBe('November 2026');
    expect(monthLabel(at('2026-03-05'), 'es')).toMatch(/marzo/i);
  });

  it('falls back to the translated word when the formatter throws', () => {
    setMonthBandFallback({ 'inbox-band-month': 'Mes' });
    expect(monthLabel(at('2026-11-28'), 'not a locale!!')).toBe('Mes');
  });
});

describe('monthBands', () => {
  it('is empty without planes or without a time', () => {
    expect(monthBands([])).toEqual([]);
    expect(monthBands([plane(0, undefined), plane(80, undefined)])).toEqual([]);
  });

  it('makes one band for one month, ending at the last row', () => {
    const bands = monthBands([plane(0, at('2026-11-28')), plane(100, at('2026-11-20'), { h: 50 })]);
    expect(bands).toEqual([{ id: 'month-2026-11', start: 0, end: 150, label: 'November 2026', tone: 0 }]);
  });

  it('splits at each month change, newest first, and each band ends where the next begins', () => {
    const bands = monthBands([
      plane(0, at('2026-12-01')),
      plane(100, at('2026-11-30')),
      plane(200, at('2026-11-02')),
      plane(300, at('2026-10-31')),
    ]);
    expect(bands.map((b) => [b.id, b.start, b.end, b.tone])).toEqual([
      ['month-2026-12', 0, 100, 0],
      ['month-2026-11', 100, 300, 1],
      ['month-2026-10', 300, 360, 0],
    ]);
  });

  it('crosses a year boundary and sorts by position, not by input order', () => {
    const bands = monthBands([plane(200, at('2025-12-31')), plane(0, at('2026-01-01'))]);
    expect(bands.map((b) => b.id)).toEqual(['month-2026-01', 'month-2025-12']);
  });

  it('lets a plane without a time stay inside its neighbour band', () => {
    const bands = monthBands([plane(0, at('2026-11-28')), plane(100, undefined), plane(200, at('2026-11-01'))]);
    expect(bands).toHaveLength(1);
    expect(bands[0]).toMatchObject({ start: 0, end: 260 });
  });

  it('makes a second band with the same month when the list is not in date order', () => {
    const bands = monthBands([plane(0, at('2026-11-05')), plane(100, at('2026-10-05')), plane(200, at('2026-11-01'))]);
    expect(bands.map((b) => b.id)).toEqual(['month-2026-11', 'month-2026-10', 'month-2026-11']);
  });
});

describe('collectionBands', () => {
  const now = at('2026-12-02T12:00:00Z');

  it('uses time bands for an ordinary collection', () => {
    const bands = collectionBands([plane(0, now - 5 * 60_000), plane(100, at('2026-11-01'))], now, 'UTC');
    expect(bands.map((b) => b.id)).toEqual(['last-hour', 'earlier']);
  });

  it('uses month bands, over the marked planes only, where the archive marks its container', () => {
    const bands = collectionBands(
      [
        plane(0, now - 60_000),
        plane(100, at('2026-11-28'), { month: true }),
        plane(200, at('2026-10-02'), { month: true }),
      ],
      now,
      'UTC',
    );
    expect(bands.map((b) => b.id)).toEqual(['month-2026-11', 'month-2026-10']);
  });
});
