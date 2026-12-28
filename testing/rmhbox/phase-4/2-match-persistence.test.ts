/**
 * Phase 4 §2 — Match-End Persistence Tests
 *
 * Verifies the LeaderboardService.persistMatchResults() method:
 * - Creates RMHboxMatch records
 * - Upserts RMHboxProfile with incremented stats
 * - Creates RMHboxMatchPlayer join records
 * - Correctly computes win streaks
 * - Fire-and-forget: errors are logged but never thrown
 *
 * Uses a mock database client for environment-agnostic testing.
 */

import { describe, it, expect, vi, beforeEach } from 'vitest';
import { MOCK_USERS, createPlayer, createMockResults, createMockDb } from './setup';
import type { MockDb } from './setup';

// Mock the db-client module
let mockDb: MockDb;

vi.mock('../../../server/rmhbox/db-client', () => ({
  getDb: () => mockDb,
}));

// Import after mocking
const { LeaderboardService } = await import('../../../server/rmhbox/leaderboard');

describe('Match-End Persistence (§2)', () => {
  let service: InstanceType<typeof LeaderboardService>;

  beforeEach(() => {
    mockDb = createMockDb();
    service = new LeaderboardService();
    vi.clearAllMocks();
  });

  it('should create an RMHboxMatch record with correct fields', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const bob = createPlayer(MOCK_USERS.bob);
    const players = new Map([
      [alice.userId, alice],
      [bob.userId, bob],
    ]);
    const results = createMockResults([alice, bob]);

    // Mock profile creation returns
    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-test-1',
    });
    mockDb.rMHboxProfile.findUnique.mockResolvedValue(null);
    mockDb.rMHboxProfile.create.mockResolvedValue({
      id: 'profile-1',
      userId: alice.userId,
    });

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    expect(mockDb.rMHboxMatch.create).toHaveBeenCalledTimes(1);
    const createCall = mockDb.rMHboxMatch.create.mock.calls[0][0];
    expect(createCall.data.minigameId).toBe('rhyme-time');
    expect(createCall.data.lobbyId).toBe('LOBBY01');
    expect(createCall.data.playerCount).toBe(2);
    expect(createCall.data.winnerUserId).toBe(alice.userId);
  });

  it('should create RMHboxMatchPlayer records for each player', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const bob = createPlayer(MOCK_USERS.bob);
    const players = new Map([
      [alice.userId, alice],
      [bob.userId, bob],
    ]);
    const results = createMockResults([alice, bob]);

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-test-2',
    });
    mockDb.rMHboxProfile.findUnique.mockResolvedValue(null);
    mockDb.rMHboxProfile.create
      .mockResolvedValueOnce({
        id: 'profile-alice',
        userId: alice.userId,
      })
      .mockResolvedValueOnce({
        id: 'profile-bob',
        userId: bob.userId,
      });

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    expect(mockDb.rMHboxMatchPlayer.create).toHaveBeenCalledTimes(2);

    // First player (winner) should have wasWinner = true
    const firstCall = mockDb.rMHboxMatchPlayer.create.mock.calls[0][0];
    expect(firstCall.data.wasWinner).toBe(true);
    expect(firstCall.data.rank).toBe(1);

    // Second player should have wasWinner = false
    const secondCall = mockDb.rMHboxMatchPlayer.create.mock.calls[1][0];
    expect(secondCall.data.wasWinner).toBe(false);
    expect(secondCall.data.rank).toBe(2);
  });

  it('should create a new RMHboxProfile when one does not exist', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const players = new Map([[alice.userId, alice]]);
    const results = createMockResults([alice]);

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-1',
    });
    mockDb.rMHboxProfile.findUnique.mockResolvedValue(null);
    mockDb.rMHboxProfile.create.mockResolvedValue({
      id: 'profile-new',
      userId: alice.userId,
    });

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    expect(mockDb.rMHboxProfile.create).toHaveBeenCalledTimes(1);
    const createData = mockDb.rMHboxProfile.create.mock.calls[0][0].data;
    expect(createData.userId).toBe(alice.userId);
    expect(createData.totalGamesPlayed).toBe(1);
    expect(createData.totalWins).toBe(1); // Alice is rank 1
    expect(createData.currentWinStreak).toBe(1);
    expect(createData.bestWinStreak).toBe(1);
  });

  it('should update existing RMHboxProfile with incremented stats', async () => {
    const bob = createPlayer(MOCK_USERS.bob);
    const players = new Map([[bob.userId, bob]]);
    const results = createMockResults([bob]);

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-2',
    });
    mockDb.rMHboxProfile.findMany.mockResolvedValue([
      {
        id: 'profile-bob',
        userId: bob.userId,
        totalGamesPlayed: 5,
        totalWins: 2,
        totalScore: 500,
        totalPlayTimeMs: 30000,
        minigameStats: {},
        currentWinStreak: 1,
        bestWinStreak: 3,
      },
    ]);

    await service.persistMatchResults('LOBBY01', 'category-crash', results, players, null);

    expect(mockDb.rMHboxProfile.update).toHaveBeenCalledTimes(1);
    const updateData = mockDb.rMHboxProfile.update.mock.calls[0][0].data;
    expect(updateData.totalGamesPlayed).toEqual({
      increment: 1,
    });
    expect(updateData.totalScore).toEqual({
      increment: 100,
    }); // Score for rank 1
  });

  it('should reset win streak when player does not win', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const bob = createPlayer(MOCK_USERS.bob);
    const players = new Map([
      [alice.userId, alice],
      [bob.userId, bob],
    ]);
    const results = createMockResults([alice, bob]); // Alice wins, Bob is 2nd

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-3',
    });
    // Profiles are read for the whole match in one query: Bob already has one
    // (with a streak), Alice does not, so she is simply absent from the result.
    mockDb.rMHboxProfile.findMany.mockResolvedValue([
      {
        id: 'profile-bob',
        userId: bob.userId,
        totalGamesPlayed: 3,
        totalWins: 2,
        totalScore: 300,
        totalPlayTimeMs: 20000,
        minigameStats: {},
        currentWinStreak: 2,
        bestWinStreak: 2,
      },
    ]);
    mockDb.rMHboxProfile.create.mockResolvedValue({
      id: 'profile-alice',
      userId: alice.userId,
    });

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    // Bob's win streak should be reset to 0
    const bobUpdate = mockDb.rMHboxProfile.update.mock.calls[0][0].data;
    expect(bobUpdate.currentWinStreak).toBe(0);
    expect(bobUpdate.bestWinStreak).toBe(2); // Best stays the same
  });

  it('should increment win streak and update best when player wins', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const players = new Map([[alice.userId, alice]]);
    const results = createMockResults([alice]);

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-4',
    });
    mockDb.rMHboxProfile.findMany.mockResolvedValue([
      {
        id: 'profile-alice',
        userId: alice.userId,
        totalGamesPlayed: 5,
        totalWins: 3,
        totalScore: 500,
        totalPlayTimeMs: 30000,
        minigameStats: {},
        currentWinStreak: 2,
        bestWinStreak: 3,
      },
    ]);

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    const updateData = mockDb.rMHboxProfile.update.mock.calls[0][0].data;
    expect(updateData.currentWinStreak).toBe(3); // 2 + 1
    expect(updateData.bestWinStreak).toBe(3); // max(3, 3) = 3
  });

  it('should update bestWinStreak when current exceeds best', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const players = new Map([[alice.userId, alice]]);
    const results = createMockResults([alice]);

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-5',
    });
    mockDb.rMHboxProfile.findMany.mockResolvedValue([
      {
        id: 'profile-alice',
        userId: alice.userId,
        totalGamesPlayed: 5,
        totalWins: 3,
        totalScore: 500,
        totalPlayTimeMs: 30000,
        minigameStats: {},
        currentWinStreak: 3,
        bestWinStreak: 3,
      },
    ]);

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    const updateData = mockDb.rMHboxProfile.update.mock.calls[0][0].data;
    expect(updateData.currentWinStreak).toBe(4); // 3 + 1
    expect(updateData.bestWinStreak).toBe(4); // max(3, 4) = 4
  });

  it('should update per-minigame stats in minigameStats JSON', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const players = new Map([[alice.userId, alice]]);
    const results = createMockResults([alice]);

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-6',
    });
    mockDb.rMHboxProfile.findMany.mockResolvedValue([
      {
        id: 'profile-alice',
        userId: alice.userId,
        totalGamesPlayed: 2,
        totalWins: 1,
        totalScore: 200,
        totalPlayTimeMs: 10000,
        minigameStats: {
          'rhyme-time': {
            gamesPlayed: 1,
            wins: 1,
            bestScore: 100,
            totalScore: 100,
            totalRank: 1,
            averageRank: 1,
          },
        },
        currentWinStreak: 1,
        bestWinStreak: 1,
      },
    ]);

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    const updateData = mockDb.rMHboxProfile.update.mock.calls[0][0].data;
    const updatedStats = updateData.minigameStats['rhyme-time'];
    expect(updatedStats.gamesPlayed).toBe(2);
    expect(updatedStats.wins).toBe(2);
    expect(updatedStats.bestScore).toBe(100); // max(100, 100)
    expect(updatedStats.totalScore).toBe(200);
  });

  it('should not throw when database write fails (fire-and-forget)', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const players = new Map([[alice.userId, alice]]);
    const results = createMockResults([alice]);

    mockDb.rMHboxMatch.create.mockRejectedValue(new Error('DB connection failed'));

    // Should not throw
    await expect(service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null)).resolves.not.toThrow();
  });

  it('should handle empty results gracefully', async () => {
    const players = new Map<string, ReturnType<typeof createPlayer>>();
    const results = createMockResults([]);

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-empty',
    });

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    expect(mockDb.rMHboxMatch.create).toHaveBeenCalledTimes(1);
    expect(mockDb.rMHboxMatchPlayer.create).toHaveBeenCalledTimes(0);
  });

  it('should skip players not found in the players map', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const players = new Map([[alice.userId, alice]]);
    // Results include bob who is NOT in the players map
    const results = createMockResults([alice, createPlayer(MOCK_USERS.bob)]);

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-skip',
    });
    mockDb.rMHboxProfile.findUnique.mockResolvedValue(null);
    mockDb.rMHboxProfile.create.mockResolvedValue({
      id: 'profile-alice',
      userId: alice.userId,
    });

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    // Only Alice should get a profile and match player record
    expect(mockDb.rMHboxProfile.create).toHaveBeenCalledTimes(1);
    expect(mockDb.rMHboxMatchPlayer.create).toHaveBeenCalledTimes(1);
  });

  it('should skip transient Discord identities, which have no user row', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const guest = createPlayer({
      ...MOCK_USERS.bob,
      userId: 'discord:1234567890',
      userName: 'Guest',
    });
    const players = new Map([
      [alice.userId, alice],
      [guest.userId, guest],
    ]);
    const results = createMockResults([alice, guest]);

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-guest',
    });
    mockDb.rMHboxProfile.findMany.mockResolvedValue([]);
    mockDb.rMHboxProfile.create.mockResolvedValue({
      id: 'profile-alice',
      userId: alice.userId,
    });

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    // The guest is never looked up or written — RMHboxProfile.userId is a
    // foreign key to User, so a `discord:` id would raise P2003.
    const lookup = mockDb.rMHboxProfile.findMany.mock.calls[0][0];
    expect(lookup.where.userId.in).toEqual([alice.userId]);
    expect(mockDb.rMHboxProfile.create).toHaveBeenCalledTimes(1);
    expect(mockDb.rMHboxProfile.create.mock.calls[0][0].data.userId).toBe(alice.userId);
    expect(mockDb.rMHboxMatchPlayer.create).toHaveBeenCalledTimes(1);
  });

  it('should still persist the other players when one player write fails', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const bob = createPlayer(MOCK_USERS.bob);
    const players = new Map([
      [alice.userId, alice],
      [bob.userId, bob],
    ]);
    const results = createMockResults([alice, bob]);

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-partial',
    });
    mockDb.rMHboxProfile.findMany.mockResolvedValue([]);
    mockDb.rMHboxProfile.create.mockRejectedValueOnce(new Error('deleted account')).mockResolvedValueOnce({
      id: 'profile-bob',
      userId: bob.userId,
    });

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, null);

    // Alice's failure must not take Bob's row down with it.
    expect(mockDb.rMHboxMatchPlayer.create).toHaveBeenCalledTimes(1);
    expect(mockDb.rMHboxMatchPlayer.create.mock.calls[0][0].data.userId).toBe(bob.userId);
  });

  it('should store gameLog when provided', async () => {
    const alice = createPlayer(MOCK_USERS.alice);
    const players = new Map([[alice.userId, alice]]);
    const results = createMockResults([alice]);
    const gameLog = {
      events: [
        {
          timestamp: Date.now(),
          type: 'answer',
          data: {
            correct: true,
          },
        },
      ],
    };

    mockDb.rMHboxMatch.create.mockResolvedValue({
      id: 'match-log',
    });
    mockDb.rMHboxProfile.findUnique.mockResolvedValue(null);
    mockDb.rMHboxProfile.create.mockResolvedValue({
      id: 'profile-alice',
      userId: alice.userId,
    });

    await service.persistMatchResults('LOBBY01', 'rhyme-time', results, players, gameLog);

    const createData = mockDb.rMHboxMatch.create.mock.calls[0][0].data;
    expect(createData.gameLog).toEqual(gameLog);
  });
});
