/**
 * The home feed's time bands (Sprint 16, 06): every bucket boundary, the caught-up station, empty and single-post feeds,
 * and the reader's zone (Los Angeles, Tokyo, the two daylight-saving change days). Pure functions on synthetic planes.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { bucketOf, setTimeBandLabels, timeBands } from '../bands/time-bands';
import type { Plane, PlaneKind } from '../types';

const MIN = 60_000;
const at = (iso: string) => Date.parse(iso);

let nextId = 1;
function plane(y: number, time: number | undefined, kind: PlaneKind = 'row', h = 100): Plane {
  const meta: Plane['meta'] = { interactive: false };
  if (time !== undefined) meta.time = time;
  return {
    id: nextId++,
    el: {} as HTMLElement,
    kind,
    rect: { x: 0, y, w: 600, h },
    pose: { lift: 0, stand: 0, yaw: 0, raise: 0 },
    band: -1,
    meta,
  };
}

afterEach(() => setTimeBandLabels({}));

describe('bucketOf', () => {
  const now = at('2026-12-02T12:00:00Z');

  it("splits at the hour, the reader's midnight, the day before and a week", () => {
    expect(bucketOf(now - 59 * MIN - 59_000, now, 'UTC')).toBe('last-hour');
    expect(bucketOf(now - 60 * MIN, now, 'UTC')).toBe('today');
    expect(bucketOf(at('2026-12-02T00:00:00Z'), now, 'UTC')).toBe('today');
    expect(bucketOf(at('2026-12-01T23:59:59Z'), now, 'UTC')).toBe('yesterday');
    expect(bucketOf(at('2026-12-01T00:00:00Z'), now, 'UTC')).toBe('yesterday');
    expect(bucketOf(at('2026-11-30T23:59:59Z'), now, 'UTC')).toBe('this-week');
    expect(bucketOf(at('2026-11-26T00:00:00Z'), now, 'UTC')).toBe('this-week');
    expect(bucketOf(at('2026-11-25T23:59:59Z'), now, 'UTC')).toBe('earlier');
    expect(bucketOf(at('2025-01-01T00:00:00Z'), now, 'UTC')).toBe('earlier');
  });

  it('puts a post dated after the clock (skew) in the last hour', () => {
    expect(bucketOf(now + 5 * MIN, now, 'UTC')).toBe('last-hour');
  });

  it("puts a post at 23:30 local in the reader's own day: Los Angeles and Tokyo differ for the same instant", () => {
    // 07:30Z on 3 December is 23:30 on 2 December in Los Angeles and 16:30 on 3 December in Tokyo.
    const post = at('2026-12-03T07:30:00Z');
    const clock = at('2026-12-03T10:00:00Z'); // 02:00 on the 3rd in Los Angeles, 19:00 in Tokyo
    expect(bucketOf(post, clock, 'America/Los_Angeles')).toBe('yesterday');
    expect(bucketOf(post, clock, 'Asia/Tokyo')).toBe('today');
    // 14:30Z on 2 December is 23:30 on 2 December in Tokyo (a day before the Tokyo clock) and 06:30 in Los Angeles.
    const tokyoLate = at('2026-12-02T14:30:00Z');
    expect(bucketOf(tokyoLate, clock, 'Asia/Tokyo')).toBe('yesterday');
    expect(bucketOf(tokyoLate, clock, 'America/Los_Angeles')).toBe('yesterday');
  });

  it('counts calendar days across the daylight-saving changes, not 24-hour steps', () => {
    // Fall back (1 November 2026, a 25-hour day in Los Angeles).
    const fall = at('2026-11-01T20:00:00Z'); // noon on the 1st
    expect(bucketOf(at('2026-10-31T07:30:00Z'), fall, 'America/Los_Angeles')).toBe('yesterday');
    expect(bucketOf(at('2026-11-01T07:30:00Z'), fall, 'America/Los_Angeles')).toBe('today');
    // Spring forward (8 March 2026, a 23-hour day).
    const spring = at('2026-03-08T20:00:00Z'); // 13:00 PDT on the 8th
    expect(bucketOf(at('2026-03-07T09:00:00Z'), spring, 'America/Los_Angeles')).toBe('yesterday');
    expect(bucketOf(at('2026-03-02T20:00:00Z'), spring, 'America/Los_Angeles')).toBe('this-week');
    expect(bucketOf(at('2026-03-01T20:00:00Z'), spring, 'America/Los_Angeles')).toBe('earlier');
  });

  it('falls back to UTC for a zone Intl does not know instead of throwing', () => {
    expect(bucketOf(at('2026-12-01T23:59:59Z'), now, 'Not/AZone')).toBe('yesterday');
  });
});

describe('timeBands', () => {
  const now = at('2026-12-02T12:00:00Z');
  const ago = (min: number) => now - min * MIN;

  it('is empty for no planes, planes without a time, and a lone composer', () => {
    expect(timeBands([], now, 'UTC')).toEqual([]);
    expect(timeBands([plane(0, undefined, 'composer'), plane(120, undefined)], now, 'UTC')).toEqual([]);
  });

  it('a single post is one band over its own box', () => {
    const [band, ...rest] = timeBands([plane(300, ago(5))], now, 'UTC');
    expect(rest).toEqual([]);
    expect(band).toEqual({ id: 'last-hour', start: 300, end: 400, label: 'Last hour', tone: 0 });
  });

  it('runs bands down the page, contiguous, with alternating tones and posts grouped by bucket', () => {
    const planes = [
      plane(0, undefined, 'composer', 80),
      plane(100, ago(5)),
      plane(200, ago(30)),
      plane(300, ago(90)), // 10:30 today
      plane(400, ago(24 * 60)), // yesterday
      plane(500, ago(3 * 24 * 60)),
      plane(600, ago(30 * 24 * 60)),
    ];
    const bands = timeBands(planes, now, 'UTC');
    expect(bands.map((b) => b.id)).toEqual(['last-hour', 'today', 'yesterday', 'this-week', 'earlier']);
    expect(bands.map((b) => [b.start, b.end])).toEqual([
      [100, 300],
      [300, 400],
      [400, 500],
      [500, 600],
      [600, 700],
    ]);
    expect(bands.map((b) => b.tone)).toEqual([0, 1, 0, 1, 0]);
  });

  it('is independent of plane order and ignores planes that carry no time (a card between posts)', () => {
    const planes = [plane(400, ago(24 * 60)), plane(100, ago(5)), plane(250, undefined, 'feature', 100)];
    expect(timeBands(planes, now, 'UTC').map((b) => [b.id, b.start, b.end])).toEqual([
      ['last-hour', 100, 400],
      ['yesterday', 400, 500],
    ]);
  });

  it('a pinned older post between newer ones makes a second band of the same id rather than reordering', () => {
    const planes = [plane(0, ago(5)), plane(100, ago(5 * 24 * 60)), plane(200, ago(10))];
    expect(timeBands(planes, now, 'UTC').map((b) => b.id)).toEqual(['last-hour', 'this-week', 'last-hour']);
  });

  it('the caught-up station closes "Since your last visit"; the time buckets begin under it', () => {
    const planes = [
      plane(0, undefined, 'composer', 80),
      plane(100, ago(5)),
      plane(200, ago(30)),
      plane(300, undefined, 'station', 40),
      plane(340, ago(26 * 60)),
      plane(440, ago(34 * 60)),
    ];
    const bands = timeBands(planes, now, 'UTC');
    expect(bands.map((b) => b.id)).toEqual(['since-last-visit', 'yesterday']);
    expect(bands[0]).toMatchObject({ start: 100, end: 300, label: 'Since your last visit' });
    expect(bands[1]).toMatchObject({ start: 340, end: 540 });
  });

  it('a divider with nothing above it adds no band of its own', () => {
    const planes = [plane(0, undefined, 'station', 40), plane(40, ago(26 * 60))];
    expect(timeBands(planes, now, 'UTC').map((b) => b.id)).toEqual(['yesterday']);
  });

  it('uses the zone for the grouping and the translated labels once they are set', () => {
    const clock = at('2026-12-03T10:00:00Z');
    const post = plane(0, at('2026-12-03T07:30:00Z'));
    expect(timeBands([post], clock, 'America/Los_Angeles')[0]?.id).toBe('yesterday');
    expect(timeBands([post], clock, 'Asia/Tokyo')[0]?.id).toBe('today');
    setTimeBandLabels({ 'feed-band-today': 'Heute' });
    expect(timeBands([post], clock, 'Asia/Tokyo')[0]?.label).toBe('Heute');
    expect(timeBands([post], clock, 'America/Los_Angeles')[0]?.label).toBe('Yesterday');
  });
});
