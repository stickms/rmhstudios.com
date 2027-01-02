/**
 * Blackjack — Room-based multiplayer handler.
 *
 * Players create or join rooms. Each room runs its own table (`house-tables.ts`).
 * Standard blackjack rules: hit, stand, double down, split, insurance.
 * 3:2 blackjack payout. 6-deck shoe, dealer hits soft 17.
 */

import { randomUUID } from 'crypto';
import type { Server, Socket } from 'socket.io';
import { checkRateLimit } from '../../../server/socket-server/rate-limit';
import { C2S, S2C } from '../engine/blackjack/events';
import {
  type Card,
  createShoe,
  handValue,
  isBlackjack,
  isBusted,
} from '../engine/blackjack/logic';
import {
  BLACKJACK_STAKE_KEYS,
  BLACKJACK_TABLE_VERSION,
  parseStoredBlackjackTable,
  seatStake,
  unsavedTableClaims,
  type StoredBlackjackTable,
} from './blackjack-table-state';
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

// ── Types ──────────────────────────────────────────────────────────

type PlayerStatus =
  'waiting' | 'betting' | 'playing' | 'standing' | 'busted' | 'blackjack' | 'done';
type HandResult = 'win' | 'lose' | 'push' | 'blackjack' | null;
type TablePhase =
  | 'idle'
  | 'betting'
  | 'insurance'
  | 'dealing'
  | 'player_turns'
  | 'dealer_turn'
  | 'payout'
  | 'results';

/**
 * A single playable hand. Every dealt seat has at least one hand; splitting
 * appends more. Modelling all hands uniformly (rather than a special "main"
 * hand plus a `splitHands` array) is what lets a player act on every hand
 * without the table freezing, and makes re-splitting a hand trivial.
 */
interface Hand {
  cards: Card[];
  bet: number;
  status: PlayerStatus;
  result: HandResult;
  payout: number;
  // True once this hand has been produced by a split. A split hand can never
  // be a "natural" blackjack (a 21 on it pays even money, not 3:2).
  isSplit: boolean;
  // Split aces receive exactly one extra card and then auto-stand.
  fromSplitAces: boolean;
  doubled: boolean;
}

interface PlayerSeat extends HouseSeat {
  // Base bet placed during the betting phase. Used to size insurance and as
  // the per-hand stake for splits/doubles. Individual hands carry their own
  // (possibly doubled) bet in `hands`.
  bet: number;
  // Seat-level status. Before cards are dealt this is the lifecycle status
  // (waiting/betting); the per-hand status lives on each Hand.
  status: PlayerStatus;
  result: HandResult; // main-hand result, for wire compatibility
  payout: number; // total payout across all hands + insurance
  insuranceBet: number;
  insuranceDecision: 'pending' | 'taken' | 'declined';
  insuranceResult: 'won' | 'lost' | null;
  // All hands for this seat. hands[0] is the original hand; splits append.
  hands: Hand[];
  activeHandIndex: number; // index into `hands` of the hand currently in play
  sessionStats: {
    totalBet: number;
    totalWon: number;
    handsPlayed: number;
    handsWon: number;
    blackjacks: number;
  };
  // Per-seat in-flight lock: set while a debit (bet, insurance, split, double)
  // is awaiting the DB, so a double-click can't pass the state check twice and
  // debit twice.
  inFlight?: boolean;
}

function makeHand(cards: Card[], bet: number): Hand {
  return {
    cards,
    bet,
    status: 'waiting',
    result: null,
    payout: 0,
    isSplit: false,
    fromSplitAces: false,
    doubled: false,
  };
}

/** 10/J/Q/K all count as the same rank for splitting purposes. */
function splitRank(r: string): string {
  return ['10', 'J', 'Q', 'K'].includes(r) ? '10' : r;
}

interface BlackjackRoom extends HouseRoom<PlayerSeat> {
  phase: TablePhase;
  dealerHand: Card[];
  dealerHoleRevealed: boolean;
  shoe: Card[];
  currentTurnUserId: string | null;
  turnOrder: string[];
  turnIndex: number;
  turnDeadline: number | null;
}

// ── Constants ──────────────────────────────────────────────────────

const TURN_TIMEOUT_MS = casinoMs(30_000);
// Client card-flip timing (kept in sync with BlackjackTable.tsx). The server
// holds the round results until the dealer's cards have visually settled on
// every client, so nobody sees the outcome before the flip animation finishes.
const DEAL_STAGGER_MS = casinoMs(200);
const CARD_FLIP_MS = casinoMs(500);
const REVEAL_SETTLE_BUFFER_MS = casinoMs(250);
const INSURANCE_TIMEOUT_MS = casinoMs(10_000);
const MIN_BET = 1;
const RESHUFFLE_THRESHOLD = 75;
// Maximum number of hands a single seat can hold via splitting (the original
// hand plus up to three splits — the standard casino limit of four hands).
const MAX_HANDS = 4;

/**
 * Phases whose stakes are debited but not settled. `payout` is excluded: the
 * settlement transaction has already computed every seat's credit and is in
 * flight, so it owns those stakes. `results` is settled; `idle` holds none.
 */
const UNSETTLED_PHASES: ReadonlySet<TablePhase> = new Set<TablePhase>([
  'betting',
  'insurance',
  'dealing',
  'player_turns',
  'dealer_turn',
]);

// ── The table ──────────────────────────────────────────────────────

const tables = createHouseTables<PlayerSeat, BlackjackRoom, StoredBlackjackTable>({
  game: 'blackjack',
  label: 'Blackjack',
  prefix: 'bj',
  events: { C2S, S2C },
  maxPlayers: 6,
  bettingMs: casinoMs(15_000),
  resultsMs: casinoMs(5_000),

  newRoom: (shared) => ({
    ...shared,
    dealerHand: [],
    dealerHoleRevealed: false,
    shoe: createShoe(6),
    currentTurnUserId: null,
    turnOrder: [],
    turnIndex: 0,
    turnDeadline: null,
  }),
  newSeat: (shared) => ({
    ...shared,
    bet: 0,
    status: 'waiting',
    result: null,
    payout: 0,
    insuranceBet: 0,
    insuranceDecision: 'pending',
    insuranceResult: null,
    hands: [],
    activeHandIndex: 0,
    sessionStats: { totalBet: 0, totalWon: 0, handsPlayed: 0, handsWon: 0, blackjacks: 0 },
  }),
  tableState: serializeTableState,

  clearRound(room) {
    room.dealerHand = [];
    room.dealerHoleRevealed = false;
    room.currentTurnUserId = null;
    room.turnOrder = [];
    room.turnIndex = 0;
    for (const p of room.players.values()) {
      p.hands = [];
      p.activeHandIndex = 0;
      p.bet = 0;
      p.status = 'waiting';
      p.result = null;
      p.payout = 0;
      p.insuranceBet = 0;
      p.insuranceDecision = 'pending';
      p.insuranceResult = null;
    }
  },
  playRound: dealInitialCards,
  stakeOn: seatStake,
  emptySeat(seat) {
    seat.bet = 0;
    seat.insuranceBet = 0;
    for (const h of seat.hands) h.bet = 0;
    if (seat.hands.length === 0) seat.status = 'waiting';
  },
  unsettled: (room) => UNSETTLED_PHASES.has(room.phase),
  describeStake: (seat) => `hands=${seat.hands.length} insurance=${seat.insuranceBet}`,

  beforeLeave: (room, seat) => forfeitPlayerTurn(room, seat.userId),
  afterLeave(room, seat) {
    // Don't let a departing player stall the betting or insurance phase.
    if (seat.insuranceDecision === 'pending') seat.insuranceDecision = 'declined';
    checkAllBetsPlaced(room);
    checkAllInsuranceDecided(room);
  },

  keys: BLACKJACK_STAKE_KEYS,
  store: serializeRoom,
  parse: parseStoredBlackjackTable,
  fromStored: (s) => ({
    ...liveRoomFields(s),
    phase: s.phase,
    dealerHand: s.dealerHand,
    dealerHoleRevealed: s.dealerHoleRevealed,
    shoe: s.shoe,
    currentTurnUserId: s.currentTurnUserId,
    turnOrder: s.turnOrder,
    turnIndex: s.turnIndex,
    turnDeadline: null,
  }),
  claimsFor: unsavedTableClaims,
  resumeRound(room) {
    switch (room.phase) {
      case 'insurance':
        armInsuranceTimer(room);
        return true;
      case 'player_turns':
        if (room.currentTurnUserId) armTurnTimer(room, room.currentTurnUserId);
        else advanceToNextPlayer(room);
        return true;
      case 'payout':
      case 'dealer_turn':
        // The dealer's hand is complete (it is drawn in one synchronous step);
        // only the payout was pending. A table saved in `payout` had its
        // settlement in flight. Run it again: it is computed from the cards,
        // and its credits are keyed per stake.
        room.phase = 'dealer_turn';
        schedulePayout(room, RESTORE_SETTLE_DELAY_MS);
        return true;
      default:
        return false;
    }
  },
});

function drawCard(room: BlackjackRoom): Card {
  if (room.shoe.length < RESHUFFLE_THRESHOLD) {
    room.shoe = createShoe(6);
  }
  return room.shoe.pop()!;
}

// ── Table State Serialization ──────────────────────────────────────

function serializeTableState(room: BlackjackRoom) {
  const players = Array.from(room.players.values()).map((p) => {
    // The wire format keeps the original "main hand + splitHands" shape the
    // client renders. hands[0] is the main hand; the rest are split hands.
    // activeSplitIndex stays -1 while the main hand is active, 0+ for splits.
    const main = p.hands[0];
    const splits = p.hands.slice(1);
    return {
      userId: p.userId,
      userName: p.userName,
      avatarUrl: p.avatarUrl,
      seatIndex: p.seatIndex,
      hand: main ? main.cards : [],
      bet: main ? main.bet : p.bet,
      status: main ? main.status : p.status,
      handValue: main && main.cards.length > 0 ? handValue(main.cards).value : null,
      result: main ? main.result : p.result,
      payout: p.payout,
      insuranceBet: p.insuranceBet,
      insuranceResult: p.insuranceResult,
      sessionStats: p.sessionStats,
      hasSplit: p.hands.length > 1,
      activeSplitIndex: p.activeHandIndex - 1,
      splitHands: splits.map((sh) => ({
        hand: sh.cards,
        bet: sh.bet,
        status: sh.status,
        handValue: sh.cards.length > 0 ? handValue(sh.cards).value : null,
        result: sh.result,
        payout: sh.payout,
      })),
    };
  });

  let dealerHand = room.dealerHand;
  let dealerValue: number | null = null;
  if (!room.dealerHoleRevealed && dealerHand.length >= 2) {
    dealerHand = [dealerHand[0], { suit: 'S', rank: '2' } as Card];
    dealerValue = null;
  } else if (dealerHand.length > 0) {
    dealerValue = handValue(dealerHand).value;
  }

  return {
    tableId: room.roomId,
    phase: room.phase,
    roundNumber: room.roundNumber,
    players,
    dealerHand,
    dealerValue,
    currentTurnUserId: room.currentTurnUserId,
    bettingCountdown: secondsLeft(room.bettingDeadline),
    turnTimeout: room.currentTurnUserId ? secondsLeft(room.turnDeadline) : null,
  };
}

/** A live room as it is stored: no timers, deadlines, socket ids or in-flight locks. */
function serializeRoom(room: BlackjackRoom): StoredBlackjackTable {
  return {
    v: BLACKJACK_TABLE_VERSION,
    ...storedRoomFields(room),
    // `dealing` is never observable between two turns of the event loop.
    phase: room.phase as StoredBlackjackTable['phase'],
    players: Array.from(room.players.values(), (p) => ({
      ...storedSeatFields(p),
      bet: p.bet,
      status: p.status,
      result: p.result,
      payout: p.payout,
      insuranceBet: p.insuranceBet,
      insuranceDecision: p.insuranceDecision,
      insuranceResult: p.insuranceResult,
      hands: p.hands.map((h) => ({ ...h, cards: h.cards.map((c) => ({ ...c })) })),
      activeHandIndex: p.activeHandIndex,
      sessionStats: { ...p.sessionStats },
    })),
    dealerHand: room.dealerHand.map((c) => ({ ...c })),
    dealerHoleRevealed: room.dealerHoleRevealed,
    shoe: room.shoe.map((c) => ({ ...c })),
    currentTurnUserId: room.currentTurnUserId,
    turnOrder: [...room.turnOrder],
    turnIndex: room.turnIndex,
  };
}

// ── The deal ───────────────────────────────────────────────────────

function checkAllBetsPlaced(room: BlackjackRoom) {
  // All players bet: end early.
  if ([...room.players.values()].every((p) => p.status === 'betting')) tables.closeBetting(room);
}

function dealInitialCards(room: BlackjackRoom) {
  room.phase = 'dealing';

  const bettors = [...room.players.values()].filter((p) => p.bet > 0);

  for (const p of bettors) {
    const hand = makeHand([drawCard(room), drawCard(room)], p.bet);
    if (isBlackjack(hand.cards)) {
      hand.status = 'blackjack';
      p.status = 'blackjack';
    }
    p.hands = [hand];
    p.activeHandIndex = 0;
  }

  room.dealerHand = [drawCard(room), drawCard(room)];

  room.turnOrder = bettors
    .sort((a, b) => a.seatIndex - b.seatIndex)
    .filter((p) => p.status !== 'blackjack')
    .map((p) => p.userId);

  room.turnIndex = 0;

  tables.broadcast(room);

  // Dealer up card is Ace → offer insurance
  const dealerUpCard = room.dealerHand[0];
  if (dealerUpCard.rank === 'A') {
    offerInsurance(room, bettors);
    return;
  }

  // Dealer BJ with 10-value up card
  if (isBlackjack(room.dealerHand)) {
    room.dealerHoleRevealed = true;
    room.phase = 'dealer_turn';
    tables.broadcast(room);
    schedulePayout(room, 1500);
    return;
  }

  proceedAfterInsurance(room);
}

// ── Insurance ──────────────────────────────────────────────────────

function offerInsurance(room: BlackjackRoom, bettors: PlayerSeat[]) {
  room.phase = 'insurance';

  const eligible = bettors.filter((p) => p.status !== 'blackjack');
  if (eligible.length === 0) {
    proceedAfterInsurance(room);
    return;
  }

  for (const p of eligible) {
    p.insuranceDecision = 'pending';
  }
  for (const p of bettors) {
    if (p.status === 'blackjack') {
      p.insuranceDecision = 'declined';
    }
  }

  tables.emitToRoom(room, S2C.INSURANCE_OFFER, {
    timeoutSeconds: Math.ceil(INSURANCE_TIMEOUT_MS / 1000),
  });

  tables.broadcast(room);
  armInsuranceTimer(room);
}

function armInsuranceTimer(room: BlackjackRoom) {
  room.timers.start('insurance', INSURANCE_TIMEOUT_MS, () => {
    if (room.phase !== 'insurance') return;
    for (const p of room.players.values()) {
      if (p.insuranceDecision === 'pending') {
        p.insuranceDecision = 'declined';
      }
    }
    resolveInsurance(room);
  });
}

function checkAllInsuranceDecided(room: BlackjackRoom) {
  if (room.phase !== 'insurance') return;

  for (const p of room.players.values()) {
    if (p.bet > 0 && p.insuranceDecision === 'pending') return;
  }

  room.timers.stop('insurance');
  resolveInsurance(room);
}

function resolveInsurance(room: BlackjackRoom) {
  const dealerHasBJ = isBlackjack(room.dealerHand);

  for (const p of room.players.values()) {
    if (p.insuranceBet > 0) {
      p.insuranceResult = dealerHasBJ ? 'won' : 'lost';
    }
  }

  tables.emitToRoom(room, S2C.INSURANCE_RESOLVED, {
    dealerHasBlackjack: dealerHasBJ,
  });

  tables.broadcast(room);

  if (dealerHasBJ) {
    room.dealerHoleRevealed = true;
    room.phase = 'dealer_turn';
    tables.broadcast(room);
    schedulePayout(room, 1500);
    return;
  }

  proceedAfterInsurance(room);
}

function proceedAfterInsurance(room: BlackjackRoom) {
  if (room.turnOrder.length === 0) {
    room.phase = 'dealer_turn';
    dealerTurn(room);
    return;
  }

  room.phase = 'player_turns';
  advanceToNextPlayer(room);
}

// ── Player Turns ──────────────────────────────────────────────────

/**
 * (Re)start the turn clock for the player whose turn it currently is. Called
 * when a turn begins and again whenever that player takes an action that keeps
 * the turn (hit, split, advancing between split hands) — re-emitting TURN resets
 * every client's countdown, so acting effectively "extends" the timer.
 *
 * When the clock runs out the player is auto-stood; if they're somehow no longer
 * in a playable state (left, busted out-of-band, etc.) the turn is force-advanced
 * so the table can never freeze.
 */
function armTurnTimer(room: BlackjackRoom, userId: string) {
  room.turnDeadline = Date.now() + TURN_TIMEOUT_MS;

  tables.emitToRoom(room, S2C.TURN, {
    userId,
    timeoutSeconds: Math.ceil(TURN_TIMEOUT_MS / 1000),
  });

  room.timers.start('turn', TURN_TIMEOUT_MS, () => {
    if (room.currentTurnUserId !== userId) return;
    const player = room.players.get(userId);
    const hand = player?.hands[player.activeHandIndex];
    if (player && hand && hand.status === 'playing') {
      // Auto-stand just the hand whose clock expired, then advance.
      standActiveHand(room, player);
    } else {
      room.turnIndex++;
      advanceToNextPlayer(room);
    }
  });
}

function advanceToNextPlayer(room: BlackjackRoom) {
  while (room.turnIndex < room.turnOrder.length) {
    const userId = room.turnOrder[room.turnIndex];
    const player = room.players.get(userId);

    if (player && player.hands.length > 0) {
      room.currentTurnUserId = userId;
      activateHand(room, player, 0);
      return;
    }

    room.turnIndex++;
  }

  room.currentTurnUserId = null;
  room.turnDeadline = null;
  room.timers.stop('turn');
  room.phase = 'dealer_turn';
  dealerTurn(room);
}

/**
 * Make `index` the player's active hand and begin (or auto-resolve) it.
 *
 * A freshly-split hand arrives with a single card, so it is dealt its second
 * card here. Split aces take exactly one card and auto-stand; any hand that
 * reaches 21 has nothing left to decide and also auto-stands. Otherwise the
 * hand becomes playable and the turn clock is armed.
 */
function activateHand(room: BlackjackRoom, player: PlayerSeat, index: number) {
  player.activeHandIndex = index;
  const hand = player.hands[index];
  if (!hand) {
    advanceHandOrPlayer(room, player);
    return;
  }

  if (hand.cards.length < 2) {
    hand.cards.push(drawCard(room));
  }

  hand.status = 'playing';

  if (hand.fromSplitAces) {
    hand.status = isBusted(hand.cards) ? 'busted' : 'standing';
    tables.broadcast(room);
    advanceHandOrPlayer(room, player);
    return;
  }

  if (handValue(hand.cards).value === 21) {
    hand.status = 'standing';
    tables.broadcast(room);
    advanceHandOrPlayer(room, player);
    return;
  }

  room.currentTurnUserId = player.userId;
  armTurnTimer(room, player.userId);
  tables.broadcast(room);
}

/**
 * Advance play to the player's next unplayed hand, or — when every hand is
 * resolved — to the next player. This is the single path out of any hand, so
 * the table can never stall on a player who still has hands to play.
 */
function advanceHandOrPlayer(room: BlackjackRoom, player: PlayerSeat) {
  for (let i = player.activeHandIndex + 1; i < player.hands.length; i++) {
    if (player.hands[i].status === 'waiting') {
      activateHand(room, player, i);
      return;
    }
  }

  finalizeSeatStatus(player);
  room.turnIndex++;
  advanceToNextPlayer(room);
}

/** Stand the player's currently-active hand and move on. */
function standActiveHand(room: BlackjackRoom, player: PlayerSeat) {
  const hand = player.hands[player.activeHandIndex];
  if (hand && hand.status === 'playing') hand.status = 'standing';
  advanceHandOrPlayer(room, player);
}

/** Seat-level status shown once a player has finished all of their hands. */
function finalizeSeatStatus(player: PlayerSeat) {
  player.status = player.hands.every((h) => h.status === 'busted') ? 'busted' : 'standing';
}

/**
 * Forfeit every remaining hand for a player who left/disconnected on their
 * turn, then advance to the next player.
 */
function forfeitPlayerTurn(room: BlackjackRoom, userId: string) {
  if (room.phase !== 'player_turns') return;
  if (room.currentTurnUserId !== userId) return;
  const player = room.players.get(userId);
  if (!player) return;

  for (const h of player.hands) {
    if (h.status === 'playing' || h.status === 'waiting') h.status = 'standing';
  }
  finalizeSeatStatus(player);
  room.turnIndex++;
  advanceToNextPlayer(room);
}

function dealerTurn(room: BlackjackRoom) {
  room.dealerHoleRevealed = true;

  // Dealer hits soft 17, stands on hard 17+
  let hv = handValue(room.dealerHand);
  while (hv.value < 17 || (hv.value === 17 && hv.soft)) {
    room.dealerHand.push(drawCard(room));
    hv = handValue(room.dealerHand);
  }

  tables.emitToRoom(room, S2C.DEALER_REVEAL, {
    dealerHand: room.dealerHand,
    dealerValue: handValue(room.dealerHand).value,
  });

  tables.broadcast(room);

  // Wait for the dealer's cards to finish flipping on every client before
  // revealing the result — the delay scales with how many cards the dealer drew.
  const revealSettleMs =
    Math.max(0, room.dealerHand.length - 1) * DEAL_STAGGER_MS +
    CARD_FLIP_MS +
    REVEAL_SETTLE_BUFFER_MS;
  schedulePayout(room, revealSettleMs);
}

// ── Payouts ───────────────────────────────────────────────────────

function schedulePayout(room: BlackjackRoom, delayMs: number) {
  room.timers.start('payout', delayMs, () => void tables.inFlight.track(resolvePayouts(room)));
}

async function resolvePayouts(room: BlackjackRoom) {
  if (room.phase !== 'dealer_turn' || !tables.isLive(room)) return;
  room.phase = 'payout';

  const dealerVal = handValue(room.dealerHand).value;
  const dealerBJ = isBlackjack(room.dealerHand);

  const payouts: Payout[] = [];
  const insurancePayouts = new Map<string, number>();

  // A split hand can never be a natural blackjack, so its 21 pays even money.
  function resolveHand(
    hand: Card[],
    bet: number,
    isSplit: boolean,
  ): { result: HandResult; payout: number } {
    const playerVal = handValue(hand).value;
    const playerBusted = playerVal > 21;
    const playerBJ = !isSplit && isBlackjack(hand);

    if (playerBusted) return { result: 'lose', payout: 0 };
    if (playerBJ && dealerBJ) return { result: 'push', payout: bet };
    if (playerBJ) return { result: 'blackjack', payout: Math.floor(bet * 2.5) };
    if (dealerBJ) return { result: 'lose', payout: 0 };
    if (dealerVal > 21) return { result: 'win', payout: bet * 2 };
    if (playerVal > dealerVal) return { result: 'win', payout: bet * 2 };
    if (playerVal === dealerVal) return { result: 'push', payout: bet };
    return { result: 'lose', payout: 0 };
  }

  for (const p of room.players.values()) {
    if (p.bet === 0 || p.status === 'waiting' || p.hands.length === 0) continue;

    let totalPayout = 0;
    let totalBet = 0;

    // Resolve every hand (the first is the wire "main" hand).
    for (const h of p.hands) {
      const r = resolveHand(h.cards, h.bet, h.isSplit);
      h.result = r.result;
      h.payout = r.payout;
      totalPayout += r.payout;
      totalBet += h.bet;
    }
    const mainResult = { result: p.hands[0].result, payout: p.hands[0].payout };
    p.result = mainResult.result;

    // Insurance payout: 2:1
    let insurancePayout = 0;
    if (p.insuranceBet > 0 && p.insuranceResult === 'won') {
      insurancePayout = p.insuranceBet * 3;
    }

    p.payout = totalPayout + insurancePayout;
    // `done` on the way in happens only on a restored table that was saved
    // while this settlement was in flight: its stats are already counted.
    const counted = p.status === 'done';
    p.status = 'done';

    // Update session stats
    if (!counted) {
      const totalBetForHand = totalBet + p.insuranceBet;
      p.sessionStats.totalBet += totalBetForHand;
      p.sessionStats.totalWon += totalPayout + insurancePayout;
      p.sessionStats.handsPlayed++;
      if (mainResult.result === 'win' || mainResult.result === 'blackjack') p.sessionStats.handsWon++;
      if (mainResult.result === 'blackjack') p.sessionStats.blackjacks++;
    }

    payouts.push({ seat: p, amount: p.payout });
    insurancePayouts.set(p.userId, insurancePayout);
  }

  await tables.settle(room, payouts, (balances) => {
    const results = Array.from(insurancePayouts, ([userId, insurancePayout]) => {
      const seat = room.players.get(userId);
      return {
        userId,
        result: seat?.result ?? null,
        payout: seat?.payout ?? 0,
        insurancePayout,
        newBalance: balances.get(userId) ?? 0,
      };
    });
    tables.emitToRoom(room, S2C.ROUND_RESULTS, { results, dealerValue: dealerVal });
  });
}

// ── Player Action Handlers ─────────────────────────────────────────

type At = NonNullable<ReturnType<typeof tables.seatOf>>;

/** `tables.stake`, one debit at a time per seat: a double-click cannot debit twice. */
async function stakeOnce(
  socket: Socket,
  at: At,
  amount: number,
  bet: Parameters<typeof tables.stake>[3],
) {
  const { seat } = at;
  seat.inFlight = true;
  const unlock = () => {
    seat.inFlight = false;
  };
  await tables.stake(socket, at, amount, { ...bet, debited: unlock }).finally(unlock);
}

async function onPlaceBet(socket: Socket, payload: unknown) {
  const at = tables.seatInBetting(socket, C2S.PLACE_BET);
  if (!at) return;
  const { room, seat: player } = at;

  if (player.status === 'betting' || player.inFlight) {
    tables.emitError(socket, 'You already placed a bet.');
    return;
  }

  const asked = (payload as { amount?: unknown } | null | undefined)?.amount;
  const amount = typeof asked === 'number' ? Math.floor(asked) : 0;
  if (!(amount >= MIN_BET)) {
    tables.emitError(socket, `Bet must be at least ${MIN_BET}.`);
    return;
  }

  await stakeOnce(socket, at, amount, {
    note: 'bet',
    refundNote: 'bet refund (betting closed)',
    action: 'bet',
    closed: 'Betting closed — your bet was refunded.',
    short: 'Not enough coins.',
    failed: 'Failed to place bet.',
    open: () => room.phase === 'betting',
    land() {
      player.bet = amount;
      player.status = 'betting';
      player.stakeId = randomUUID();
      tables.broadcast(room);
      checkAllBetsPlaced(room);
    },
  });
}

async function onTakeInsurance(socket: Socket) {
  const at = tables.seatOf(socket);
  if (!at || at.room.phase !== 'insurance') return;
  const { room, seat: player } = at;
  if (player.insuranceDecision !== 'pending' || player.inFlight) return;

  const amount = Math.floor(player.bet / 2);
  await stakeOnce(socket, at, amount, {
    note: 'insurance',
    refundNote: 'insurance refund (window closed)',
    action: 'insurance',
    short: 'Not enough coins for insurance.',
    onShort() {
      player.insuranceDecision = 'declined';
      checkAllInsuranceDecided(room);
    },
    open: () => room.phase === 'insurance' && player.insuranceDecision === 'pending',
    land() {
      player.insuranceBet = amount;
      player.insuranceDecision = 'taken';
      tables.broadcast(room);
      checkAllInsuranceDecided(room);
    },
  });
}

function onDeclineInsurance(socket: Socket) {
  const at = tables.seatOf(socket);
  if (!at || at.room.phase !== 'insurance' || at.seat.insuranceDecision !== 'pending') return;
  at.seat.insuranceDecision = 'declined';
  tables.broadcast(at.room);
  checkAllInsuranceDecided(at.room);
}

/** The hand this player can act on now, if it is their turn. */
function handInPlay({ userId, room, seat }: At): Hand | null {
  if (room.phase !== 'player_turns' || room.currentTurnUserId !== userId) return null;
  const hand = seat.hands[seat.activeHandIndex];
  return hand?.status === 'playing' ? hand : null;
}

/** Stand a hand that has nothing left to decide, and move on. `false` while it can still be played. */
function standIfDone(room: BlackjackRoom, player: PlayerSeat, hand: Hand): boolean {
  if (isBusted(hand.cards)) hand.status = 'busted';
  else if (handValue(hand.cards).value === 21) hand.status = 'standing';
  else return false;
  tables.broadcast(room);
  advanceHandOrPlayer(room, player);
  return true;
}

function onHit(at: At, hand: Hand) {
  const { room, seat, userId } = at;
  hand.cards.push(drawCard(room));
  if (standIfDone(room, seat, hand)) return;
  // Turn continues with the same hand — give it a fresh clock.
  armTurnTimer(room, userId);
  tables.broadcast(room);
}

async function onSplit(at: At, hand: Hand, socket: Socket) {
  const { room, seat: player, userId } = at;

  // Can only split a fresh two-card hand of matching rank.
  if (hand.cards.length !== 2) {
    tables.emitError(socket, 'Can only split with 2 cards.');
    return;
  }
  if (splitRank(hand.cards[0].rank) !== splitRank(hand.cards[1].rank)) {
    tables.emitError(socket, 'Can only split matching cards.');
    return;
  }
  if (player.hands.length >= MAX_HANDS) {
    tables.emitError(socket, `Maximum of ${MAX_HANDS} hands reached.`);
    return;
  }
  if (player.inFlight) return;

  const splitBet = hand.bet;
  await stakeOnce(socket, at, splitBet, {
    note: 'split',
    refundNote: 'split refund (turn over)',
    action: 'split',
    short: 'Not enough coins to split.',
    failed: 'Failed to split.',
    // The turn may have timed out (auto-stand) while the debit awaited.
    open: () => handInPlay(at) === hand,
    land() {
      const isAces = hand.cards[0].rank === 'A';

      // Move the second card into a brand-new hand inserted right after this one.
      const movedCard = hand.cards.pop()!;
      hand.isSplit = true;
      hand.fromSplitAces = isAces;

      const newHand = makeHand([movedCard], splitBet);
      newHand.isSplit = true;
      newHand.fromSplitAces = isAces;
      player.hands.splice(player.activeHandIndex + 1, 0, newHand);

      // Deal the current hand its replacement second card.
      hand.cards.push(drawCard(room));

      if (isAces) {
        // Split aces take one card only — auto-stand and let play move on (the
        // sibling ace hand is handled the same way when it is activated).
        hand.status = 'standing';
        tables.broadcast(room);
        advanceHandOrPlayer(room, player);
        return;
      }
      if (standIfDone(room, player, hand)) return;

      // Player keeps playing this hand — refresh the clock for the extra work.
      armTurnTimer(room, userId);
      tables.broadcast(room);
    },
  });
}

async function onDoubleDown(at: At, hand: Hand, socket: Socket) {
  const { room, seat: player } = at;

  if (hand.cards.length !== 2) {
    tables.emitError(socket, 'Can only double down on a two-card hand.');
    return;
  }
  if (hand.fromSplitAces) {
    tables.emitError(socket, 'Cannot double a split ace.');
    return;
  }
  if (player.inFlight) return;

  await stakeOnce(socket, at, hand.bet, {
    note: 'double down',
    refundNote: 'double refund (turn over)',
    action: 'double',
    short: 'Not enough coins to double down.',
    failed: 'Failed to double down.',
    open: () => handInPlay(at) === hand,
    land() {
      hand.bet *= 2;
      hand.doubled = true;
      hand.cards.push(drawCard(room));
      hand.status = isBusted(hand.cards) ? 'busted' : 'standing';
      tables.broadcast(room);
      advanceHandOrPlayer(room, player);
    },
  });
}

// ── Public API ─────────────────────────────────────────────────────

export const initializeBlackjackPublicTable = tables.initialize;
export const listPublicRooms = tables.listPublicRooms;
/** Hub shutdown: see `house-tables.ts`. */
export const refundBlackjackOnShutdown = tables.shutdown;
/** Boot, with durable tables on: see `house-tables.ts`. */
export const restoreBlackjackTables = tables.restore;

export function registerBlackjackHandlers(io: Server, socket: Socket): void {
  tables.register(io, socket);

  socket.on(C2S.PLACE_BET, (payload) => tables.inFlight.track(onPlaceBet(socket, payload)));
  socket.on(C2S.TAKE_INSURANCE, () => tables.inFlight.track(onTakeInsurance(socket)));
  socket.on(C2S.DECLINE_INSURANCE, () => onDeclineInsurance(socket));

  /** A move on the hand in play. Anyone else's, or one sent too fast, is ignored. */
  const onMove = (event: string, move: (at: At, hand: Hand) => void) => {
    socket.on(event, () => {
      const at = tables.seatOf(socket);
      if (!at || !checkRateLimit(socket.id, event)) return;
      const hand = handInPlay(at);
      if (hand) move(at, hand);
    });
  };
  onMove(C2S.HIT, onHit);
  onMove(C2S.STAND, ({ room, seat }) => standActiveHand(room, seat));
  onMove(C2S.DOUBLE_DOWN, (at, hand) => void tables.inFlight.track(onDoubleDown(at, hand, socket)));
  onMove(C2S.SPLIT, (at, hand) => void tables.inFlight.track(onSplit(at, hand, socket)));
}

export function handleBlackjackDisconnect(_io: Server, socket: Socket): void {
  tables.handleDisconnect(socket);
}
