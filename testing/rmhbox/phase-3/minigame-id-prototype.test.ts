/**
 * Minigame ids arrive in client payloads and index the registry. Names inherited from Object.prototype
 * ('constructor', 'toString', '__proto__') used to look registered: a truthy value with no player limits, so a
 * solo host passed every check, "played" a game with no handler for 60 s and was recorded as its winner.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Server, Socket } from 'socket.io';
import { LobbyManager } from '../../../server/rmhbox/lobby-manager';
import { GameCoordinator } from '../../../server/rmhbox/game-coordinator';
import { LeaderboardService } from '../../../server/rmhbox/leaderboard';
import { StateSyncService } from '../../../server/rmhbox/state-sync';
import { C2S, S2C } from '../../../lib/rmhbox/events';
import { MINIGAME_REGISTRY, isMinigameId, isMinigamePlayable } from '../../../lib/rmhbox/minigame-registry';
import { callEvent, createMockServer, createMockSocket, findLastEmitted, MOCK_USERS, registerSocket } from './setup';

const INHERITED = ['__proto__', 'constructor', 'toString', 'hasOwnProperty', 'valueOf'];

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe('the minigame registry', () => {
  it('holds its own entries only', () => {
    for (const id of INHERITED) {
      expect(isMinigameId(id)).toBe(false);
      expect(MINIGAME_REGISTRY[id]).toBeUndefined();
      expect(id in MINIGAME_REGISTRY).toBe(false);
      expect(isMinigamePlayable(id, 1)).toBe(false);
    }
    expect(isMinigameId('rhyme-time')).toBe(true);
    expect(isMinigamePlayable('rhyme-time', 2)).toBe(true);
    expect(Object.keys(MINIGAME_REGISTRY).length).toBeGreaterThan(0);
  });
});

describe('selecting a minigame by an inherited name', () => {
  it('is refused for a solo host, starts nothing and records nothing', () => {
    const serverData = createMockServer();
    const lobbyManager = new LobbyManager(serverData.server as unknown as Server);
    const stateSync = new StateSyncService(serverData.server as unknown as Server, lobbyManager);
    const coordinator = new GameCoordinator(serverData.server as unknown as Server, lobbyManager, stateSync);
    const persist = vi.spyOn(LeaderboardService.prototype, 'persistMatchResults').mockResolvedValue();
    const before = Object.getOwnPropertyNames(Object.prototype).sort();

    const host = createMockSocket(MOCK_USERS.alice);
    registerSocket(serverData, host);
    lobbyManager.handleConnection(host.socket as unknown as Socket);
    coordinator.handleConnection(host.socket as unknown as Socket);
    callEvent(host, 'rmhbox:lobby:create', {});
    const { lobbyId } = findLastEmitted(host.emitted, S2C.LOBBY_CREATED)!.data as { lobbyId: string };

    for (const minigameId of INHERITED) {
      callEvent(host, C2S.GAME_SELECT, { lobbyId, minigameId });
      expect((findLastEmitted(host.emitted, S2C.ERROR)?.data as { code: string }).code).toBe('INVALID_GAME');
      expect(lobbyManager.getLobby(lobbyId)!.state).toBe('WAITING');
    }

    // The flow itself refuses them too (the vote and pick paths end here).
    for (const minigameId of INHERITED) {
      coordinator.startGameFlow(lobbyId, minigameId);
      const lobby = lobbyManager.getLobby(lobbyId)!;
      expect(lobby.state).toBe('WAITING');
      expect(lobby.currentGame).toBeNull();
    }

    vi.advanceTimersByTime(5 * 60_000);
    expect(lobbyManager.getLobby(lobbyId)!.state).toBe('WAITING');
    expect(persist).not.toHaveBeenCalled();
    expect(Object.getOwnPropertyNames(Object.prototype).sort()).toEqual(before);
  });
});
