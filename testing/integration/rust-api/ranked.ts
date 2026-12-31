import type { Domain } from './cases';
import { insert } from './insert';

const DAY = 86_400_000;
const ago = (ms: number) => new Date(Date.now() - ms).toISOString();

export const ranked: Domain = {
  name: 'ranked',
  async seed({ db, ids }) {
    const { member, other, admin, banned } = ids;
    const players = [member, other, admin, banned];
    const games = ['vega', 'altair'];
    await insert(
      db,
      'elo_rating',
      players.flatMap((userId, n) =>
        games.map((game, g) => ({
          id: `${userId}-elo-${game}`,
          userId,
          game,
          rating: 1600 - n * 130 - g * 7,
          wins: n,
          losses: g,
          updatedAt: ago(DAY),
        })),
      ),
    );
    // Season 7 is the one that began on 2026-12-22.
    await insert(
      db,
      'ranked_season_rating',
      players.map((userId, n) => ({
        id: `${userId}-season`,
        userId,
        game: 'vega',
        season: 7,
        rating: 1500 - n * 40,
        wins: 5,
        placementsLeft: n === 2 ? 2 : 0,
        lastPlayedAt: ago(n === 0 ? 20 * DAY : DAY),
        updatedAt: ago(DAY),
      })),
    );
    await insert(
      db,
      'ranked_challenge',
      [
        [other, member, 'pending', 1],
        [member, admin, 'accepted', 2],
        [admin, member, 'declined', 3],
        [banned, member, 'accepted', 4],
      ].map(([challengerId, opponentId, status, n]) => ({
        id: `${member}-ranked${n}`,
        game: 'vega',
        challengerId,
        opponentId,
        status,
        createdAt: ago(Number(n) * DAY),
      })),
    );
    return {};
  },
  cases: [
    { endpoint: 'GET /api/ranked', paths: ['/api/ranked'] },
    {
      endpoint: 'GET /api/ranked/standing',
      paths: ['/api/ranked/standing'],
      fresh: true,
      // How much of the season is over, by the clock.
      unstable: ['progress'],
    },
    {
      endpoint: 'GET /api/ranked/$game/leaderboard',
      paths: [
        'vega/leaderboard',
        'vega/leaderboard?scope=season',
        'vega/leaderboard?scope=lifetime',
        'altair/leaderboard',
        'altair/leaderboard?scope=lifetime',
        'nothing/leaderboard',
        'vega/leaderboard?scope=ever',
      ].map((path) => `/api/ranked/${path}`),
      fresh: true,
      unstable: ['seasonProgress'],
    },
  ],
};
