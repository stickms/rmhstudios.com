import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Server, Socket } from 'socket.io';

/**
 * Coin-safety of the casino betting phase (roulette + blackjack): a debited
 * stake must either land in the round or be refunded — never vanish.
 *
 *   - a bet whose debit commits after betting closed is refunded
 *   - the "nobody bet" 2s restart timer cannot restart a betting phase that a
 *     join already started (it used to zero every debited bet)
 *   - leaving during betting refunds the uncommitted stake
 *   - a double-clicked blackjack bet debits once
 */

const mocks = vi.hoisted(() => ({
  debit: vi.fn(),
  credit: vi.fn(),
}));

vi.mock('../../../../server/socket-server/db-client', () => ({
  getDb: () => ({
    $transaction: async (fn: (tx: unknown) => unknown) => fn({}),
  }),
}));
vi.mock('../../../../lib/economy/ledger-core', () => ({
  debitCoinsOn: (...args: unknown[]) => mocks.debit(...args),
  creditCoinsOn: (...args: unknown[]) => mocks.credit(...args),
  getBalanceOn: async () => 100,
  getBalancesOn: async (_tx: unknown, ids: string[]) => new Map(ids.map((id) => [id, 100])),
}));
vi.mock('../../../../server/socket-server/rate-limit', () => ({
  checkRateLimit: () => true,
}));
vi.mock('../../../../server/socket-server/logger', () => ({
  logger: {
    info: vi.fn(),
    warn: vi.fn(),
    error: vi.fn(),
  },
}));

import { handleRouletteDisconnect, initializeRoulette, registerRouletteHandlers } from '../roulette';
import {
  handleBlackjackDisconnect,
  initializeBlackjackPublicTable,
  registerBlackjackHandlers,
} from '../blackjack';

type Handler = (payload?: unknown) => unknown;

function makeIo() {
  const roomEmits: Array<{
    room: string;
    event: string;
    payload: unknown;
  }> = [];
  const sockets = new Map<string, unknown>();
  const io = {
    to: (room: string) => ({
      emit: (event: string, payload: unknown) =>
        roomEmits.push({
          room,
          event,
          payload,
        }),
    }),
    sockets: {
      sockets,
    },
  } as unknown as Server;
  return {
    io,
    roomEmits,
    sockets,
  };
}

function makeSocket(io: ReturnType<typeof makeIo>, id: string, userId: string) {
  const handlers = new Map<string, Handler>();
  const emitted: Array<{
    event: string;
    payload: unknown;
  }> = [];
  const socket = {
    id,
    connected: true,
    data: {
      userId,
      userName: userId,
    },
    on: (event: string, h: Handler) => handlers.set(event, h),
    emit: (event: string, payload: unknown) =>
      emitted.push({
        event,
        payload,
      }),
    join: () => {},
    leave: () => {},
  };
  io.sockets.set(id, socket);
  return {
    socket: socket as unknown as Socket,
    handlers,
    emitted,
  };
}

/** Let queued microtasks (the mocked $transaction chain) run. */
async function flush() {
  for (let i = 0; i < 10; i++) await Promise.resolve();
}

function deferred() {
  let resolve!: () => void;
  const promise = new Promise<void>((r) => (resolve = r));
  return {
    promise,
    resolve,
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  mocks.debit.mockReset().mockResolvedValue(undefined);
  mocks.credit.mockReset().mockResolvedValue(undefined);
});
afterEach(() => {
  vi.useRealTimers();
});

describe('roulette betting lifecycle', () => {
  it('refunds a bet whose debit lands after betting closed, and a stray restart cannot wipe the next round', async () => {
    const io = makeIo();
    initializeRoulette(io.io);
    const a = makeSocket(io, 'rl-a', 'rl-user-a');
    registerRouletteHandlers(io.io, a.socket);
    a.handlers.get('rl:create_room')!({
      name: 'T',
    });
    const roomId = (
      a.emitted.find((e) => e.event === 'rl:room_created')!.payload as {
        roomId: string;
      }
    ).roomId;

    // The debit is slow: betting (25s) closes before it commits.
    const slow = deferred();
    mocks.debit.mockImplementationOnce(() => slow.promise);
    const pending = a.handlers.get('rl:place_bet')!({
      type: 'straight',
      numbers: [17],
      amount: 10,
    });
    vi.advanceTimersByTime(25_000); // betting ends with no committed bets → idle + 2s restart
    slow.resolve();
    await pending;
    await flush();
    expect(mocks.credit).toHaveBeenCalledWith(
      expect.anything(),
      'rl-user-a',
      10,
      expect.objectContaining({
        note: expect.stringMatching(/refund/i),
      }),
    );

    // A second player joins inside the 2s gap: betting starts now.
    const b = makeSocket(io, 'rl-b', 'rl-user-b');
    registerRouletteHandlers(io.io, b.socket);
    b.handlers.get('rl:join_room')!({
      roomId,
    });
    const phasesBefore = io.roomEmits.filter((e) => e.event === 'rl:betting_phase').length;
    await b.handlers.get('rl:place_bet')!({
      type: 'straight',
      numbers: [5],
      amount: 5,
    });
    await flush();

    // The stale restart timer fires: it must not start another betting phase.
    vi.advanceTimersByTime(2_500);
    const phasesAfter = io.roomEmits.filter((e) => e.event === 'rl:betting_phase').length;
    expect(phasesAfter).toBe(phasesBefore);

    // Leaving during betting refunds B's uncommitted stake.
    mocks.credit.mockClear();
    b.handlers.get('rl:leave_room')!();
    await flush();
    expect(mocks.credit).toHaveBeenCalledWith(expect.anything(), 'rl-user-b', 5, expect.anything());
  });
});

describe('blackjack betting lifecycle', () => {
  it('debits a double-clicked bet once and refunds it when the player leaves during betting', async () => {
    const io = makeIo();
    initializeBlackjackPublicTable(io.io);
    const a = makeSocket(io, 'bj-a', 'bj-user-a');
    const b = makeSocket(io, 'bj-b', 'bj-user-b');
    registerBlackjackHandlers(io.io, a.socket);
    registerBlackjackHandlers(io.io, b.socket);
    a.handlers.get('bj:create_room')!({
      name: 'T',
    });
    const roomId = (
      a.emitted.find((e) => e.event === 'bj:room_created')!.payload as {
        roomId: string;
      }
    ).roomId;
    b.handlers.get('bj:join_room')!({
      roomId,
    });

    const slow = deferred();
    mocks.debit.mockImplementationOnce(() => slow.promise);
    const first = a.handlers.get('bj:place_bet')!({
      amount: 10,
    });
    const second = a.handlers.get('bj:place_bet')!({
      amount: 10,
    });
    slow.resolve();
    await Promise.all([first, second]);
    await flush();
    expect(mocks.debit).toHaveBeenCalledTimes(1);

    // B has not bet, so betting is still open: A leaving refunds A's stake.
    mocks.credit.mockClear();
    a.handlers.get('bj:leave_room')!();
    await flush();
    expect(mocks.credit).toHaveBeenCalledWith(
      expect.anything(),
      'bj-user-a',
      10,
      expect.objectContaining({
        note: expect.stringMatching(/refund/i),
      }),
    );
  });
});

describe('coming back to a table and leaving one mid-round', () => {
  it("returns a blackjack player who rejoins by invite code to their own seat, still able to bet", async () => {
    const io = makeIo();
    initializeBlackjackPublicTable(io.io);
    const a = makeSocket(io, 'bj-code-a', 'bj-code-user');
    registerBlackjackHandlers(io.io, a.socket);
    a.handlers.get('bj:create_room')!({});
    const { joinCode } = a.emitted.find((e) => e.event === 'bj:room_created')!.payload as { joinCode: string };

    // The invite link names only the code. It used to put the player out of the
    // table they were at, and leave them mapped to no room.
    const again = makeSocket(io, 'bj-code-a2', 'bj-code-user');
    registerBlackjackHandlers(io.io, again.socket);
    again.handlers.get('bj:join_room')!({ joinCode });
    expect(io.roomEmits.filter((e) => e.event === 'bj:player_left')).toEqual([]);

    await again.handlers.get('bj:place_bet')!({ amount: 10 });
    expect(again.emitted.filter((e) => e.event === 'bj:error')).toEqual([]);
    expect(mocks.debit).toHaveBeenCalledTimes(1);

    again.handlers.get('bj:leave_room')!();
    handleBlackjackDisconnect(io.io, a.socket);
    await flush();
  });

  it('keeps a player at their new table when the round they left settles at the old one', async () => {
    const io = makeIo();
    initializeRoulette(io.io);
    const a = makeSocket(io, 'rl-two-a', 'rl-two-user');
    const b = makeSocket(io, 'rl-two-b', 'rl-two-other');
    registerRouletteHandlers(io.io, a.socket);
    registerRouletteHandlers(io.io, b.socket);
    a.handlers.get('rl:create_room')!({});
    const bet = { type: 'straight', numbers: [5], amount: 5 };
    await a.handlers.get('rl:place_bet')!(bet);
    vi.advanceTimersByTime(25_000); // the wheel spins with A's bet on it

    b.handlers.get('rl:create_room')!({});
    const { roomId } = b.emitted.find((e) => e.event === 'rl:room_created')!.payload as { roomId: string };
    a.handlers.get('rl:join_room')!({ roomId });
    await vi.advanceTimersByTimeAsync(14_000); // the old table pays, shows its results and closes

    // The sweep of the old table used to forget where A sits now.
    mocks.debit.mockClear();
    await a.handlers.get('rl:place_bet')!(bet);
    expect(mocks.debit).toHaveBeenCalledTimes(1);

    handleRouletteDisconnect(io.io, a.socket);
    handleRouletteDisconnect(io.io, b.socket);
    await flush();
  });
});
