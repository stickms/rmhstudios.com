/**
 * The stored-match arithmetic every figure on the page and in the daily briefing comes from: which games count, how a
 * win is read, the windows, and the party record. A mistake here misreports a member's record to everyone.
 */
import { describe, expect, it } from 'vitest';
import type { MatchLine } from '../types';
import { inWindow, isMatchmade, partyRecord, summarize } from '../stats';

const NOW = Date.UTC(2026, 11, 15, 18) / 1000;
const HOUR = 3600;

function line(over: Partial<MatchLine> & { matchId: number }): MatchLine {
  return {
    heroId: 1,
    startedAt: NOW - HOUR,
    durationS: 1800,
    gameMode: 1,
    matchMode: 1,
    team: 0,
    won: true,
    kills: 5,
    deaths: 2,
    assists: 10,
    netWorth: 30_000,
    lastHits: 150,
    denies: 5,
    heroLevel: 25,
    abandonedS: null,
    rankBadge: null,
    rankDelta: null,
    details: null,
    ...over,
  };
}

describe('isMatchmade', () => {
  it('counts unranked, ranked and placement 6v6 games only', () => {
    expect(isMatchmade({ gameMode: 1, matchMode: 1 })).toBe(true);
    expect(isMatchmade({ gameMode: 1, matchMode: 4 })).toBe(true);
    expect(isMatchmade({ gameMode: 1, matchMode: 2 })).toBe(false); // private lobby
    expect(isMatchmade({ gameMode: 1, matchMode: 3 })).toBe(false); // bots
    expect(isMatchmade({ gameMode: 4, matchMode: 1 })).toBe(false); // street brawl
  });
});

describe('summarize', () => {
  it('totals a record and floors deaths at one for KDA', () => {
    const s = summarize([
      line({ matchId: 1, won: true, kills: 10, deaths: 0, assists: 5 }),
      line({ matchId: 2, won: false, kills: 2, deaths: 4, assists: 3, startedAt: NOW - 2 * HOUR }),
    ]);
    expect(s).toMatchObject({ matches: 2, wins: 1, losses: 1, winRate: 0.5, kills: 12, deaths: 4, assists: 8 });
    expect(s.kda).toBeCloseTo(20 / 4);
    expect(s.current).toEqual({ won: true, count: 1 });
  });

  it('reports nothing for no games instead of dividing by zero', () => {
    const s = summarize([]);
    expect(s.matches).toBe(0);
    expect(s.winRate).toBe(0);
    expect(Number.isFinite(s.soulsPerMin)).toBe(true);
  });
});

describe('inWindow', () => {
  const lines = [
    line({ matchId: 1, startedAt: NOW - HOUR }),
    line({ matchId: 2, startedAt: NOW - 3 * 24 * HOUR }),
    line({ matchId: 3, startedAt: NOW - 20 * 24 * HOUR }),
    line({ matchId: 4, startedAt: NOW - 90 * 24 * HOUR }),
  ];
  it('cuts by rolling span, and "today" by the calendar day in the tracker time zone', () => {
    expect(inWindow(lines, 'today', NOW, 'America/New_York').map((m) => m.matchId)).toEqual([1]);
    expect(inWindow(lines, 'week', NOW, 'America/New_York').map((m) => m.matchId)).toEqual([1, 2]);
    expect(inWindow(lines, 'month', NOW, 'America/New_York').map((m) => m.matchId)).toEqual([1, 2, 3]);
    expect(inWindow(lines, 'all', NOW, 'America/New_York')).toHaveLength(4);
  });
});

describe('partyRecord', () => {
  it('counts a match once when two or more members shared a team', () => {
    const rec = partyRecord([
      { ...line({ matchId: 10, team: 1, won: true }), accountId: 1 },
      { ...line({ matchId: 10, team: 1, won: true }), accountId: 2 },
      { ...line({ matchId: 11, team: 0, won: false }), accountId: 1 },
      { ...line({ matchId: 11, team: 1, won: true }), accountId: 2 },
      { ...line({ matchId: 12, won: true }), accountId: 3 },
    ]);
    expect(rec).toEqual({ matches: 1, wins: 1 });
  });
});
