/**
 * Impact decides who the stack page says led the stack today and this week. These cases pin the parts a reader would
 * notice if they broke: shared wins do not decide it, a two-game streak does not beat a steady week, deaths count
 * against, and missing scoreboard detail neither helps nor hurts.
 */
import { describe, expect, it } from 'vitest';
import type { Summary } from '../types';
import {
  cleanWeights,
  DEFAULT_MODE_WEIGHTS,
  impactBoard,
  impactInput,
  leadFigure,
  MAX_MODE_WEIGHT,
  modeImpactBoard,
  type ModeInputs,
} from '../impact';
import { impactMode, summarize } from '../stats';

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

describe('modeImpactBoard', () => {
  const inp = (over: Partial<Summary>) => impactInput(s(over));
  type P = { name: string; modes: ModeInputs };
  const run = (list: P[], weights = DEFAULT_MODE_WEIGHTS, min = 1) =>
    modeImpactBoard(list, (p) => p.modes, weights, min);

  it('compares a kind of game only with the same kind, so Street Brawl kill counts do not swamp 6v6', () => {
    // Bo's 30 kills a game came in Street Brawl, where everyone kills more; in ranked he is the stack's weakest.
    const out = run([
      { name: 'ana', modes: { ranked: inp({ avgKills: 9 }), brawl: inp({ avgKills: 20 }) } },
      { name: 'bo', modes: { ranked: inp({ avgKills: 4 }), brawl: inp({ avgKills: 30 }) } },
      { name: 'cy', modes: { ranked: inp({ avgKills: 7 }), brawl: inp({ avgKills: 25 }) } },
    ]);
    expect(out[0]!.item.name).toBe('ana');
    expect(out[0]!.modes.ranked!.score).toBeGreaterThan(0);
    expect(out[0]!.modes.brawl!.score).toBeLessThan(0);
  });

  it('weighs each kind by its weight times the games played', () => {
    const list: P[] = [
      { name: 'ranked-ace', modes: { ranked: inp({ avgKills: 10 }), brawl: inp({ avgKills: 10 }) } },
      { name: 'brawl-ace', modes: { ranked: inp({ avgKills: 5 }), brawl: inp({ avgKills: 30 }) } },
    ];
    expect(run(list)[0]!.item.name).toBe('ranked-ace');
    expect(run(list, { ranked: 0.2, unranked: 0.7, brawl: 2 })[0]!.item.name).toBe('brawl-ace');
  });

  it('leaves a kind with weight 0 out of the score, the record and who is eligible', () => {
    const list: P[] = [
      { name: 'brawler', modes: { brawl: inp({ avgKills: 30, wins: 8, losses: 2, matches: 10 }) } },
      { name: 'regular', modes: { unranked: inp({ avgKills: 6 }) } },
    ];
    const out = run(list, { ranked: 1, unranked: 1, brawl: 0 });
    expect(out.map((l) => l.item.name)).toEqual(['regular']);
    expect(out[0]!.record.matches).toBe(10);
  });

  it('sums the counted record and names the kind its best figure came from', () => {
    const out = run([
      {
        name: 'ana',
        modes: {
          ranked: inp({ avgKills: 12, matches: 4, wins: 3, losses: 1 }),
          unranked: inp({ matches: 6, wins: 2, losses: 4 }),
        },
      },
      { name: 'bo', modes: { ranked: inp({ avgKills: 4 }), unranked: inp({}) } },
    ]);
    const ana = out.find((l) => l.item.name === 'ana')!;
    expect(ana.record).toEqual({ matches: 10, wins: 5, losses: 5 });
    expect(ana.best).toEqual({ key: 'avgKills', mode: 'ranked' });
    expect(leadFigure(ana, ana.item.modes)).toMatchObject({ key: 'avgKills', mode: 'ranked' });
  });

  it('applies the game minimum across the counted kinds together', () => {
    const out = run(
      [
        { name: 'split', modes: { ranked: inp({ matches: 2 }), brawl: inp({ matches: 2 }) } },
        { name: 'few', modes: { ranked: inp({ matches: 2 }) } },
      ],
      DEFAULT_MODE_WEIGHTS,
      3,
    );
    expect(out.map((l) => l.item.name)).toEqual(['split']);
  });
});

describe('cleanWeights', () => {
  it('keeps weights within 0 to the maximum and fills what is missing with the defaults', () => {
    expect(cleanWeights({ ranked: 5, unranked: -1, brawl: 'x' })).toEqual({
      ranked: MAX_MODE_WEIGHT,
      unranked: 0,
      brawl: DEFAULT_MODE_WEIGHTS.brawl,
    });
    expect(cleanWeights(null)).toEqual(DEFAULT_MODE_WEIGHTS);
  });
});

describe('impactMode', () => {
  it('sorts games into ranked (with placement), unranked and Street Brawl, and leaves out the rest', () => {
    expect(impactMode({ gameMode: 1, matchMode: 4 })).toBe('ranked');
    expect(impactMode({ gameMode: 1, matchMode: 8 })).toBe('ranked');
    expect(impactMode({ gameMode: 1, matchMode: 1 })).toBe('unranked');
    expect(impactMode({ gameMode: 4, matchMode: 1 })).toBe('brawl');
    expect(impactMode({ gameMode: 4, matchMode: 2 })).toBeNull(); // a private Street Brawl lobby
    expect(impactMode({ gameMode: 1, matchMode: 2 })).toBeNull();
    expect(impactMode({ gameMode: 1, matchMode: 7 })).toBeNull();
  });
});
