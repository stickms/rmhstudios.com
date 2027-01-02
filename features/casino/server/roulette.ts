/**
 * Roulette — Room-based multiplayer handler.
 *
 * Players create or join rooms. Each room runs its own table (`house-tables.ts`).
 * A double-zero wheel of 38 pockets (-1 is the 00).
 * Phases: idle → betting (25s) → spinning → results (8s) → betting.
 */

import { randomUUID } from 'crypto';
import type { Server, Socket } from 'socket.io';
import { C2S, S2C } from '../engine/roulette/events';
import {
  type BetType,
  spin,
  calculatePayout,
  getOutsideBetNumbers,
  DOUBLE_ZERO,
} from '../engine/roulette/logic';
import type {
  TablePhase,
  TableStateSnapshot,
  SpinResultPayload,
  RoundResultPayload,
  SessionStats,
} from '../engine/roulette/types';
import { casinoMs } from './clock';
import {
  createHouseTables,
  liveRoomFields,
  RESTORE_SETTLE_DELAY_MS,
  secondsLeft,
  storedRoomFields,
  storedSeatFields,
  type HouseRoom,
  type HouseSeat,
  type Payout,
} from './house-tables';
import {
  ROULETTE_STAKE_KEYS,
  ROULETTE_TABLE_VERSION,
  parseStoredRouletteTable,
  seatStake,
  tableUnsettled,
  unsavedTableClaims,
  type StoredRouletteTable,
} from './roulette-table-state';

// ── Types ──────────────────────────────────────────────────────────

interface PlayerBet {
  type: BetType;
  numbers: number[];
  amount: number;
}

interface PlayerSeat extends HouseSeat {
  bets: PlayerBet[];
  totalBetThisRound: number;
  lastPayout: number;
  sessionStats: SessionStats;
}

interface RouletteRoom extends HouseRoom<PlayerSeat> {
  phase: TablePhase;
  // True from the moment resolvePayouts has computed this round's payouts
  // (its settlement transaction then owns every bet) until the next betting
  // phase. The phase stays 'spinning' across that await, so shutdown reads
  // this to tell a spin still owed a refund from one already being paid.
  settling: boolean;
  lastResult: number | null;
  history: number[];
}

// ── Constants ──────────────────────────────────────────────────────

const SPIN_ANIMATION_DELAY_MS = casinoMs(5_000);
const MIN_BET = 1;
const MAX_HISTORY = 50;

// ── Bet Validation ─────────────────────────────────────────────────

const INSIDE_BET_COUNTS: Record<string, number> = {
  straight: 1,
  split: 2,
  street: 3,
  corner: 4,
  topline: 5,
  line: 6,
};

const OUTSIDE_BET_TYPES = new Set<BetType>([
  'red',
  'black',
  'odd',
  'even',
  'low',
  'high',
  'dozen1',
  'dozen2',
  'dozen3',
  'column1',
  'column2',
  'column3',
]);

const ALL_BET_TYPES = new Set<BetType>([
  'straight',
  'split',
  'street',
  'corner',
  'line',
  'topline',
  ...OUTSIDE_BET_TYPES,
]);

function isValidBetType(type: string): type is BetType {
  return ALL_BET_TYPES.has(type as BetType);
}

function validateBetNumbers(type: BetType, numbers: number[]): boolean {
  // All numbers must be valid: -1 (00), 0-36
  if (!numbers.every((n) => Number.isInteger(n) && n >= DOUBLE_ZERO && n <= 36)) return false;

  // Outside bets: numbers must match the predefined set
  if (OUTSIDE_BET_TYPES.has(type)) {
    const expected = getOutsideBetNumbers(type);
    if (numbers.length !== expected.length) return false;
    const expectedSet = new Set(expected);
    return numbers.every((n) => expectedSet.has(n));
  }

  // Topline: must be exactly [0, -1, 1, 2, 3]
  if (type === 'topline') {
    const expected = new Set([0, DOUBLE_ZERO, 1, 2, 3]);
    return numbers.length === 5 && numbers.every((n) => expected.has(n));
  }

  // Inside bets: must have correct count and unique numbers
  const expectedCount = INSIDE_BET_COUNTS[type];
  if (!expectedCount || numbers.length !== expectedCount) return false;
  if (new Set(numbers).size !== numbers.length) return false;

  return true;
}

// ── The table ──────────────────────────────────────────────────────

const tables = createHouseTables<PlayerSeat, RouletteRoom, StoredRouletteTable>({
  game: 'roulette',
  label: 'Roulette',
  prefix: 'rl',
  events: { C2S, S2C },
  maxPlayers: 10,
  bettingMs: casinoMs(25_000),
  resultsMs: casinoMs(8_000),

  newRoom: (shared) => ({ ...shared, settling: false, lastResult: null, history: [] }),
  newSeat: (shared) => ({
    ...shared,
    bets: [],
    totalBetThisRound: 0,
    lastPayout: 0,
    sessionStats: { totalBet: 0, totalWon: 0, roundsPlayed: 0 },
  }),
  tableState: serializeTableState,

  clearRound(room) {
    room.settling = false;
    for (const p of room.players.values()) {
      p.bets = [];
      p.totalBetThisRound = 0;
      p.lastPayout = 0;
    }
  },
  playRound: startSpinPhase,
  stakeOn: seatStake,
  emptySeat(seat) {
    seat.bets = [];
    seat.totalBetThisRound = 0;
  },
  unsettled: tableUnsettled,
  describeStake: (seat) => `bets=${seat.bets.length}`,

  keys: ROULETTE_STAKE_KEYS,
  store: serializeRoom,
  parse: parseStoredRouletteTable,
  fromStored: (s) => ({
    ...liveRoomFields(s),
    phase: s.phase,
    settling: s.settling,
    lastResult: s.lastResult,
    history: s.history,
  }),
  claimsFor: unsavedTableClaims,
  resumeRound(room) {
    if (room.phase !== 'spinning' || room.lastResult === null) return false;
    // The wheel has landed (the number is stored): only the payout is pending.
    // If the settlement had started (`settling`) it runs again; it is computed
    // from the stored number and bets, and its credits are keyed per stake.
    scheduleSettlement(room, room.lastResult, RESTORE_SETTLE_DELAY_MS);
    return true;
  },
});

function serializeTableState(room: RouletteRoom): TableStateSnapshot {
  return {
    tableId: room.roomId,
    phase: room.phase,
    roundNumber: room.roundNumber,
    players: Array.from(room.players.values(), (p) => ({
      userId: p.userId,
      userName: p.userName,
      avatarUrl: p.avatarUrl,
      seatIndex: p.seatIndex,
      bets: p.bets.map((b) => ({ type: b.type, numbers: b.numbers, amount: b.amount })),
      totalBetThisRound: p.totalBetThisRound,
      lastPayout: p.lastPayout,
      sessionStats: p.sessionStats,
    })),
    bettingCountdown: secondsLeft(room.bettingDeadline),
    lastResult: room.lastResult,
    history: room.history,
  };
}

/** A live room as it is stored: no timers, deadlines or socket ids. */
function serializeRoom(room: RouletteRoom): StoredRouletteTable {
  return {
    v: ROULETTE_TABLE_VERSION,
    ...storedRoomFields(room),
    phase: room.phase,
    settling: room.settling,
    players: Array.from(room.players.values(), (p) => ({
      ...storedSeatFields(p),
      bets: p.bets.map((b) => ({ type: b.type, numbers: [...b.numbers], amount: b.amount })),
      totalBetThisRound: p.totalBetThisRound,
      lastPayout: p.lastPayout,
      sessionStats: { ...p.sessionStats },
    })),
    lastResult: room.lastResult,
    history: [...room.history],
  };
}

// ── The spin ───────────────────────────────────────────────────────

function startSpinPhase(room: RouletteRoom) {
  room.phase = 'spinning';

  // Determine result server-side
  const result = spin();

  // Store result on room so the table state includes it
  room.lastResult = result;

  // Send spin result immediately so client can start animation
  const spinPayload: SpinResultPayload = { result };
  tables.emitToRoom(room, S2C.SPIN_RESULT, spinPayload);

  tables.broadcast(room);

  // Wait for client animation to complete, then resolve payouts
  scheduleSettlement(room, result, SPIN_ANIMATION_DELAY_MS);
}

function scheduleSettlement(room: RouletteRoom, result: number, delayMs: number) {
  room.timers.start('spin', delayMs, () => void tables.inFlight.track(resolvePayouts(room, result)));
}

async function resolvePayouts(room: RouletteRoom, result: number) {
  if (room.phase !== 'spinning' || !tables.isLive(room)) return;
  // From here the settlement below owns every bet on the table (see `settling`).
  // `settling` on the way in happens only on a restored table that was saved
  // while this settlement was in flight: its history and statistics are
  // already counted.
  const counted = room.settling;
  room.settling = true;
  room.lastResult = result;
  if (!counted) room.history = [result, ...room.history].slice(0, MAX_HISTORY);

  const payouts: Payout[] = [];
  const shown: RoundResultPayload['payouts'] = [];
  for (const p of room.players.values()) {
    if (p.bets.length === 0) continue;

    const payout = p.bets.reduce((sum, bet) => sum + calculatePayout(bet, result), 0);
    p.lastPayout = payout;

    if (!counted) {
      p.sessionStats.totalBet += p.totalBetThisRound;
      p.sessionStats.totalWon += payout;
      p.sessionStats.roundsPlayed++;
    }

    payouts.push({ seat: p, amount: payout });
    shown.push({ userId: p.userId, payout, netGain: payout - p.totalBetThisRound });
  }

  const roundResult: RoundResultPayload = { result, payouts: shown };
  await tables.settle(room, payouts, () => tables.emitToRoom(room, S2C.ROUND_RESULT, roundResult));
}

// ── Player Action Handlers ─────────────────────────────────────────

async function onPlaceBet(socket: Socket, payload: unknown) {
  const at = tables.seatInBetting(socket, C2S.PLACE_BET);
  if (!at) return;
  const { room, seat: player } = at;

  const data = payload as { type?: unknown; numbers?: unknown; amount?: unknown } | null | undefined;
  const betType = typeof data?.type === 'string' ? data.type : '';
  const numbers: number[] = Array.isArray(data?.numbers) ? data.numbers : [];
  const amount = typeof data?.amount === 'number' ? Math.floor(data.amount) : 0;

  if (!isValidBetType(betType)) {
    tables.emitError(socket, 'Invalid bet type.');
    return;
  }
  if (!(amount >= MIN_BET)) {
    tables.emitError(socket, `Bet must be at least ${MIN_BET}.`);
    return;
  }
  if (!validateBetNumbers(betType, numbers)) {
    tables.emitError(socket, 'Invalid numbers for this bet type.');
    return;
  }

  await tables.stake(socket, at, amount, {
    note: 'bet',
    refundNote: 'bet refund (betting closed)',
    action: 'bet',
    closed: 'Betting closed — your bet was refunded.',
    short: 'Not enough coins.',
    failed: 'Failed to place bet.',
    open: () => room.phase === 'betting',
    land() {
      player.bets.push({ type: betType, numbers, amount });
      player.totalBetThisRound += amount;
      player.stakeId ??= randomUUID();
      tables.broadcast(room);
    },
  });
}

async function onClearBets(socket: Socket) {
  const at = tables.seatInBetting(socket, C2S.CLEAR_BETS);
  if (!at) return;
  const { seat: player } = at;
  const cleared = player.bets;
  if (cleared.length === 0) {
    tables.emitError(socket, 'No bets to clear.');
    return;
  }
  await tables.clearBets(socket, at, () => {
    player.bets = [...cleared, ...player.bets];
    player.totalBetThisRound = seatStake(player);
  });
}

// ── Public API ─────────────────────────────────────────────────────

export const initializeRoulette = tables.initialize;
export const listPublicRooms = tables.listPublicRooms;
/** Hub shutdown: see `house-tables.ts`. */
export const refundRouletteOnShutdown = tables.shutdown;
/** Boot, with durable tables on: see `house-tables.ts`. */
export const restoreRouletteTables = tables.restore;

export function registerRouletteHandlers(io: Server, socket: Socket): void {
  tables.register(io, socket);
  socket.on(C2S.PLACE_BET, (payload) => tables.inFlight.track(onPlaceBet(socket, payload)));
  socket.on(C2S.CLEAR_BETS, () => tables.inFlight.track(onClearBets(socket)));
}

export function handleRouletteDisconnect(_io: Server, socket: Socket): void {
  tables.handleDisconnect(socket);
}
