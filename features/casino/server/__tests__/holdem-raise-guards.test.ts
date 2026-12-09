import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Server, Socket } from 'socket.io';

/**
 * Hold'em raise guards. A short all-in sent as `holdem:raise` once lowered the
 * table's bet and set minRaise negative; the next player's "raise" then had a
 * negative toAdd, took chips back out of the pot, and cash-out turned them into
 * coins. The raise must never lower the bet, never set minRaise below the big
 * blind, and the chips at the table must add up to what was bought in.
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
  getBalanceOn: async () => 1_000,
  getBalancesOn: async (_tx: unknown, ids: string[]) => new Map(ids.map((id) => [id, 1_000])),
}));
vi.mock('../../../../server/socket-server/rate-limit', () => ({
  checkRateLimit: () => true,
}));
vi.mock('../../../../server/socket-server/logger', () => ({
  logger: { info: vi.fn(), warn: vi.fn(), error: vi.fn() },
}));

type Handler = (payload?: unknown) => unknown;
interface Emitted {
  event: string;
  payload: unknown;
}
interface TableState {
  phase: string;
  currentTurnUserId: string | null;
  currentBet: number;
  minRaise: number;
  bigBlind: number;
  pot: number;
  players: Array<{ userId: string; totalChips: number; currentBet: number }>;
}

function makeIo() {
  const sockets = new Map<string, unknown>();
  const io = { to: () => ({ emit: () => {} }), sockets: { sockets } } as unknown as Server;
  return { io, sockets };
}

function makeSocket(io: ReturnType<typeof makeIo>, id: string, userId: string) {
  const handlers = new Map<string, Handler>();
  const emitted: Emitted[] = [];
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
  return { socket: socket as unknown as Socket, handlers, emitted, userId };
}

async function flush() {
  for (let i = 0; i < 50; i++) await Promise.resolve();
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

async function seatTwo() {
  const he = await import('../holdem');
  const io = makeIo();
  he.initializeHoldem(io.io);
  const a = makeSocket(io, 'he-a', 'he-user-a');
  const b = makeSocket(io, 'he-b', 'he-user-b');
  he.registerHoldemHandlers(io.io, a.socket);
  he.registerHoldemHandlers(io.io, b.socket);
  a.handlers.get('holdem:create_room')!({ name: 'T' }); // blinds 5/10, buy-in 200
  await flush();
  const roomId = (a.emitted.find((e) => e.event === 'holdem:room_created')!.payload as { roomId: string }).roomId;
  b.handlers.get('holdem:join_room')!({ roomId });
  await flush();
  a.handlers.get('holdem:sit_in')!();
  b.handlers.get('holdem:sit_in')!(); // two seated → blinds posted, hand dealt
  const seats = [a, b];

  const state = (): TableState => {
    const last = [...a.emitted].reverse().find((e) => e.event === 'holdem:table_state');
    return last!.payload as TableState;
  };
  const toAct = () => seats.find((s) => s.userId === state().currentTurnUserId)!;
  const other = (s: (typeof seats)[number]) => seats.find((x) => x !== s)!;
  const chips = (s: (typeof seats)[number]) => state().players.find((p) => p.userId === s.userId)!.totalChips;
  const atTable = () => state().players.reduce((sum, p) => sum + p.totalChips, 0) + state().pot;
  return { he, io, a, b, state, toAct, other, chips, atTable };
}

describe("hold'em raise guards", () => {
  it('a short all-in sent as a raise never lowers the bet, and the next raise cannot pull chips back', async () => {
    const t = await seatTwo();

    // Hand 1: the first to act raises to 100 and the other folds, so the
    // stacks end up 210 / 190.
    const first = t.toAct();
    first.handlers.get('holdem:raise')!({ amount: 100 });
    t.toAct().handlers.get('holdem:fold')!();
    await vi.advanceTimersByTimeAsync(10_000); // results → next hand
    const big = t.chips(t.a) > t.chips(t.b) ? t.a : t.b;
    const short = t.other(big);
    expect(t.atTable()).toBe(400);

    // Hand 2: get the action to the big stack facing no raise, then it raises
    // to leave itself a few chips, putting the short stack's whole stack below
    // the bet.
    if (t.toAct() === short) short.handlers.get('holdem:call')!();
    expect(t.toAct()).toBe(big);
    const bigTotal = t.chips(big) + t.state().players.find((p) => p.userId === big.userId)!.currentBet;
    big.handlers.get('holdem:raise')!({ amount: bigTotal - 5 });
    const betBefore = t.state().currentBet;
    expect(betBefore).toBe(bigTotal - 5);

    // The short stack sends its whole stack as a "raise", below the bet.
    const shortMe = t.state().players.find((p) => p.userId === short.userId)!;
    const shortAllIn = shortMe.totalChips + shortMe.currentBet;
    expect(shortAllIn).toBeLessThan(betBefore);
    short.handlers.get('holdem:raise')!({ amount: shortAllIn });

    const after = t.state();
    expect(after.currentBet === betBefore || after.phase !== 'preflop').toBe(true);
    expect(after.minRaise).toBeGreaterThanOrEqual(after.bigBlind);

    // The big stack tries a raise below its own bet (and a negative one).
    const bigChipsBefore = t.chips(big);
    big.handlers.get('holdem:raise')!({ amount: shortAllIn - 15 });
    big.handlers.get('holdem:raise')!({ amount: -1_000 });
    expect(t.chips(big)).toBe(bigChipsBefore);
    for (const p of t.state().players) expect(p.totalChips).toBeGreaterThanOrEqual(0);

    // Run the hand out: chips at the table are conserved, and shutdown pays
    // back exactly what was bought in.
    await vi.advanceTimersByTimeAsync(5_000);
    expect(t.atTable()).toBe(400);
    const summary = await t.he.cashOutHoldemOnShutdown();
    expect(summary.amount).toBe(400);
  });

  it('rejects a raise below the current bet and non-numeric amounts without moving chips', async () => {
    const t = await seatTwo();
    const actor = t.toAct();
    const before = t.chips(actor);
    actor.handlers.get('holdem:raise')!({ amount: 3 });
    actor.handlers.get('holdem:raise')!({ amount: -50 });
    actor.handlers.get('holdem:raise')!({ amount: 'lots' });
    actor.handlers.get('holdem:raise')!({ amount: Number.NaN });
    actor.handlers.get('holdem:raise')!(null);
    expect(t.toAct()).toBe(actor);
    expect(t.chips(actor)).toBe(before);
    expect(t.atTable()).toBe(400);
  });

  it('a full raise still raises and reopens the action', async () => {
    const t = await seatTwo();
    const actor = t.toAct();
    actor.handlers.get('holdem:raise')!({ amount: 40 });
    expect(t.state().currentBet).toBe(40);
    expect(t.state().minRaise).toBe(30);
    expect(t.toAct()).toBe(t.other(actor));
    expect(t.atTable()).toBe(400);
  });
});
