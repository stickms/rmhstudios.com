/**
 * Casino: the tables of one game played against the house (blackjack, baccarat, roulette), on `table-rooms.ts`.
 *
 * What these games share is every way coins move: the stake that leaves a wallet, its refund, the round's payout, what
 * shutdown gives back, and the durable tables that save a round instead (`CASINO_DURABLE_TABLES=1`). Each also runs
 * the same loop: betting opens, closes, the game plays its round, pays, shows the results and opens betting again. A
 * game supplies the round itself and what its seats hold.
 *
 * The rule throughout: a debited stake is on a seat, or it is refunded. Every await is followed by a check that the
 * table is still where it was.
 */

import type { Server, Socket } from 'socket.io';
import { creditCoinsOn, debitCoinsOn, getBalanceOn, getBalancesOn } from '../../../lib/economy/ledger-core';
import { getDb } from '../../../server/socket-server/db-client';
import { logger } from '../../../server/socket-server/logger';
import { checkRateLimit } from '../../../server/socket-server/rate-limit';
import {
  CASINO_SHUTDOWN_DEADLINE_MS,
  settleShutdownClaims,
  type CasinoGame,
  type ShutdownRefundSummary,
  type StakeClaim,
} from './casino-shutdown';
import { casinoMs } from './clock';
import { saveTablesOrRefund } from './durable-shutdown';
import type { StakeFate, StakeKeys } from './stake-keys';
import { readStakeFates } from './stake-ledger';
import { TablePersistence } from './table-persistence';
import { createTableRooms, RoomTimers, type RoomEvents, type TableRoom, type TableSeat } from './table-rooms';
import type { CasinoTableStore } from './table-store';

/** How long a table waits before it opens betting again after a window in which nobody bet. */
const RESTART_MS = 2000;

/**
 * Restored tables (durable tables only). The betting window reopens at its full length. A round that was only waiting
 * to pay does so after this delay instead of the game's own, so a reconnecting player sees it land.
 */
export const RESTORE_SETTLE_DELAY_MS = casinoMs(10_000);
/** How long a restored seat is held for its player before the seat is treated as a disconnect. */
const RESTORE_RECONNECT_MS = casinoMs(30_000);

export interface HouseSeat extends TableSeat {
  /**
   * Set when a player leaves mid-round with money at stake. The seat is kept until the payout has settled, then pruned.
   */
  pendingRemoval?: boolean;
  /**
   * Names this seat's stake for the round: minted by its first bet, dropped when the bets are cleared or the next
   * betting phase opens. Durable tables key the payout and any return of the stake by it (`stake-ledger.ts`).
   */
  stakeId: string | null;
}

export interface HouseRoom<Seat extends HouseSeat> extends TableRoom<Seat> {
  /** `idle`, `betting` and `results` mean the same in every game. The phases between them are the game's round. */
  phase: string;
  roundNumber: number;
  bettingDeadline: number | null;
}

/** The fields every stored table has (`<game>-table-state.ts` has the whole schema). */
interface StoredTable {
  roomId: string;
  name: string;
  ownerId: string;
  ownerName: string;
  maxPlayers: number;
  privacy: 'public' | 'unlisted';
  joinCode: string;
  phase: string;
  roundNumber: number;
  players: (Omit<HouseSeat, 'socketId' | 'pendingRemoval'> & { pendingRemoval: boolean })[];
}

/** One seat's share of a settled round. */
export interface Payout {
  seat: HouseSeat;
  amount: number;
}

export interface HouseTablesSpec<Seat extends HouseSeat, Room extends HouseRoom<Seat>, Stored extends StoredTable> {
  game: CasinoGame;
  /** As it starts a ledger note: "Roulette payout". */
  label: string;
  prefix: string;
  events: RoomEvents & { C2S: { PLACE_BET: string }; S2C: { BETTING_PHASE: string } };
  maxPlayers: number;
  bettingMs: number;
  resultsMs: number;

  newRoom(shared: HouseRoom<Seat> & { phase: 'idle' }): Room;
  newSeat(shared: HouseSeat): Seat;
  tableState(room: Room): unknown;

  /** Betting opens: clear the last round off the table and every seat. */
  clearRound(room: Room): void;
  /** Betting has closed with at least one stake on the table: play the round, which ends in `settle`. */
  playRound(room: Room): void;
  /** What a seat has debited for this round and not been paid for. */
  stakeOn(seat: Seat | Stored['players'][number]): number;
  /** Take the stake off a seat. */
  emptySeat(seat: Seat | Stored['players'][number]): void;
  /** Stakes on this table are debited, and no settlement owns them yet. */
  unsettled(room: Room): boolean;
  /** What a seat's stake is made of, for the line a person reconciles a refund from. */
  describeStake?(seat: Seat): string;

  /** The player is going, or their socket is: the game must not wait for them. */
  beforeLeave?(room: Room, seat: Seat): void;
  /** The seat was given up, or is kept only for its payout: whatever waited for every player may now be complete. */
  afterLeave?(room: Room, seat: Seat): void;

  keys: StakeKeys;
  store(room: Room): Stored;
  parse(data: unknown): Stored | null;
  fromStored(table: Stored): Room;
  claimsFor(table: Stored): StakeClaim[];
  /** Pick a restored round up where it was. `false` when its phase has nothing at stake. */
  resumeRound(room: Room): boolean;
}

export interface RestoreSummary {
  restored: number;
  /** Entries that were not valid tables. Left in the store for a person to read. */
  unreadable: number;
  /** Stakes found already refunded by the previous process, and taken off their seats. */
  returnedStakes: number;
  /** Tables whose stored round the ledger shows was already paid: not paid or played again. */
  settledRounds: number;
}

/** A live room's shared fields as they are stored: no timers, deadlines or socket ids. */
export function storedRoomFields<Seat extends HouseSeat>(room: HouseRoom<Seat>) {
  const { roomId, name, ownerId, ownerName, maxPlayers, privacy, joinCode, roundNumber } = room;
  return { roomId, name, ownerId, ownerName, maxPlayers, privacy, joinCode, roundNumber, savedAt: Date.now() };
}

export function storedSeatFields(seat: HouseSeat) {
  const { seatIndex, userId, userName, avatarUrl, stakeId } = seat;
  return { seatIndex, userId, userName, avatarUrl, stakeId, pendingRemoval: seat.pendingRemoval === true };
}

/** A stored table's shared fields as a live room's: every seat disconnected, no timer armed. */
export function liveRoomFields<Seat extends StoredTable['players'][number]>(
  table: Omit<StoredTable, 'players'> & { players: Seat[] },
) {
  const { roomId, name, ownerId, ownerName, maxPlayers, privacy, joinCode, roundNumber } = table;
  const players = new Map(
    table.players.map(({ pendingRemoval, ...seat }) => [
      seat.userId,
      { ...seat, socketId: '', ...(pendingRemoval ? { pendingRemoval } : {}) },
    ]),
  );
  return {
    ...{ roomId, name, ownerId, ownerName, maxPlayers, privacy, joinCode, roundNumber, players },
    timers: new RoomTimers(),
    bettingDeadline: null,
  };
}

/** Seconds left on a deadline, as clients count them down. */
export function secondsLeft(deadline: number | null): number | null {
  return deadline ? Math.max(0, Math.ceil((deadline - Date.now()) / 1000)) : null;
}

/** A hand is in progress or showing its results: stakes are committed to the round. */
function roundInProgress(room: { phase: string }): boolean {
  return room.phase !== 'idle' && room.phase !== 'betting';
}

export function createHouseTables<
  Seat extends HouseSeat,
  Room extends HouseRoom<Seat>,
  Stored extends StoredTable,
>(spec: HouseTablesSpec<Seat, Room, Stored>) {
  const { game, label, prefix, keys } = spec;
  const { C2S, S2C } = spec.events;
  const tables = createTableRooms<Seat, Room>({
    prefix,
    events: spec.events,
    maxPlayers: spec.maxPlayers,
    noun: 'Room',
    inProgress: roundInProgress,
    tableState: (room) => spec.tableState(room),
    onDestroyed: (roomId) => durable?.remove(roomId),
  });
  const { rooms, userToRoom, socketToUserId, inFlight, isLive, seatOf, socketOf, emitToRoom, emitError } = tables;

  // Set once by restore() when CASINO_DURABLE_TABLES is on; null otherwise, and
  // then every `durable?.` below does nothing.
  let durable: TablePersistence | null = null;

  function broadcast(room: Room): void {
    // Every change a client can see goes out through here, so this is the save seam.
    durable?.markDirty(room.roomId);
    emitToRoom(room, S2C.TABLE_STATE, spec.tableState(room));
  }

  // ── Coins ────────────────────────────────────────────────────────

  function entry(room: Room, note: string, idempotencyKey?: string) {
    return {
      type: 'WAGER' as const,
      entityType: game,
      entityId: room.roomId,
      note: `${label} ${note}`,
      ...(idempotencyKey ? { idempotencyKey } : {}),
    };
  }

  /** The ledger key a stake is returned under. Durable tables only: a restore looks it up to see the stake is gone. */
  function returnKey(stakeId: string | null): string | undefined {
    return durable && stakeId ? keys.returned(stakeId) : undefined;
  }

  async function credit(room: Room, userId: string, amount: number, note: string, key?: string): Promise<number> {
    return getDb().$transaction(async (tx) => {
      await creditCoinsOn(tx, userId, amount, { tx, ...entry(room, note, key) });
      return getBalanceOn(tx, userId);
    });
  }

  /**
   * Return a stake that never reached a round: betting closed while its debit was in flight, the player left during
   * betting, or the action became illegal meanwhile. Errors are logged, never thrown.
   */
  function refund(room: Room, userId: string, amount: number, note: string, key?: string): Promise<void> {
    return inFlight.track(refundNow(room, userId, amount, note, key));
  }

  async function refundNow(room: Room, userId: string, amount: number, note: string, key?: string) {
    if (amount <= 0) return;
    try {
      const coins = await credit(room, userId, amount, note, key);
      tables.emitToUser(userId, S2C.BALANCE_UPDATE, { coins });
    } catch (err) {
      logger.error({ event: `${prefix}_refund_error`, roomId: room.roomId, userId, amount, error: String(err) });
    }
  }

  /**
   * Put more coins on a seat. The debit awaits the database, so the table may have moved on by the time it lands:
   * `land` runs only if this is still the same seat in the same round of a live table and `open()` holds. Otherwise
   * the coins go straight back.
   */
  async function stake(
    socket: Socket,
    { userId, room, seat }: { userId: string; room: Room; seat: Seat },
    amount: number,
    bet: {
      /** Ledger notes, after the game's name. */
      note: string;
      refundNote: string;
      /** Names the log line of a failure: `bet`, `split`. */
      action: string;
      /** What the player reads when the coins came back, when they do not have enough, and when it failed. */
      closed?: string;
      short: string;
      failed?: string;
      /** The debit has gone through, whatever becomes of it. */
      debited?(): void;
      open(): boolean;
      land(): void;
      onShort?(): void;
    },
  ): Promise<void> {
    const round = room.roundNumber;
    let debited = false;
    try {
      const coins = await getDb().$transaction(async (tx) => {
        // The balance guard is inside the UPDATE: of two actions arriving
        // together on one balance, the loser matches no row and throws.
        await debitCoinsOn(tx, userId, amount, { tx, ...entry(room, bet.note) });
        return getBalanceOn(tx, userId);
      });
      debited = true;
      bet.debited?.();

      const sameSeat = isLive(room) && room.roundNumber === round && room.players.get(userId) === seat;
      if (!sameSeat || !bet.open()) {
        if (bet.closed) emitError(socket, bet.closed);
        await refund(room, userId, amount, bet.refundNote);
        return;
      }

      socket.emit(S2C.BALANCE_UPDATE, { coins });
      bet.land();
    } catch (err) {
      if (err instanceof Error && err.message === 'INSUFFICIENT_COINS') {
        emitError(socket, bet.short);
        bet.onShort?.();
      } else {
        logger.error({ event: `${prefix}_${bet.action}_error`, userId, error: String(err), debited });
        if (bet.failed) emitError(socket, bet.failed);
      }
    } finally {
      // A stake moved: write the table now instead of waiting for the coalesced save.
      durable?.saveNow(room.roomId);
    }
  }

  /** The seat behind a bet or a clear, or `null` once the socket has been told why not. */
  function seatInBetting(socket: Socket, event: string): { userId: string; room: Room; seat: Seat } | null {
    const at = seatOf(socket);
    if (!at) emitError(socket, 'Not in a room.');
    else if (at.room.phase !== 'betting') emitError(socket, 'Not in betting phase.');
    else if (!checkRateLimit(socket.id, event)) emitError(socket, 'Too many requests.');
    else return at;
    return null;
  }

  /** Give a seat's bets back while betting is open. `putBack` undoes the clear when the refund does not land. */
  async function clearBets(
    socket: Socket,
    { userId, room, seat }: { userId: string; room: Room; seat: Seat },
    putBack: () => void,
  ): Promise<void> {
    // Exactly the bets being cleared come off the seat now, synchronously: a bet
    // whose debit commits while this refund awaits is kept, not wiped unrefunded.
    // The stake id goes with the bets it named. A bet placed from here on starts
    // a new one, and the refund is keyed by the old one.
    const amount = spec.stakeOn(seat);
    const { stakeId } = seat;
    const round = room.roundNumber;
    const key = returnKey(stakeId);
    spec.emptySeat(seat);
    seat.stakeId = null;
    try {
      const coins = await credit(room, userId, amount, 'bet cleared', key);
      socket.emit(S2C.BALANCE_UPDATE, { coins });
      broadcast(room);
    } catch (err) {
      logger.error({ event: `${prefix}_clear_bets_error`, userId, error: String(err) });
      const playable =
        isLive(room) &&
        room.roundNumber === round &&
        room.players.get(userId) === seat &&
        room.phase === 'betting';
      if (playable) {
        putBack();
        // Bets placed while the refund awaited already carry a new id; all of
        // them now ride on that one.
        seat.stakeId ??= stakeId;
        broadcast(room);
      } else {
        // Too late to play them: retry the refund once instead of losing them.
        void refund(room, userId, amount, 'bet cleared (retry)', key);
      }
      emitError(socket, 'Failed to clear bets.');
    } finally {
      durable?.saveNow(room.roomId);
    }
  }

  // ── The round ────────────────────────────────────────────────────

  function openBetting(room: Room): void {
    room.timers.stop('restart');
    // Only from idle: opening over a live betting phase wiped debited bets.
    if (room.phase !== 'idle' || !isLive(room)) return;
    if (room.players.size === 0) {
      broadcast(room);
      return;
    }

    room.phase = 'betting';
    room.roundNumber++;
    spec.clearRound(room);
    for (const seat of room.players.values()) seat.stakeId = null;
    emitToRoom(room, S2C.BETTING_PHASE, {
      countdown: Math.ceil(spec.bettingMs / 1000),
      roundNumber: room.roundNumber,
    });
    startBettingClock(room);
    broadcast(room);
  }

  function startBettingClock(room: Room): void {
    room.bettingDeadline = Date.now() + spec.bettingMs;
    room.timers.start('betting', spec.bettingMs, () => closeBetting(room));
  }

  function closeBetting(room: Room): void {
    if (room.phase !== 'betting') return;
    room.timers.stop('betting');
    room.bettingDeadline = null;
    if ([...room.players.values()].some((seat) => spec.stakeOn(seat) > 0)) {
      spec.playRound(room);
      return;
    }
    room.phase = 'idle';
    broadcast(room);
    if (room.players.size > 0) openBettingSoon(room);
  }

  function openBettingSoon(room: Room): void {
    room.timers.start('restart', RESTART_MS, () => openBetting(room));
  }

  /**
   * Pay a round and show its results. The caller has worked out every payout and marked the table as settling, so this
   * transaction owns every stake on it. `announce` tells the table, once the coins are in.
   */
  async function settle(
    room: Room,
    payouts: Payout[],
    announce?: (balances: ReadonlyMap<string, number>) => void,
  ): Promise<void> {
    // Durable tables: one key per stake, so a settlement that runs again after a
    // restart credits nothing a second time.
    const owed = payouts.map(({ seat, amount }) => ({
      userId: seat.userId,
      amount,
      key: durable && seat.stakeId ? keys.payout(seat.stakeId) : undefined,
    }));
    try {
      const balances = await getDb().$transaction(async (tx) => {
        for (const { userId, amount, key } of owed) {
          // Payout from the house: a faucet, recorded so the table's coin
          // creation shows up in supply reporting.
          if (amount > 0) await creditCoinsOn(tx, userId, amount, { tx, ...entry(room, 'payout', key) });
        }
        // One read for the whole table once every credit has landed. A seat with
        // no profile row reports 0, so every player still gets a BALANCE_UPDATE.
        const found = await getBalancesOn(
          tx,
          owed.map((o) => o.userId),
        );
        return new Map(owed.map((o) => [o.userId, found.get(o.userId) ?? 0]));
      });
      announce?.(balances);
      for (const [userId, coins] of balances) {
        const seat = room.players.get(userId);
        if (seat) socketOf(seat)?.emit(S2C.BALANCE_UPDATE, { coins });
      }
    } catch (err) {
      logger.error({ event: `${prefix}_payout_error`, roomId: room.roomId, error: String(err) });
    }

    if (!isLive(room)) return;
    room.phase = 'results';
    broadcast(room);
    room.timers.start('results', spec.resultsMs, () => finishRound(room));
  }

  function finishRound(room: Room): void {
    // Prune players who left or disconnected, now that their payout has settled.
    for (const [userId, seat] of room.players) {
      if (!seat.pendingRemoval && socketOf(seat)?.connected) continue;
      room.players.delete(userId);
      // Someone who left mid-round may be at another table by now.
      if (userToRoom.get(userId) === room.roomId) userToRoom.delete(userId);
      tables.announceLeft(room, seat);
    }
    if (room.players.size === 0) {
      tables.destroyRoom(room.roomId);
      return;
    }
    tables.broadcastRoomList();
    room.phase = 'idle';
    openBetting(room);
  }

  // ── Joining and leaving ──────────────────────────────────────────

  function onCreateRoom(socket: Socket, payload: unknown): void {
    const userId = tables.admit(socket, C2S.CREATE_ROOM);
    if (!userId) return;
    if (userToRoom.has(userId)) leave(userId, socket.id);

    const userName = (socket.data.userName as string) || 'Player';
    const shared = tables.newRoomFields({ userId, userName }, payload);
    const room = spec.newRoom({ ...shared, phase: 'idle', roundNumber: 0, bettingDeadline: null });
    tables.open(room);
    join(room, socket);
    tables.emitCreated(socket, room);
    tables.broadcastRoomList();
  }

  function onJoinRoom(socket: Socket, payload: unknown): void {
    const userId = tables.admit(socket, C2S.JOIN_ROOM);
    if (!userId) return;
    const room = tables.findRoom(payload);
    if (!room) {
      emitError(socket, 'Room not found.');
      return;
    }
    const current = userToRoom.get(userId);
    if (current && current !== room.roomId) leave(userId, socket.id);
    if (!tables.rejoinOrRefuse(socket, userId, room)) join(room, socket);
  }

  function join(room: Room, socket: Socket): void {
    const shared = tables.newSeatFields(room, socket);
    if (!shared) {
      emitError(socket, 'No seats available.');
      return;
    }
    tables.sitDown(room, spec.newSeat({ ...shared, stakeId: null }), socket);
    durable?.markDirty(room.roomId);
    if (room.phase === 'idle') openBetting(room);
  }

  function leave(userId: string, socketId: string): void {
    const at = tables.seatToLeave(userId, socketId);
    if (!at) return;
    const { room, seat } = at;
    const { roomId } = room;
    const { seatIndex, stakeId } = seat;
    spec.beforeLeave?.(room, seat);
    const staked = spec.stakeOn(seat);
    tables.forget(userId, socketId);

    // Leaving a round with money at stake: the seat stays, with no socket, until
    // the payout has settled. finishRound() prunes it.
    if (roundInProgress(room) && staked > 0) {
      seat.pendingRemoval = true;
      seat.socketId = '';
      tables.detachSocket(room, socketId);
      durable?.markDirty(roomId);
      logger.info({ event: `${prefix}_player_left_pending_payout`, roomId, userId, seatIndex });
      spec.afterLeave?.(room, seat);
      return;
    }

    // A bet placed while betting is open is not yet committed to a round: give it
    // back. Keyed by the stake, so a restart that restores a save taken before
    // this refund can see it was returned.
    spec.emptySeat(seat);
    if (room.phase === 'betting') {
      void refund(room, userId, staked, 'bet refund (left table)', returnKey(stakeId));
    }
    room.players.delete(userId);
    tables.detachSocket(room, socketId);
    logger.info({ event: `${prefix}_player_left`, roomId, userId, seatIndex });
    tables.announceLeft(room, seat);

    if (room.players.size === 0) {
      tables.destroyRoom(roomId);
      return;
    }
    broadcast(room);
    tables.broadcastRoomList();
    spec.afterLeave?.(room, seat);
  }

  function initialize(io: Server): void {
    tables.setServer(io);
    logger.info({ event: `${prefix}_handler_initialized` });
  }

  /** The room events. A game adds its own actions. */
  function register(io: Server, socket: Socket): void {
    tables.setServer(io);
    socket.on(C2S.LIST_ROOMS, () => tables.onListRooms(socket));
    socket.on(C2S.CREATE_ROOM, (payload) => onCreateRoom(socket, payload));
    socket.on(C2S.JOIN_ROOM, (payload) => onJoinRoom(socket, payload));
    socket.on(C2S.LEAVE_ROOM, () => {
      const userId = socketToUserId.get(socket.id);
      if (userId) leave(userId, socket.id);
    });
    socket.on(C2S.UPDATE_ROOM, (payload) => {
      const room = tables.onUpdateRoom(socket, payload);
      if (room) durable?.markDirty(room.roomId);
    });
  }

  function handleDisconnect(socket: Socket): void {
    const userId = socketToUserId.get(socket.id);
    const at = userId && tables.seatToLeave(userId, socket.id);
    if (!at) return;
    spec.beforeLeave?.(at.room, at.seat);
    if (roundInProgress(at.room)) {
      // Mid-round the seat stays, so its payout still lands and a player who
      // reconnects finds it. finishRound() prunes it if they do not.
      socketToUserId.delete(socket.id);
    } else {
      leave(userId, socket.id);
    }
  }

  // ── Shutdown ─────────────────────────────────────────────────────

  /**
   * Hub shutdown. With durable tables on, every table is written to the store and nothing is refunded
   * (`durable-shutdown.ts` says why a stake is saved or refunded and never both). Otherwise every stake debited for a
   * round that has not started settling is refunded, and every room is gone.
   *
   * Exactly once: the tables are closed, and their stakes read and taken off the seats (or the snapshots taken), before
   * anything awaits. So no timer, settlement, leave or disconnect can reach them afterwards. A settlement already in
   * flight owns its stakes and is waited for. A debit still in flight is on no seat yet; its handler refunds it when it
   * sees the room is gone, and the returned promise waits for that too.
   */
  function shutdown(deadlineMs: number = CASINO_SHUTDOWN_DEADLINE_MS): Promise<ShutdownRefundSummary> {
    const closed = tables.close();
    if (durable) {
      const stored = closed.filter((room) => room.players.size > 0).map((room) => spec.store(room));
      return saveTablesOrRefund(game, durable, stored, (table) => spec.claimsFor(table), inFlight, deadlineMs);
    }
    const claims: StakeClaim[] = [];
    for (const room of closed) {
      const unsettled = spec.unsettled(room);
      for (const seat of room.players.values()) {
        const amount = spec.stakeOn(seat);
        const made = spec.describeStake?.(seat);
        spec.emptySeat(seat);
        if (!unsettled || amount <= 0) continue;
        claims.push({
          game,
          roomId: room.roomId,
          userId: seat.userId,
          amount,
          round: room.roundNumber,
          detail: `phase=${room.phase}${made ? ` ${made}` : ''}`,
        });
      }
    }
    return settleShutdownClaims(game, claims, inFlight, deadlineMs);
  }

  // ── Durable tables (CASINO_DURABLE_TABLES=1) ─────────────────────

  /** Restart a restored table's clock for the phase it was stored in. */
  function resume(room: Room): void {
    if (room.phase === 'betting') {
      // Bets already placed stay on their seats; the window reopens in full.
      startBettingClock(room);
    } else if (!spec.resumeRound(room)) {
      // idle, results: nothing at stake. Seats that had already left go now (the
      // sweep that would have pruned them did not run), and the settled round's
      // bets come off the others: outside a round, a bet on a seat is one to give back.
      for (const [userId, seat] of room.players) {
        if (seat.pendingRemoval) room.players.delete(userId);
        spec.emptySeat(seat);
      }
      room.phase = 'idle';
      if (room.players.size === 0) {
        tables.destroyRoom(room.roomId);
        return;
      }
      openBettingSoon(room);
    }

    room.timers.start('reconnect', RESTORE_RECONNECT_MS, () => {
      // Mid-round an absent seat is already handled: its stake is settled by user
      // id and finishRound() prunes it. Outside one, the disconnect rule applies:
      // the seat leaves, and a bet placed during betting is refunded.
      if (!isLive(room) || roundInProgress(room)) return;
      for (const seat of [...room.players.values()]) {
        // Not if the user has since sat down at another table: leave() acts on the
        // table the user maps to, and joining that one already left this one.
        const here = userToRoom.get(seat.userId) === room.roomId;
        if (here && !socketOf(seat)?.connected) leave(seat.userId, seat.socketId);
      }
    });
  }

  /**
   * Turn durable tables on for this process and bring back every table the previous one saved. Called once at boot,
   * before the hub listens, and only when `openCasinoTableStore()` returned a store. Never throws.
   *
   * Every seat comes back disconnected, and a player returns through the ordinary join. Each clock restarts at its full
   * length, so a round nobody returns to still plays out and pays by user id.
   *
   * An entry that does not parse is logged at error level and LEFT in the store: it may hold stakes, and deleting it
   * would delete the only record. If the ledger cannot be read to check what became of the stakes (`stake-ledger.ts`),
   * no table with a stake is restored on this boot; they stay in the store for the next one. Restoring one unchecked
   * could pay a stake that was already refunded, or replay a round that was already paid.
   */
  async function restore(io: Server, store: CasinoTableStore): Promise<RestoreSummary> {
    tables.setServer(io);
    const persistence = new TablePersistence(
      store,
      game,
      (id) => {
        const room = rooms.get(id);
        return room ? spec.store(room) : null;
      },
      logger,
    );
    durable = persistence;
    const summary: RestoreSummary = { restored: 0, unreadable: 0, returnedStakes: 0, settledRounds: 0 };

    let entries;
    try {
      entries = await store.loadAll(game);
    } catch (err) {
      logger.error({ event: `${prefix}_tables_load_failed`, error: String(err) });
      return summary;
    }

    const stored: Stored[] = [];
    for (const { id, data } of entries) {
      const table = spec.parse(data);
      if (!table || table.roomId !== id) {
        summary.unreadable++;
        logger.error({ event: `${prefix}_table_unreadable`, roomId: id });
      } else if (table.players.length === 0) {
        persistence.remove(id);
      } else {
        stored.push(table);
      }
    }

    let fates: Map<string, StakeFate> | null = null;
    try {
      const stakes = stored.flatMap((table) => table.players.filter((seat) => spec.stakeOn(seat) > 0));
      fates = await readStakeFates(
        keys,
        stakes.flatMap((seat) => seat.stakeId ?? []),
      );
    } catch (err) {
      logger.error({ event: `${prefix}_tables_ledger_check_failed`, error: String(err) });
    }

    for (const table of stored) {
      const { roomId } = table;
      if (!fates && table.players.some((seat) => spec.stakeOn(seat) > 0)) {
        logger.error({ event: `${prefix}_table_not_restored`, roomId, reason: 'ledger unreadable' });
        continue;
      }
      const fateOf = (seat: HouseSeat | Stored['players'][number]) => seat.stakeId && fates?.get(seat.stakeId);
      // A payout row for any stake: the old process settled this round after the
      // copy in the store was written. One transaction pays the whole table, so
      // the round is over for every seat and takes no new stake.
      const settled = table.players.some((seat) => fateOf(seat) === 'paid');
      if (settled) {
        summary.settledRounds++;
        logger.warn({ event: `${prefix}_round_already_settled`, roomId, round: table.roundNumber });
        table.phase = 'results';
      }
      for (const seat of table.players) {
        if (fateOf(seat) === 'returned') {
          // Refunded by the previous process: the seat stays, with nothing on it.
          summary.returnedStakes++;
          const amount = spec.stakeOn(seat);
          logger.warn({ event: `${prefix}_stake_already_returned`, roomId, userId: seat.userId, amount });
        } else if (!settled) continue;
        spec.emptySeat(seat);
      }

      const room = spec.fromStored(table);
      rooms.set(roomId, room);
      for (const seat of room.players.values()) {
        // As after a mid-round disconnect: the user still maps to the room, so
        // joining another table leaves this one first.
        if (!seat.pendingRemoval) userToRoom.set(seat.userId, roomId);
      }
      resume(room);
      if (!rooms.has(roomId)) continue; // every seat had already left
      persistence.markDirty(roomId);
      summary.restored++;
    }

    logger.info({ event: `${prefix}_tables_restored`, ...summary });
    return summary;
  }

  return {
    inFlight,
    isLive,
    seatOf,
    emitToRoom,
    emitError,
    listPublicRooms: tables.listPublicRooms,
    broadcast,
    closeBetting,
    seatInBetting,
    stake,
    clearBets,
    settle,
    initialize,
    register,
    handleDisconnect,
    shutdown,
    restore,
  };
}
