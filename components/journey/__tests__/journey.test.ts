import { describe, expect, it } from 'vitest';
import type { BattlePassPayload } from '@/lib/battlepass/battlepass.contract';
import { ACHIEVEMENTS } from '@/lib/achievements/catalog';
import { emptyMarks, MARK_KINDS, sortMarks, totalOf } from '@/lib/wrapped/marks';
import { alongStrip, claimable, pace, punched } from '../pass';
import { busiest, dayAt, monthsOf, ridge } from '../ridges';
import { levelAt, reach, ringsFor } from '../rings';
import { rosette, STAMP_EDGE } from '../stamps';
import { depth, holesOf, LANES, LEAD, onDay, passes, pitch, RUN, SLOTS } from '../strip';

describe('the rings', () => {
  it('closes one for each level and draws what it took between them', () => {
    const { unit, rings } = ringsFor(1020, 3);
    expect(rings.filter((r) => r.level !== null).map((r) => r.level)).toEqual([1, 2, 3]);
    expect(unit).toBe(100);
    expect(rings.filter((r) => r.level === null)).toHaveLength(7);
    expect(rings.map((r) => r.at)).toEqual([...rings.map((r) => r.at)].sort((a, b) => a - b));
    expect(rings.every((r) => r.at < 1)).toBe(true);
  });

  it('never draws more lines than can be told apart', () => {
    for (const level of [1, 5, 10, 14, 15, 50, 120]) {
      expect(ringsFor(100 * (level + 1) ** 2 - 1, level).rings.length).toBeLessThanOrEqual(Math.max(80, level));
    }
  });

  it('reads the level under a point', () => {
    expect(reach(400, 3)).toBe(0.5);
    expect([0, 0.3, 0.55, 0.99].map((at) => levelAt(at, 3))).toEqual([0, 1, 2, 3]);
  });
});

const pass = (over: Partial<BattlePassPayload> = {}): BattlePassPayload => ({
  season: { id: 'S1', name: 'S', endsAt: '2027-01-08T00:00:00Z', premiumPrice: 1200, xpPerTier: 100 },
  tiers: [1, 2, 3, 4].map((tier) => ({
    tier,
    xpRequired: tier * 100,
    free: tier === 2 ? null : { type: 'coins', amount: 10, label: '10' },
    premium: { type: 'xp', amount: 5, label: '5' },
  })) as BattlePassPayload['tiers'],
  seasonXp: 350,
  currentTier: 3,
  premium: false,
  claimedFree: [1],
  claimedPaid: [],
  signedIn: true,
  ...over,
});

describe('the strip of tickets', () => {
  it('lists what is waiting, and the premium halves only once they are open', () => {
    expect(claimable(pass())).toEqual([{ tier: 3, track: 'free' }]);
    expect(claimable(pass({ premium: true, claimedPaid: [1] }))).toEqual([
      { tier: 2, track: 'paid' },
      { tier: 3, track: 'free' },
      { tier: 3, track: 'paid' },
    ]);
    expect(claimable(punched(pass(), 3, 'free'))).toEqual([]);
  });

  it('inks the part of the next ticket that is earned', () => {
    expect(alongStrip(pass())).toBe(3.5);
    expect(alongStrip(pass({ seasonXp: 900, currentTier: 4 }))).toBe(4);
  });

  it('says how much a day reaches the end', () => {
    expect(pace(pass({ seasonXp: 300 }), Date.parse('2026-12-29T00:00:00Z'))).toEqual({ days: 10, daily: 10 });
    expect(pace(pass({ seasonXp: 900 }), Date.parse('2027-02-01T00:00:00Z'))).toEqual({ days: 1, daily: 0 });
  });
});

describe('the stamps', () => {
  it('engraves every achievement differently, and the same way each time', () => {
    const prints = ACHIEVEMENTS.map((a) => rosette(a.id).join());
    expect(new Set(prints).size).toBe(ACHIEVEMENTS.length);
    expect(rosette('special.streak_7')).toEqual(rosette('special.streak_7'));
    expect(prints.every((d) => !d.includes('NaN'))).toBe(true);
    expect(Math.max(...prints.map((d) => d.length))).toBeLessThan(6000);
  });

  it('closes the torn edge', () => {
    expect(STAMP_EDGE).toMatch(/^M2 2.*L2 2Z$/);
  });
});

describe('the week’s strip', () => {
  const marks = { ...emptyMarks(), posts: [[0, 1], [12, 2]] as Array<[number, number]>, checkIns: [[83, 1]] as Array<[number, number]> };

  it('meets the comb in order, inside the run', () => {
    const holes = holesOf(marks);
    expect(holes.map((h) => h.slot)).toEqual([0, 12, 83]);
    expect(passes(0)).toBeGreaterThan(LEAD);
    expect(passes(SLOTS - 1)).toBeLessThan(LEAD + RUN);
  });

  it('counts a day', () => {
    expect([0, 1, 2].map((d) => onDay(marks, 'posts', d))).toEqual([1, 2, 0]);
    expect(totalOf(marks, 'posts')).toBe(3);
  });

  it('cuts a taller hole for more, within its lane', () => {
    expect(depth(1)).toBeLessThan(depth(4));
    expect(depth(5000)).toBeLessThan(1);
  });

  it('plays the top lane highest', () => {
    const chord = LANES.map((_, lane) => pitch({ lane, slot: 0 }));
    expect(chord).toEqual([...chord].sort((a, b) => b - a));
    expect(chord.at(-1)).toBeCloseTo(261.63);
  });

  it('keeps the week before apart', () => {
    const { marks: m, before } = sortMarks([
      { kind: 'likes', slot: 5, n: 2 },
      { kind: 'likes', slot: 1, n: 1 },
      { kind: 'likes', slot: -3, n: 4 },
      { kind: 'other', slot: 1, n: 9 },
    ]);
    expect(m.likes).toEqual([[1, 1], [5, 2]]);
    expect(before.likes).toBe(4);
    expect(Object.keys(m)).toEqual([...MARK_KINDS]);
  });
});

describe('the year’s paper', () => {
  it('puts each day in its month, leap years too', () => {
    const months = monthsOf(2028, { ...emptyMarks(), posts: [[0, 1], [59, 3], [60, 1], [365, 2]] });
    expect(months.map((m) => m.days.length)).toEqual([31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]);
    expect(months[1]!.days[28]).toBe(3);
    expect(months[2]!.days[0]).toBe(1);
    expect(months[11]!.kinds.posts).toBe(2);
    expect(busiest(months)).toBe(1);
  });

  it('has no busiest month in a year with nothing', () => {
    expect(busiest(monthsOf(2026, emptyMarks()))).toBeNull();
  });

  it('draws flat paper for nothing, and never a broken line', () => {
    expect(ridge(Array(31).fill(0), 0)).not.toMatch(/NaN|C[^C]*(?<!\d)(?!96)\d+$/);
    expect(ridge([0, 900, 1, 0], 900)).not.toContain('NaN');
  });

  it('reads the day under a point', () => {
    expect([0, 0.5, 1].map((x) => dayAt(x, 31))).toEqual([0, 15, 30]);
    expect(dayAt(1, 28)).toBe(27);
  });
});
