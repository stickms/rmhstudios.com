/**
 * Impact decides who the stack page says led the stack today and this week. These cases pin the parts a reader would
 * notice if they broke: shared wins do not decide it, a two-game streak does not beat a steady week, deaths count
 * against, and missing scoreboard detail neither helps nor hurts.
 */
import { describe, expect, it } from 'vitest';
import type { Summary } from '../types';
import { impactBoard } from '../impact';
import { summarize } from '../stats';

function s(over: Partial<Summary>): Summary {
  return { ...summarize([]), matches: 10, wins: 5, winRate: 0.5, ...over };
}

const players = (list: [string, Summary][]) => list.map(([name, summary]) => ({ name, summary }));
const board = (list: [string, Summary][], min = 1) => impactBoard(players(list), (p) => p.summary, min);

describe('impactBoard', () => {
  it('ranks by what each player did when the wins are shared', () => {
    const shared = { winRate: 0.6, soulsPerMin: 1200, avgDeaths: 5 };
    const out = board([
      ['quiet', s({ ...shared, avgKills: 4, avgAssists: 8 })],
      ['carry', s({ ...shared, avgKills: 12, avgAssists: 14 })],
      ['mid', s({ ...shared, avgKills: 7, avgAssists: 10 })],
    ]);
    expect(out.map((l) => l.item.name)).toEqual(['carry', 'mid', 'quiet']);
    expect(out[0]!.best).toBe('avgKills');
    expect(out[0]!.parts.winRate).toBeUndefined(); // no spread, so it is left out
  });

  it('counts deaths against a player', () => {
    const out = board([
      ['careful', s({ avgKills: 6, avgDeaths: 3 })],
      ['reckless', s({ avgKills: 6, avgDeaths: 9 })],
    ]);
    expect(out[0]!.item.name).toBe('careful');
    expect(out[0]!.best).toBe('avgDeaths');
  });

  it('pulls a player with a few games toward the average, so a steady week can lead', () => {
    const out = board(
      [
        ['hot streak', s({ matches: 3, avgKills: 14, winRate: 1 })],
        ['steady', s({ matches: 30, avgKills: 12, winRate: 0.7 })],
        ['cold', s({ matches: 30, avgKills: 5, winRate: 0.4 })],
      ],
      3,
    );
    expect(out[0]!.item.name).toBe('steady');
  });

  it('leaves out detail figures a player has no detailed games for', () => {
    const out = board([
      ['no detail', s({ avgKills: 8, detailMatches: 0 })],
      ['low damage', s({ avgKills: 8, detailMatches: 5, damagePerMin: 800 })],
      ['high damage', s({ avgKills: 8, detailMatches: 5, damagePerMin: 1600 })],
    ]);
    const noDetail = out.find((l) => l.item.name === 'no detail')!;
    expect(noDetail.parts.damagePerMin).toBeUndefined();
    expect(noDetail.score).toBe(0);
    expect(out[0]!.item.name).toBe('high damage');
  });

  it('skips players under the minimum and rates a lone player at 50', () => {
    const out = board(
      [
        ['one game', s({ matches: 1, avgKills: 30 })],
        ['enough', s({ matches: 5, avgKills: 6 })],
      ],
      3,
    );
    expect(out).toHaveLength(1);
    expect(out[0]!.rating).toBe(50);
    expect(out[0]!.best).toBeNull();
  });

  it('caps a single freak figure so it cannot carry alone', () => {
    const many = Array.from(
      { length: 20 },
      (_, i) => [`p${i}`, s({ avgKills: 6, avgAssists: 10 })] as [string, Summary],
    );
    const out = board([...many, ['freak', s({ matches: 40, avgKills: 60, avgAssists: 10 })]]);
    expect(out[0]!.parts.avgKills).toBe(2.5);
    expect(out[0]!.rating).toBeLessThanOrEqual(100);
  });
});
