import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Server, Socket } from 'socket.io';

/**
 * Hold'em RAISE trusts nothing the client says about the amount.
 *
 * The exploit: a short all-in sent as a RAISE below the current bet lowered
 * room.currentBet and set room.minRaise negative; the next player's RAISE with
 * a smaller (or negative) total then had a negative toAdd, moving chips out of
 * the pot into their stack, which cash-out credited as real coins.
 *
 * Every step below checks that stacks + pot still equal the 400 bought in.
 */

const mocks = vi.hoisted(() => ({
  debit: vi.fn(),
  credit: vi.fn(),
}));

vi.mock('../../../../server/socket-server/prisma-client', () => ({
  getPrismaClient: () => ({
    $transaction: async (fn: (tx: unknown) => unknown) => fn({}),
  }),
}));
vi.mock('../../../../lib/economy/ledger-core', () => ({
  debitCoinsOn: (...args: unknown[]) => mocks.debit(...args),
  creditCoinsOn: (...args: unknown[]) => mocks.credit(...args),
  getBalanceOn: async () => 100,
}));
vi.mock('../../../../server/socket-server/rate-limit', () => ({
  checkRateLimit: () => true,
}));
vi.mock('../../../../server/socket-server/logger', () => ({
  logger: { info: vi.fn(), warn: vi.fn(), error: vi.fn() },
}));

type Handler = (payload?: unknown) => unknown;
type Emitted = Array<{ event: string; payload: unknown }>;
interface TableState {
  pot: number;
  currentBet: number;
  minRaise: number;
  currentTurnUserId: string | null;
  phase: string;
  players: Array<{ userId: string; totalChips: number; currentBet: number; allIn: boolean }>;
}

function makeIo() {
  const sockets = new Map<string, unknown>();
  const io = { to: () => ({ emit: () => {} }), sockets: { sockets } } as unknown as Server;
  return { io, sockets };
}

function makeSocket(io: ReturnType<typeof makeIo>, id: string, userId: string) {
  const handlers = new Map<string, Handler>();
  const emitted: Emitted = [];
  const socket = {
    id,
    connected: true,
    data: { userId, userName: userId },
    on: (event: string, h: Handler) => handlers.set(event, h),
    emit: (event: string, payload: unknown) => emitted.push({ event, payload }),
    join: () => {},
    leave: () => {},
  };
  io.sockets.set(id, socket);
  return { socket: socket as unknown as Socket, handlers, emitted };
}

async function flush() {
  for (let i = 0; i < 50; i++) await Promise.resolve();
}

function lastState(emitted: Emitted): TableState {
  const states = emitted.filter((e) => e.event === 'holdem:table_state');
  return states[states.length - 1]!.payload as TableState;
}

function chipsOnTable(s: TableState): number {
  return s.pot + s.players.reduce((sum, p) => sum + p.totalChips, 0);
}

function stack(s: TableState, userId: string): number {
  return s.players.find((p) => p.userId === userId)!.totalChips;
}

function errorCount(emitted: Emitted): number {
  return emitted.filter((e) => e.event === 'holdem:error').length;
}

beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers();
  mocks.debit.mockReset().mockResolvedValue(undefined);
  mocks.credit.mockReset().mockResolvedValue(undefined);
});
afterEach(() => {
  vi.useRealTimers();
});

describe("hold'em raise guards", () => {
  async function seatTwo() {
    const he = await import('../holdem');
    const io = makeIo();
    he.initializeHoldem(io.io);
    const a = makeSocket(io, 'he-a', 'he-user-a');
    const b = makeSocket(io, 'he-b', 'he-user-b');
    he.registerHoldemHandlers(io.io, a.socket);
    he.registerHoldemHandlers(io.io, b.socket);
    a.handlers.get('holdem:create_room')!({ name: 'T' }); // buy-in 200, blinds 5/10
    await flush();
    const roomId = (a.emitted.find((e) => e.event === 'holdem:room_created')!.payload as { roomId: string }).roomId;
    b.handlers.get('holdem:join_room')!({ roomId });
    await flush();
    a.handlers.get('holdem:sit_in')!();
    b.handlers.get('holdem:sit_in')!(); // A dealer + SB (acts first), B BB
    return { he, io, a, b };
  }

  it('a short all-in RAISE below the current bet cannot lower it, and a negative raise mints nothing', async () => {
    const { he, a, b } = await seatTwo();

    // Hand 1: leave B with a short stack of 8.
    a.handlers.get('holdem:raise')!({ amount: 20 });
    let s = lastState(a.emitted);
    expect(s.currentBet).toBe(20);
    expect(s.minRaise).toBe(10);
    b.handlers.get('holdem:raise')!({ amount: 192 });
    a.handlers.get('holdem:all_in')!();
    b.handlers.get('holdem:fold')!();
    s = lastState(a.emitted);
    expect(stack(s, 'he-user-a')).toBe(392);
    expect(stack(s, 'he-user-b')).toBe(8);
    expect(chipsOnTable(s)).toBe(400);

    // Hand 2: B dealer + SB (5 posted, 3 behind) acts first against A's BB of 10.
    await vi.advanceTimersByTimeAsync(10_000);
    s = lastState(a.emitted);
    expect(s.currentTurnUserId).toBe('he-user-b');
    expect(s.currentBet).toBe(10);

    // B "raises" to 8 — everything B has, below the current bet: a short all-in.
    b.handlers.get('holdem:raise')!({ amount: 8 });
    s = lastState(a.emitted);
    expect(s.currentBet).toBe(10);
    expect(s.minRaise).toBe(10);
    expect(s.players.find((p) => p.userId === 'he-user-b')!.allIn).toBe(true);
    expect(s.currentTurnUserId).toBe('he-user-a');
    expect(chipsOnTable(s)).toBe(400);
    const aBefore = stack(s, 'he-user-a');
    expect(aBefore).toBe(382);

    // A tries totals below their own bet, negative, fractional and sub-minimum.
    const errorsBefore = errorCount(a.emitted);
    for (const amount of [6, -980, 0, 12.5, 15, Number.MAX_SAFE_INTEGER + 2, '50']) {
      a.handlers.get('holdem:raise')!({ amount });
    }
    a.handlers.get('holdem:raise')!(undefined);
    expect(errorCount(a.emitted) - errorsBefore).toBe(8);
    s = lastState(a.emitted);
    expect(stack(s, 'he-user-a')).toBe(aBefore);
    expect(s.pot).toBe(18);
    expect(s.currentTurnUserId).toBe('he-user-a');
    expect(chipsOnTable(s)).toBe(400);

    // A checks; the board runs out and the hand settles without minting.
    a.handlers.get('holdem:check')!();
    await vi.advanceTimersByTimeAsync(3_500);
    s = lastState(a.emitted);
    expect(s.phase).toBe('results');
    expect(chipsOnTable(s)).toBe(400);

    const summary = await he.cashOutHoldemOnShutdown();
    expect(summary.amount).toBe(400);
    const credited = (mocks.credit.mock.calls as [unknown, string, number][]).reduce(
      (sum, [, , amount]) => sum + amount,
      0,
    );
    expect(credited).toBe(400);
  });

  it('a legal raise still works, and the minimum raise resets to the big blind each street', async () => {
    const { he, a, b } = await seatTwo();

    a.handlers.get('holdem:raise')!({ amount: 60 }); // raise by 50
    let s = lastState(a.emitted);
    expect(s.currentBet).toBe(60);
    expect(s.minRaise).toBe(50);
    b.handlers.get('holdem:raise')!({ amount: 100 }); // raise by 40 < 50: refused
    expect(errorCount(b.emitted)).toBe(1);
    b.handlers.get('holdem:call')!();
    s = lastState(a.emitted);
    expect(s.phase).toBe('flop');
    expect(s.currentBet).toBe(0);
    expect(s.minRaise).toBe(10);
    expect(chipsOnTable(s)).toBe(400);

    // B acts first post-flop; a raise to everything goes through the all-in path.
    b.handlers.get('holdem:raise')!({ amount: 140 });
    s = lastState(a.emitted);
    expect(s.players.find((p) => p.userId === 'he-user-b')!.allIn).toBe(true);
    expect(s.currentBet).toBe(140);
    expect(chipsOnTable(s)).toBe(400);

    await he.cashOutHoldemOnShutdown();
  });
});
