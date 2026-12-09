/**
 * Guesses at a password-locked watch room are limited per account and room, and that limit outlives the socket:
 * the old check was a plain `!==` behind a per-socket bucket that a reconnect reset, on rooms public browse lists.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../../lib/redis.server', () => ({
  redisSubscribe: () => () => {},
}));
vi.mock('../prisma-client', () => ({
  getPrismaClient: () => ({}),
  disconnectPrisma: () => Promise.resolve(),
}));

import { RoomManager } from '../room-manager';
import { resetRoomPasswordGuardForTests, tryRoomPassword } from '../room-password';
import { S2C } from '../../../lib/rmhtube/events';

beforeEach(() => resetRoomPasswordGuardForTests());

describe('tryRoomPassword', () => {
  it('accepts the right password and refuses a wrong one', () => {
    const who = { roomId: 'R1', userId: 'u1', socketId: 's1' };
    expect(tryRoomPassword('hunter2', 'hunter2', who)).toBe('ok');
    expect(tryRoomPassword('hunter2', 'hunter3', who)).toBe('wrong');
    expect(tryRoomPassword('hunter2', undefined, who)).toBe('wrong');
  });

  it('locks an account out of a room after 5 wrong guesses, across new sockets, even for the right password', () => {
    for (let i = 0; i < 5; i++) {
      expect(tryRoomPassword('secret', `guess-${i}`, { roomId: 'R2', userId: 'attacker', socketId: `s-${i}` })).toBe(
        'wrong',
      );
    }
    expect(tryRoomPassword('secret', 'secret', { roomId: 'R2', userId: 'attacker', socketId: 's-new' })).toBe(
      'rate-limited',
    );
    // Someone else is not locked out by it.
    expect(tryRoomPassword('secret', 'secret', { roomId: 'R2', userId: 'friend', socketId: 's-f' })).toBe('ok');
  });
});

describe('joining a locked room', () => {
  function setup() {
    const io = {
      to: () => ({ emit: () => undefined }),
      in: () => ({ socketsLeave: () => undefined }),
    };
    const rm = new RoomManager(io as never);
    rm.rooms.set('LOCKED', {
      id: 'LOCKED',
      scheduledFor: null,
      bannedUsers: [],
      members: new Map(),
      settings: { password: 'correct horse' },
    } as never);
    return rm;
  }

  let seq = 0;
  async function join(rm: RoomManager, userId: string, password: string) {
    const emitted: { event: string; payload: { code?: string } }[] = [];
    const socket = {
      id: `sock-${++seq}`,
      data: { userId, userName: userId, avatarUrl: null },
      emit: (event: string, payload: { code?: string }) => emitted.push({ event, payload }),
    };
    await (rm as unknown as { joinRoom(s: unknown, p: unknown): Promise<void> }).joinRoom(socket, {
      roomId: 'LOCKED',
      password,
    });
    return emitted.filter((e) => e.event === S2C.ERROR).map((e) => e.payload.code);
  }

  it('answers WRONG_PASSWORD, then RATE_LIMITED once the account is out of guesses', async () => {
    const rm = setup();
    for (let i = 0; i < 5; i++) expect(await join(rm, 'guesser', `nope-${i}`)).toEqual(['WRONG_PASSWORD']);
    expect(await join(rm, 'guesser', 'also-wrong')).toEqual(['RATE_LIMITED']);
  });
});
