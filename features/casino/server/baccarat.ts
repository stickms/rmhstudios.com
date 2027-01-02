/**
 * Baccarat — Room-based multiplayer handler.
 *
 * Players create or join rooms. Each room runs its own table (`house-tables.ts`).
 * All players bet on the same player/banker hands.
 * Standard baccarat rules with side bets (pairs, dragon bonus).
 * 8-deck shoe, no commission: a banker win on 6 pays half.
 */

import { randomUUID } from 'crypto';
import type { Server, Socket } from 'socket.io';
import { C2S, S2C } from '../engine/baccarat/events';
import {
  type BaccaratResult,
  type Card,
  createShoe,
  handValue,
  isNatural,
  playerDrawsThird,
  bankerDrawsThird,
  determineResult,
  calculateSideBets,
  bankerWinMultiplier,
  PAYOUTS,
} from '../engine/baccarat/logic';
import type {
  TablePhase,
  BetType,
  PlayerBets,
  SessionStats,
  TableStateSnapshot,
  CardRevealPayload,
  RoundResultPayload,
} from '../engine/baccarat/types';
import {
  BACCARAT_STAKE_KEYS,
  BACCARAT_TABLE_VERSION,
  parseStoredBaccaratTable,
  seatStake,
  tableUnsettled,
  unsavedTableClaims,
  type StoredBaccaratTable,
} from './baccarat-table-state';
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

// ── Constants ──────────────────────────────────────────────────────

const CARD_REVEAL_DELAY_MS = casinoMs(800);
const RESHUFFLE_THRESHOLD = 75;
const MIN_BET = 1;
const MAX_HISTORY = 50;

// ── Types ──────────────────────────────────────────────────────────

interface PlayerSeat extends HouseSeat {
  bets: PlayerBets;
  totalBetThisRound: number;
  lastPayout: number;
  sessionStats: SessionStats;
}

interface BaccaratRoom extends HouseRoom<PlayerSeat> {
  phase: TablePhase;
  shoe: Card[];
  playerHand: Card[];
  bankerHand: Card[];
  // Cards revealed so far (for table state serialization)
  revealedPlayerCards: Card[];
  revealedBankerCards: Card[];
  // True from the moment resolveRound has computed this round's payouts (its
  // settlement transaction then owns every bet) until the next betting phase.
  // The phase stays 'dealing'/'drawing' across that await, so shutdown reads
  // this to tell a deal still owed a refund from one already being paid.
  settling: boolean;
  history: BaccaratResult[];
}

// ── Helpers ────────────────────────────────────────────────────────

function drawCard(room: BaccaratRoom): Card {
  if (room.shoe.length < RESHUFFLE_THRESHOLD) {
    room.shoe = createShoe(8);
  }
  return room.shoe.pop()!;
}

function emptyBets(): PlayerBets {
  return {
    player: 0,
    banker: 0,
    tie: 0,
    playerPair: 0,
    bankerPair: 0,
    playerDragon: 0,
    bankerDragon: 0,
  };
}

// ── The table ──────────────────────────────────────────────────────

const tables = createHouseTables<PlayerSeat, BaccaratRoom, StoredBaccaratTable>({
  game: 'baccarat',
  label: 'Baccarat',
  prefix: 'bacc',
  events: { C2S, S2C },
  maxPlayers: 10,
  bettingMs: casinoMs(20_000),
  resultsMs: casinoMs(5_000),

  newRoom: (shared) => ({
    ...shared,
    shoe: createShoe(8),
    playerHand: [],
    bankerHand: [],
    revealedPlayerCards: [],
    revealedBankerCards: [],
    settling: false,
    history: [],
  }),
  newSeat: (shared) => ({
    ...shared,
    bets: emptyBets(),
    totalBetThisRound: 0,
    lastPayout: 0,
    sessionStats: { totalBet: 0, totalWon: 0, roundsPlayed: 0 },
  }),
  tableState: serializeTableState,

  clearRound(room) {
    room.settling = false;
    room.playerHand = [];
    room.bankerHand = [];
    room.revealedPlayerCards = [];
    room.revealedBankerCards = [];
    for (const p of room.players.values()) {
      p.bets = emptyBets();
      p.totalBetThisRound = 0;
      p.lastPayout = 0;
    }
  },
  playRound: (room) => void dealCards(room),
  stakeOn: seatStake,
  emptySeat(seat) {
    seat.bets = emptyBets();
    seat.totalBetThisRound = 0;
  },
  unsettled: tableUnsettled,

  keys: BACCARAT_STAKE_KEYS,
  store: serializeRoom,
  parse: parseStoredBaccaratTable,
  // Every drawn card face up.
  fromStored: (s) => ({
    ...liveRoomFields(s),
    phase: s.phase,
    shoe: s.shoe,
    playerHand: s.playerHand,
    bankerHand: s.bankerHand,
    revealedPlayerCards: [...s.playerHand],
    revealedBankerCards: [...s.bankerHand],
    settling: s.settling,
    history: s.history,
  }),
  claimsFor: unsavedTableClaims,
  resumeRound(room) {
    if (room.phase !== 'dealing' && room.phase !== 'drawing') return false;
    // The reveal chain is not resumed card by card: the hands are completed
    // now and shown whole to whoever rejoins, and only the payout waits. If
    // the settlement had started (`settling`) it runs again; it is computed
    // from the cards, and its credits are keyed per stake.
    completeStoredDeal(room);
    room.revealedPlayerCards = [...room.playerHand];
    room.revealedBankerCards = [...room.bankerHand];
    room.timers.start('settle', RESTORE_SETTLE_DELAY_MS, () => void tables.inFlight.track(resolveRound(room)));
    return true;
  },
});

function serializeTableState(room: BaccaratRoom): TableStateSnapshot {
  return {
    tableId: room.roomId,
    phase: room.phase,
    roundNumber: room.roundNumber,
    players: Array.from(room.players.values(), (p) => ({
      userId: p.userId,
      userName: p.userName,
      avatarUrl: p.avatarUrl,
      seatIndex: p.seatIndex,
      bets: p.bets,
      totalBetThisRound: p.totalBetThisRound,
      lastPayout: p.lastPayout,
      sessionStats: p.sessionStats,
    })),
    // Only send cards that have been revealed already
    playerHand: room.revealedPlayerCards.slice(),
    bankerHand: room.revealedBankerCards.slice(),
    bettingCountdown: secondsLeft(room.bettingDeadline),
    history: room.history,
  };
}

/** A live room as it is stored: no timers, deadlines, socket ids or reveal position. */
function serializeRoom(room: BaccaratRoom): StoredBaccaratTable {
  return {
    v: BACCARAT_TABLE_VERSION,
    ...storedRoomFields(room),
    phase: room.phase,
    settling: room.settling,
    players: Array.from(room.players.values(), (p) => ({
      ...storedSeatFields(p),
      bets: { ...p.bets },
      totalBetThisRound: p.totalBetThisRound,
      lastPayout: p.lastPayout,
      sessionStats: { ...p.sessionStats },
    })),
    shoe: room.shoe.map((c) => ({ ...c })),
    playerHand: room.playerHand.map((c) => ({ ...c })),
    bankerHand: room.bankerHand.map((c) => ({ ...c })),
    history: [...room.history],
  };
}

// ── Card Dealing & Reveal ──────────────────────────────────────────

/** The async deal for `round` may continue (room alive, same round, still dealing). */
function stillDealing(room: BaccaratRoom, round: number): boolean {
  return (
    tables.isLive(room) &&
    room.roundNumber === round &&
    (room.phase === 'dealing' || room.phase === 'drawing')
  );
}

/** Turn one card over and hold it on show. Resolves to whether this is still the same round's deal. */
async function revealCard(room: BaccaratRoom, target: 'player' | 'banker', cardIndex: number): Promise<boolean> {
  const round = room.roundNumber;
  const [hand, revealed] =
    target === 'player'
      ? [room.playerHand, room.revealedPlayerCards]
      : [room.bankerHand, room.revealedBankerCards];
  const card = hand[cardIndex];
  revealed.push(card);
  const payload: CardRevealPayload = { target, card, cardIndex };
  tables.emitToRoom(room, S2C.CARD_REVEAL, payload);
  await new Promise((resolve) => setTimeout(resolve, CARD_REVEAL_DELAY_MS));
  // No timer of the room's own, so destroying it cannot stop this chain: every
  // step checks it is still this round's deal.
  return stillDealing(room, round);
}

async function dealCards(room: BaccaratRoom) {
  room.phase = 'dealing';

  // Draw all initial cards (but don't reveal yet)
  const pCard1 = drawCard(room);
  const bCard1 = drawCard(room);
  const pCard2 = drawCard(room);
  const bCard2 = drawCard(room);
  room.playerHand = [pCard1, pCard2];
  room.bankerHand = [bCard1, bCard2];

  tables.broadcast(room);

  if (!(await revealCard(room, 'player', 0))) return;
  if (!(await revealCard(room, 'banker', 0))) return;
  if (!(await revealCard(room, 'player', 1))) return;
  if (!(await revealCard(room, 'banker', 1))) return;

  // A natural ends the deal: no third cards.
  if (!isNatural(room.playerHand) && !isNatural(room.bankerHand)) {
    room.phase = 'drawing';
    tables.broadcast(room);

    if (playerDrawsThird(room.playerHand)) {
      room.playerHand.push(drawCard(room));
      if (!(await revealCard(room, 'player', 2))) return;
    }
    if (bankerDrawsThird(room.bankerHand, room.playerHand[2] ?? null)) {
      room.bankerHand.push(drawCard(room));
      if (!(await revealCard(room, 'banker', 2))) return;
    }
  }

  void tables.inFlight.track(resolveRound(room));
}

/**
 * Finish a stored deal by the third-card rules, from the stored shoe. The
 * rules are a function of the cards on the table, so this draws exactly what
 * the old process's reveal chain would have drawn next, whichever step it had
 * reached: a hand that already holds its third card is left alone.
 */
function completeStoredDeal(room: BaccaratRoom) {
  if (isNatural(room.playerHand.slice(0, 2)) || isNatural(room.bankerHand.slice(0, 2))) return;
  if (room.playerHand.length === 2 && playerDrawsThird(room.playerHand)) {
    room.playerHand.push(drawCard(room));
  }
  if (room.bankerHand.length === 2 && bankerDrawsThird(room.bankerHand, room.playerHand[2] ?? null)) {
    room.bankerHand.push(drawCard(room));
  }
}

// ── Payouts ───────────────────────────────────────────────────────

async function resolveRound(room: BaccaratRoom) {
  if (!tables.isLive(room) || (room.phase !== 'dealing' && room.phase !== 'drawing')) return;
  // From here the settlement below owns every bet on the table (see `settling`).
  // `settling` on the way in happens only on a restored table that was saved
  // while this settlement was in flight: its history and statistics are
  // already counted.
  const counted = room.settling;
  room.settling = true;
  const result = determineResult(room.playerHand, room.bankerHand);
  const sideBets = calculateSideBets(room.playerHand, room.bankerHand, result);

  if (!counted) {
    room.history.push(result);
    if (room.history.length > MAX_HISTORY) room.history.shift();
  }

  const roundResult: RoundResultPayload = {
    result,
    playerHand: room.playerHand,
    bankerHand: room.bankerHand,
    playerValue: handValue(room.playerHand),
    bankerValue: handValue(room.bankerHand),
    isNatural: isNatural(room.playerHand) || isNatural(room.bankerHand),
    sideBets: {
      playerPair: sideBets.playerPair,
      bankerPair: sideBets.bankerPair,
      playerDragonBonus: sideBets.playerDragonBonus,
      bankerDragonBonus: sideBets.bankerDragonBonus,
    },
  };
  tables.emitToRoom(room, S2C.ROUND_RESULT, roundResult);

  const payouts: Payout[] = [];
  for (const p of room.players.values()) {
    if (seatStake(p) === 0) continue;

    let payout = 0;

    // Main bets. A tie pushes both (returned); otherwise the side that lost pays nothing.
    if (result === 'player') {
      payout += p.bets.player * (1 + PAYOUTS.player); // bet + winnings
    } else if (result === 'banker') {
      // No-commission: even money, except a banker win on 6 pays half.
      payout += p.bets.banker * (1 + PAYOUTS.banker * bankerWinMultiplier(room.bankerHand));
    } else {
      payout += p.bets.player + p.bets.banker;
    }

    // Tie bet
    if (result === 'tie') {
      payout += p.bets.tie * (1 + PAYOUTS.tie); // bet + 8x winnings
    }
    // Tie bet lost (no return) if not tie — already 0

    // Pair bets
    if (sideBets.playerPair) {
      payout += p.bets.playerPair * (1 + PAYOUTS.playerPair); // bet + 11x
    }
    if (sideBets.bankerPair) {
      payout += p.bets.bankerPair * (1 + PAYOUTS.bankerPair); // bet + 11x
    }

    // Dragon bonus bets
    if (sideBets.playerDragonBonus > 0) {
      payout += p.bets.playerDragon * (1 + sideBets.playerDragonBonus);
    }
    if (sideBets.bankerDragonBonus > 0) {
      payout += p.bets.bankerDragon * (1 + sideBets.bankerDragonBonus);
    }

    payout = Math.floor(payout);
    p.lastPayout = payout;

    if (!counted) {
      p.sessionStats.totalBet += p.totalBetThisRound;
      p.sessionStats.totalWon += payout;
      p.sessionStats.roundsPlayed++;
    }

    payouts.push({ seat: p, amount: payout });
  }

  await tables.settle(room, payouts);
}

// ── Player Action Handlers ─────────────────────────────────────────

function isBetType(type: unknown): type is BetType {
  return typeof type === 'string' && Object.hasOwn(emptyBets(), type);
}

async function onPlaceBet(socket: Socket, payload: unknown) {
  const at = tables.seatInBetting(socket, C2S.PLACE_BET);
  if (!at) return;
  const { room, seat: player } = at;

  const data = payload as { type?: unknown; amount?: unknown } | null | undefined;
  const betType = data?.type;
  const amount = typeof data?.amount === 'number' ? Math.floor(data.amount) : 0;

  if (!isBetType(betType)) {
    tables.emitError(socket, 'Invalid bet type.');
    return;
  }
  if (!(amount >= MIN_BET)) {
    tables.emitError(socket, `Bet must be at least ${MIN_BET}.`);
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
      player.bets[betType] += amount;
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
  if (seatStake(player) === 0) return;
  await tables.clearBets(socket, at, () => {
    for (const k of Object.keys(cleared) as BetType[]) player.bets[k] += cleared[k];
    player.totalBetThisRound = seatStake(player);
  });
}

// ── Public API ─────────────────────────────────────────────────────

export const initializeBaccarat = tables.initialize;
export const listPublicRooms = tables.listPublicRooms;
/** Hub shutdown: see `house-tables.ts`. */
export const refundBaccaratOnShutdown = tables.shutdown;
/** Boot, with durable tables on: see `house-tables.ts`. */
export const restoreBaccaratTables = tables.restore;

export function registerBaccaratHandlers(io: Server, socket: Socket): void {
  tables.register(io, socket);
  socket.on(C2S.PLACE_BET, (payload) => tables.inFlight.track(onPlaceBet(socket, payload)));
  socket.on(C2S.CLEAR_BETS, () => tables.inFlight.track(onClearBets(socket)));
}

export function handleBaccaratDisconnect(_io: Server, socket: Socket): void {
  tables.handleDisconnect(socket);
}
