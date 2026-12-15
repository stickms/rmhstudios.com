import { describe, expect, it } from 'vitest';
import {
  abilityPaths,
  extremes,
  heroBoard,
  heroChanges,
  itemBoard,
  matchupsAgainst,
  matchupsWith,
  metaFilters,
  toBuild,
  toLeaderboard,
  type PatchNote,
} from '../meta';

describe('metaFilters', () => {
  it('keeps known choices and falls back to every rank since the last patch', () => {
    expect(metaFilters({ rank: 'oracle', window: 'week' })).toEqual({ rank: 'oracle', window: 'week' });
    expect(metaFilters({ rank: 'nope', window: null })).toEqual({ rank: 'all', window: 'patch' });
  });
});

describe('heroBoard', () => {
  it('rates each hero over its own games and its picks over matches (12 players a match)', () => {
    const { heroes, matches } = heroBoard([
      {
        hero_id: 1,
        wins: 60,
        matches: 120,
        total_kills: 600,
        total_deaths: 480,
        total_assists: 960,
        total_net_worth: 12e5,
      },
      { hero_id: 2, wins: 40, matches: 120, total_kills: 0, total_deaths: 0, total_assists: 0 },
      { hero_id: 0, wins: 9, matches: 9 },
      { hero_id: 3, wins: 0, matches: 0 },
    ]);
    expect(matches).toBe(20);
    expect(heroes.map((h) => h.heroId)).toEqual([1, 2]);
    expect(heroes[0]).toMatchObject({ winRate: 0.5, pickRate: 6, kills: 5, deaths: 4, assists: 8, souls: 10_000 });
    expect(heroes[0]!.kda).toBeCloseTo(13 / 4);
    expect(heroes[1]!.kda).toBe(0);
  });
});

describe('itemBoard', () => {
  it('rates items over the games in scope, buy time in minutes, most bought first', () => {
    const items = itemBoard(
      [
        { item_id: 7, wins: 30, matches: 50, avg_buy_time_s: 600 },
        { item_id: 8, wins: 90, matches: 150, avg_buy_time_s: 90 },
        { item_id: 9, wins: 1, matches: 0 },
      ],
      100,
    );
    expect(items).toEqual([
      { itemId: 8, games: 150, winRate: 0.6, pickRate: 1, buyMinute: 1.5 },
      { itemId: 7, games: 50, winRate: 0.6, pickRate: 0.5, buyMinute: 10 },
    ]);
  });
});

describe('matchups', () => {
  const counter = [
    { hero_id: 1, enemy_hero_id: 2, wins: 70, matches_played: 100 },
    { hero_id: 1, enemy_hero_id: 3, wins: 30, matches_played: 100 },
    { hero_id: 1, enemy_hero_id: 4, wins: 9, matches_played: 10 },
    { hero_id: 2, enemy_hero_id: 1, wins: 30, matches_played: 100 },
  ];
  it('reads one hero against each enemy, above a floor of games', () => {
    expect(matchupsAgainst(counter, 1, 50)).toEqual([
      { heroId: 2, games: 100, winRate: 0.7 },
      { heroId: 3, games: 100, winRate: 0.3 },
    ]);
  });
  it('reads teammates listed either way round', () => {
    const synergy = [
      { hero_id1: 1, hero_id2: 5, wins: 60, matches_played: 100 },
      { hero_id1: 6, hero_id2: 1, wins: 40, matches_played: 100 },
      { hero_id1: 6, hero_id2: 7, wins: 40, matches_played: 100 },
    ];
    expect(matchupsWith(synergy, 1, 0).map((m) => m.heroId)).toEqual([5, 6]);
  });
  it('splits a list into its strongest and weakest', () => {
    const { top, bottom } = extremes(matchupsAgainst(counter, 1, 0), 1);
    expect(top[0]!.heroId).toBe(4);
    expect(bottom[0]!.heroId).toBe(3);
  });
});

describe('abilityPaths', () => {
  it('merges paths that agree over their first points and keeps the most played', () => {
    const paths = abilityPaths(
      [
        { abilities: [1, 2, 3, 4, 1, 1], matches: 10, wins: 6 },
        { abilities: [1, 2, 3, 4, 1, 2], matches: 10, wins: 4 },
        { abilities: [2, 1, 3, 4, 2, 2], matches: 15, wins: 9 },
        { abilities: [1, 2], matches: 99, wins: 99 },
      ],
      4,
      5,
    );
    expect(paths).toEqual([
      { order: [1, 2, 3, 4], games: 20, winRate: 0.5 },
      { order: [2, 1, 3, 4], games: 15, winRate: 0.6 },
    ]);
  });
});

describe('toBuild', () => {
  it('reads a community build as phases of items with notes, as capped plain text', () => {
    const b = toBuild({
      num_favorites: 12,
      num_weekly_favorites: 3,
      hero_build: {
        hero_id: 15,
        hero_build_id: 1084,
        author_account_id: 42,
        name: '  KING   OF FIRE RATE ',
        description: 'x'.repeat(700),
        version: 16,
        last_updated_timestamp: 1728484842,
        details: {
          mod_categories: [
            {
              name: 'Early',
              description: 'Buy fire rate',
              mods: [{ ability_id: 1548066885, annotation: 'First buy' }],
            },
            { name: 'Empty', mods: [] },
          ],
        },
      },
    });
    expect(b).toMatchObject({
      buildId: 1084,
      heroId: 15,
      name: 'KING OF FIRE RATE',
      favorites: 12,
      weeklyFavorites: 3,
    });
    expect(b!.description).toHaveLength(600);
    expect(b!.phases).toEqual([
      { name: 'Early', note: 'Buy fire rate', items: [{ itemId: 1548066885, note: 'First buy' }] },
    ]);
    expect(toBuild({ hero_build: { hero_id: 1 } })).toBeNull();
  });
});

describe('toLeaderboard', () => {
  it('marks entries whose possible accounts include a stack member, without passing the account list on', () => {
    const entries = toLeaderboard(
      {
        entries: [
          { account_name: 'b', possible_account_ids: [5, 6], rank: 2, top_hero_ids: [1, 2, 3, 4] },
          { account_name: 'a', possible_account_ids: [7], rank: 1, top_hero_ids: [] },
        ],
      },
      new Map([[6, 'Mo']]),
    );
    expect(entries).toEqual([
      { rank: 1, name: 'a', topHeroes: [], stackAccountId: null, stackName: null },
      { rank: 2, name: 'b', topHeroes: [1, 2, 3], stackAccountId: 6, stackName: 'Mo' },
    ]);
  });
});

describe('heroChanges', () => {
  it("collects a hero's lines from each patch, marking Street Brawl ones", () => {
    const notes: PatchNote[] = [
      {
        id: '1',
        title: 'Update',
        date: 2,
        url: 'u',
        blocks: [
          { kind: 'sub', text: 'Heroes' },
          { kind: 'item', text: 'Bebop: Sticky Bomb damage up' },
          { kind: 'item', text: 'Bebopper: not this one' },
          { kind: 'sub', text: 'Street Brawl' },
          { kind: 'item', text: 'Bebop: Hook range down' },
        ],
      },
      { id: '2', title: 'Other', date: 1, url: 'u', blocks: [{ kind: 'item', text: 'Haze: faster' }] },
    ];
    expect(heroChanges(notes, 'Bebop', 4)).toEqual([
      {
        patchId: '1',
        title: 'Update',
        date: 2,
        lines: ['Sticky Bomb damage up', 'Street Brawl: Hook range down'],
      },
    ]);
  });
});
