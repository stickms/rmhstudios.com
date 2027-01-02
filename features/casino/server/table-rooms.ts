/**
 * Casino: the rooms of one game's tables, the part blackjack, baccarat, roulette and Hold'em share.
 *
 * Who sits where, which socket is whose, the lobby list, joining again after a reconnect, the owner's settings and a
 * room's timers. Coins are not moved here: a game against the house builds on `house-tables.ts`, and Hold'em moves its
 * own chips.
 *
 * One call makes one game's rooms. Everything lives in this process's memory.
 */

import type { Server, Socket } from 'socket.io';
import { logger } from '../../../server/socket-server/logger';
import { checkRateLimit } from '../../../server/socket-server/rate-limit';
import { InFlight } from './casino-shutdown';
import { generateRoomId, getNextSeatIndex } from './room-seats';

/**
 * A room's timers by name. Starting one replaces the one of that name, and a destroyed room stops them all, so a delay
 * nobody kept a handle to can never act on a later round.
 */
export class RoomTimers {
  private readonly running = new Map<string, ReturnType<typeof setTimeout>>();

  start(name: string, ms: number, run: () => void): void {
    this.stop(name);
    this.running.set(
      name,
      setTimeout(() => {
        this.running.delete(name);
        run();
      }, ms),
    );
  }

  stop(name: string): void {
    clearTimeout(this.running.get(name));
    this.running.delete(name);
  }

  stopAll(): void {
    for (const timer of this.running.values()) clearTimeout(timer);
    this.running.clear();
  }
}

export interface TableSeat {
  seatIndex: number;
  socketId: string;
  userId: string;
  userName: string;
  avatarUrl: string | null;
}

export interface TableRoom<Seat extends TableSeat> {
  roomId: string;
  name: string;
  ownerId: string;
  ownerName: string;
  maxPlayers: number;
  privacy: 'public' | 'unlisted';
  joinCode: string;
  players: Map<string, Seat>;
  timers: RoomTimers;
}

/** The events every game has, under its own prefix (`engine/<game>/events.ts`). */
export interface RoomEvents {
  C2S: Record<'LIST_ROOMS' | 'CREATE_ROOM' | 'JOIN_ROOM' | 'LEAVE_ROOM' | 'UPDATE_ROOM', string>;
  S2C: Record<
    | 'ROOM_LIST'
    | 'ROOM_CREATED'
    | 'ROOM_JOINED'
    | 'ROOM_LEFT'
    | 'ROOM_UPDATED'
    | 'TABLE_STATE'
    | 'PLAYER_JOINED'
    | 'PLAYER_LEFT'
    | 'BALANCE_UPDATE'
    | 'ERROR',
    string
  >;
}

export interface TableRoomsSpec<Room> {
  /** Starts the game's Socket.IO rooms and log events: `bj`, `bacc`, `rl`, `holdem`. */
  prefix: string;
  events: RoomEvents;
  /** Seats at a table: the default, and the most an owner can ask for. */
  maxPlayers: number;
  /** What a table with no name is called after its owner: "Ana's Room". */
  noun: 'Room' | 'Table';
  /** What a lobby row says the table is doing. */
  inProgress(room: Room): boolean;
  /** The table as `userId` may see it. */
  tableState(room: Room, userId: string): unknown;
  /** Fields of this game's own in a lobby row. */
  lobbyFields?(room: Room): object;
  /** Fields of this game's own in what a player gets on joining. */
  joinedFields?(room: Room): object;
  /** Why the owner cannot change the settings now, if so. */
  settingsLocked?(room: Room): string | null;
  onDestroyed?(roomId: string): void;
}

export function createTableRooms<Seat extends TableSeat, Room extends TableRoom<Seat>>(spec: TableRoomsSpec<Room>) {
  const { prefix, maxPlayers: seatCap } = spec;
  const { C2S, S2C } = spec.events;

  const rooms = new Map<string, Room>();
  const socketToUserId = new Map<string, string>();
  const userToRoom = new Map<string, string>();
  // Debits, refunds and payouts still awaiting the database. Shutdown waits for them.
  const inFlight = new InFlight();
  let ioRef: Server;
  // Set once by close(): from then on no room is live.
  let closing = false;

  // Socket.io room that lobby browsers join so room-list updates reach only the
  // clients currently viewing the lobby, not every connected socket on the server.
  const LOBBY_ROOM = `${prefix}:lobby`;

  function roomKey(roomId: string): string {
    return `${prefix}:${roomId}`;
  }

  function setServer(io: Server): void {
    ioRef = io;
  }

  // ── Who is where ─────────────────────────────────────────────────

  /**
   * The room is still the live one for this id (not destroyed while we awaited),
   * and the hub is not shutting down (its stakes were settled at shutdown).
   */
  function isLive(room: Room): boolean {
    return !closing && rooms.get(room.roomId) === room;
  }

  /** The seat this socket plays from. */
  function seatOf(socket: Socket): { userId: string; room: Room; seat: Seat } | null {
    const userId = socketToUserId.get(socket.id);
    const room = userId && rooms.get(userToRoom.get(userId) ?? '');
    const seat = room && room.players.get(userId);
    return seat ? { userId, room, seat } : null;
  }

  /** {@link seatOf} for a disconnect or a leave: a socket or user left over from a table that is gone is forgotten. */
  function seatToLeave(userId: string, socketId: string): { room: Room; seat: Seat } | null {
    const room = rooms.get(userToRoom.get(userId) ?? '');
    const seat = room?.players.get(userId);
    if (room && seat) return { room, seat };
    forget(userId, socketId);
    return null;
  }

  function forget(userId: string, socketId: string): void {
    userToRoom.delete(userId);
    socketToUserId.delete(socketId);
  }

  function socketOf(seat: Seat): Socket | undefined {
    return seat.socketId ? ioRef.sockets.sockets.get(seat.socketId) : undefined;
  }

  // ── What clients are told ────────────────────────────────────────

  function emitToRoom(room: Room, event: string, payload: unknown): void {
    ioRef.to(roomKey(room.roomId)).emit(event, payload);
  }

  /** To every socket this user has at this game: a refund can land after they have left the seat. */
  function emitToUser(userId: string, event: string, payload: unknown): void {
    for (const [socketId, uid] of socketToUserId) {
      if (uid === userId) ioRef.sockets.sockets.get(socketId)?.emit(event, payload);
    }
  }

  function emitError(socket: Socket, message: string): void {
    socket.emit(S2C.ERROR, { message });
  }

  /**
   * The public lobby rows.
   *
   * The signed-out lobby preview reads the same list over HTTP (`/internal/casino-rooms`): a socket connection needs a
   * session token, so a visitor who has not signed in cannot ask for it the normal way. Both are written here, so the
   * two can never differ.
   */
  function listPublicRooms() {
    return Array.from(rooms.values())
      .filter((r) => r.privacy === 'public')
      .map((r) => ({
        roomId: r.roomId,
        name: r.name,
        ownerName: r.ownerName,
        playerCount: r.players.size,
        maxPlayers: r.maxPlayers,
        ...spec.lobbyFields?.(r),
        inProgress: spec.inProgress(r),
      }));
  }

  function broadcastRoomList(): void {
    ioRef.to(LOBBY_ROOM).emit(S2C.ROOM_LIST, { rooms: listPublicRooms() });
  }

  function emitRoomUpdated(room: Room): void {
    emitToRoom(room, S2C.ROOM_UPDATED, {
      ownerId: room.ownerId,
      ownerName: room.ownerName,
      maxPlayers: room.maxPlayers,
      name: room.name,
      privacy: room.privacy,
      joinCode: room.joinCode,
    });
  }

  function emitJoined(socket: Socket, room: Room): void {
    socket.emit(S2C.ROOM_JOINED, {
      roomId: room.roomId,
      name: room.name,
      ownerId: room.ownerId,
      ownerName: room.ownerName,
      maxPlayers: room.maxPlayers,
      ...spec.joinedFields?.(room),
      privacy: room.privacy,
      joinCode: room.joinCode,
    });
  }

  function emitCreated(socket: Socket, room: Room): void {
    socket.emit(S2C.ROOM_CREATED, {
      roomId: room.roomId,
      name: room.name,
      maxPlayers: room.maxPlayers,
      ...spec.joinedFields?.(room),
      privacy: room.privacy,
      joinCode: room.joinCode,
    });
  }

  // ── Opening and ending a room ────────────────────────────────────

  /** The signed-in user behind a create or join, or `null` once the socket has been told why not. */
  function admit(socket: Socket, event: string): string | null {
    const userId = socket.data.userId as string | undefined;
    if (!userId) {
      emitError(socket, 'You must be logged in.');
      return null;
    }
    if (!checkRateLimit(socket.id, event)) {
      emitError(socket, 'Too many requests.');
      return null;
    }
    return userId;
  }

  function clampSeats(asked: number): number {
    return Math.min(Math.max(Math.floor(asked), 2), seatCap);
  }

  /** A new room's shared fields, from what its owner asked for. */
  function newRoomFields(
    owner: { userId: string; userName: string },
    payload?: unknown,
  ): TableRoom<Seat> {
    const data = payload as { name?: unknown; maxPlayers?: unknown; privacy?: unknown } | null | undefined;
    return {
      roomId: generateRoomId(),
      name: typeof data?.name === 'string' ? data.name.trim().slice(0, 30) : `${owner.userName}'s ${spec.noun}`,
      ownerId: owner.userId,
      ownerName: owner.userName,
      maxPlayers: typeof data?.maxPlayers === 'number' ? clampSeats(data.maxPlayers) : seatCap,
      privacy: data?.privacy === 'unlisted' ? 'unlisted' : 'public',
      // A code of its own, for invites.
      joinCode: generateRoomId(),
      players: new Map(),
      timers: new RoomTimers(),
    };
  }

  function open(room: Room): void {
    rooms.set(room.roomId, room);
    logger.info({ event: `${prefix}_room_created`, roomId: room.roomId, userId: room.ownerId, name: room.name });
  }

  /** Forget a room nobody is told about: one whose creator never sat down, or an empty party's. */
  function discard(room: Room): void {
    room.timers.stopAll();
    rooms.delete(room.roomId);
  }

  function destroyRoom(roomId: string): void {
    const room = rooms.get(roomId);
    if (!room) return;
    discard(room);
    spec.onDestroyed?.(roomId);
    logger.info({ event: `${prefix}_room_destroyed`, roomId });
    broadcastRoomList();
  }

  /**
   * Hub shutdown: from here no room is live, no timer is armed and no socket maps to a seat. Returns the rooms there
   * were, for the caller to settle before it awaits anything.
   */
  function close(): Room[] {
    closing = true;
    const open = [...rooms.values()];
    for (const room of open) room.timers.stopAll();
    rooms.clear();
    userToRoom.clear();
    socketToUserId.clear();
    return open;
  }

  // ── Sitting down and leaving ─────────────────────────────────────

  /** The room a join names, by its id or its invite code. */
  function findRoom(payload: unknown): Room | undefined {
    const data = payload as { roomId?: unknown; joinCode?: unknown } | null | undefined;
    const byId = typeof data?.roomId === 'string' ? rooms.get(data.roomId) : undefined;
    if (byId || typeof data?.joinCode !== 'string' || !data.joinCode) return byId;
    for (const room of rooms.values()) if (room.joinCode === data.joinCode) return room;
    return undefined;
  }

  function attach(socket: Socket, userId: string, room: Room): void {
    socketToUserId.set(socket.id, userId);
    userToRoom.set(userId, room.roomId);
    socket.join(roomKey(room.roomId));
    socket.leave(LOBBY_ROOM); // entering a table: stop receiving lobby updates
  }

  /** What a join comes to before anyone sits down: back in their own seat, turned away, or free to take one. */
  function rejoinOrRefuse(socket: Socket, userId: string, room: Room): boolean {
    const seat = room.players.get(userId);
    if (seat) {
      seat.socketId = socket.id;
      attach(socket, userId, room);
      emitJoined(socket, room);
      socket.emit(S2C.TABLE_STATE, spec.tableState(room, userId));
      return true;
    }
    if (room.players.size >= room.maxPlayers) {
      emitError(socket, `Room is full (${room.maxPlayers}/${room.maxPlayers}).`);
      return true;
    }
    return false;
  }

  /** A free seat's shared fields for the user behind `socket`, or `null` when the table has none. */
  function newSeatFields(room: Room, socket: Socket): TableSeat | null {
    const seatIndex = getNextSeatIndex(room);
    if (seatIndex < 0) return null;
    return {
      seatIndex,
      socketId: socket.id,
      userId: socket.data.userId as string,
      userName: (socket.data.userName as string) || 'Player',
      avatarUrl: (socket.data.avatarUrl as string | null) || null,
    };
  }

  function sitDown(room: Room, seat: Seat, socket: Socket, logged?: object): void {
    const { userId, userName, avatarUrl, seatIndex } = seat;
    room.players.set(userId, seat);
    attach(socket, userId, room);
    logger.info({ event: `${prefix}_player_joined`, roomId: room.roomId, userId, userName, seatIndex, ...logged });
    emitJoined(socket, room);
    emitToRoom(room, S2C.PLAYER_JOINED, { userId, userName, avatarUrl, seatIndex });
    socket.emit(S2C.TABLE_STATE, spec.tableState(room, userId));
    broadcastRoomList();
  }

  /** The leaver's own socket: out of the table's broadcasts, and told so. */
  function detachSocket(room: Room, socketId: string): void {
    const socket = ioRef.sockets.sockets.get(socketId);
    socket?.leave(roomKey(room.roomId));
    socket?.emit(S2C.ROOM_LEFT, { roomId: room.roomId });
  }

  /** Tell the table a seat is empty. If the owner left it, the next player owns the table. */
  function announceLeft(room: Room, seat: Seat): void {
    emitToRoom(room, S2C.PLAYER_LEFT, { userId: seat.userId, seatIndex: seat.seatIndex });
    const [heir] = room.players.values();
    if (room.ownerId !== seat.userId || !heir) return;
    room.ownerId = heir.userId;
    room.ownerName = heir.userName;
    emitRoomUpdated(room);
  }

  // ── Handlers every game registers as they are ────────────────────

  function onListRooms(socket: Socket): void {
    // Browsing the lobby: this socket keeps receiving broadcastRoomList() while it views the list.
    socket.join(LOBBY_ROOM);
    socket.emit(S2C.ROOM_LIST, { rooms: listPublicRooms() });
  }

  /** The owner changes the table's settings. Returns the room when they were applied. */
  function onUpdateRoom(socket: Socket, payload: unknown): Room | null {
    const at = seatOf(socket);
    if (!at) return null;
    const { room } = at;
    const refused =
      room.ownerId === at.userId ? spec.settingsLocked?.(room) : 'Only the room owner can change settings.';
    if (refused) {
      emitError(socket, refused);
      return null;
    }

    const data = payload as { name?: unknown; maxPlayers?: unknown; privacy?: unknown } | null | undefined;
    if (typeof data?.maxPlayers === 'number') {
      const seats = clampSeats(data.maxPlayers);
      if (seats < room.players.size) {
        emitError(socket, 'Cannot reduce max below current player count.');
        return null;
      }
      room.maxPlayers = seats;
    }
    if (typeof data?.name === 'string') room.name = data.name.trim().slice(0, 30);
    if (data?.privacy === 'public' || data?.privacy === 'unlisted') room.privacy = data.privacy;

    emitRoomUpdated(room);
    broadcastRoomList();
    return room;
  }

  return {
    C2S,
    S2C,
    rooms,
    socketToUserId,
    userToRoom,
    inFlight,
    setServer,
    isLive,
    seatOf,
    seatToLeave,
    forget,
    socketOf,
    emitToRoom,
    emitToUser,
    emitError,
    listPublicRooms,
    broadcastRoomList,
    emitCreated,
    admit,
    newRoomFields,
    open,
    discard,
    destroyRoom,
    close,
    findRoom,
    rejoinOrRefuse,
    newSeatFields,
    sitDown,
    detachSocket,
    announceLeft,
    onListRooms,
    onUpdateRoom,
  };
}
