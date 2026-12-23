/**
 * Keelsong on the games hub. Each crew is one authoritative `World` stepped at TICK_HZ; clients send poses and
 * actions, and get a snapshot per step. Rooms live in memory only and close a minute after the last diver leaves.
 *
 * Anonymous play is allowed, like the hub's other soft-auth games. Nothing here writes to the database.
 */
import type { Server, Socket } from 'socket.io';
import { generateRoomCode, sanitizeUserName } from '../../../server/socket-server/utils';
import { checkRateLimit } from '../../../server/socket-server/rate-limit';
import { logger } from '../../../server/socket-server/logger';
import { MAX_CREW, TICK_HZ } from '../engine/config';
import { World } from '../engine/world';
import { C2S, S2C, actionSchema, joinSchema, poseSchema, type CrewRow, type JoinReply } from '../net/protocol';

/** Caps the hub's cost: a full room steps in well under a millisecond, so this is a guard and not a target. */
const MAX_ROOMS = 40;
const EMPTY_MS = 60_000;

interface Room {
  code: string;
  hidden: boolean;
  world: World;
  emptySince: number | null;
}

const rooms = new Map<string, Room>();
const seatOf = new Map<string, Room>();
let timer: ReturnType<typeof setInterval> | null = null;
let last = 0;

const channel = (room: Room): string => `ks:${room.code}`;

function tick(io: Server): void {
  const now = Date.now();
  // A stalled event loop must not turn into one huge step.
  const dt = Math.min(0.25, (now - last) / 1000);
  last = now;
  for (const room of rooms.values()) {
    if (room.world.divers.size === 0) {
      room.emptySince ??= now;
      if (now - room.emptySince > EMPTY_MS) rooms.delete(room.code);
      continue;
    }
    room.emptySince = null;
    room.world.step(dt);
    io.to(channel(room)).emit(S2C.SNAP, room.world.snapshot());
  }
  if (rooms.size === 0 && timer) {
    clearInterval(timer);
    timer = null;
  }
}

function openRoom(io: Server, hidden: boolean): Room | null {
  if (rooms.size >= MAX_ROOMS) return null;
  let code = generateRoomCode();
  while (rooms.has(code)) code = generateRoomCode();
  const room: Room = { code, hidden, world: new World(Math.floor(Math.random() * 2 ** 31)), emptySince: null };
  rooms.set(code, room);
  if (!timer) {
    last = Date.now();
    timer = setInterval(() => tick(io), 1000 / TICK_HZ);
    timer.unref?.();
  }
  return room;
}

function leave(socket: Socket): void {
  const room = seatOf.get(socket.id);
  if (!room) return;
  seatOf.delete(socket.id);
  room.world.leave(socket.id);
  void socket.leave(channel(room));
}

export function registerKeelsongHandlers(io: Server, socket: Socket): void {
  socket.on(C2S.JOIN, (raw: unknown, reply?: (r: JoinReply) => void) => {
    if (typeof reply !== 'function') return;
    if (!checkRateLimit(socket.id, C2S.JOIN)) return reply({ ok: false, why: 'busy' });
    const parsed = joinSchema.safeParse(raw);
    if (!parsed.success) return reply({ ok: false, why: 'bad' });
    const code = parsed.data.code.toUpperCase().replace(/[^A-Z0-9]/g, '');
    leave(socket);
    let room: Room | null | undefined;
    if (code) {
      room = rooms.get(code);
      if (!room) return reply({ ok: false, why: 'missing' });
      if (room.world.divers.size >= MAX_CREW) return reply({ ok: false, why: 'full' });
    } else {
      room = parsed.data.hidden
        ? null
        : [...rooms.values()].find((r) => !r.hidden && r.world.divers.size > 0 && r.world.divers.size < MAX_CREW);
      room ??= openRoom(io, parsed.data.hidden);
      if (!room) return reply({ ok: false, why: 'busy' });
    }
    const account = socket.data.userName as string | undefined;
    room.world.join(socket.id, sanitizeUserName(account || parsed.data.name || 'Diver'));
    seatOf.set(socket.id, room);
    void socket.join(channel(room));
    logger.info({ event: 'keelsong_join', code: room.code, crew: room.world.divers.size });
    const world = room.world;
    // The join event stays in the queue for the crew: this first picture carries none.
    const snap = world.snapshot();
    if (snap.events.length) io.to(channel(room)).emit(S2C.SNAP, snap);
    reply({ ok: true, id: socket.id, code: room.code, snap: { ...snap, events: [] } });
  });

  socket.on(C2S.LIST, (reply?: (rows: CrewRow[]) => void) => {
    if (typeof reply !== 'function' || !checkRateLimit(socket.id, C2S.LIST)) return;
    reply(
      [...rooms.values()]
        .filter((r) => !r.hidden && r.world.divers.size > 0)
        .slice(0, 20)
        .map((r) => ({ code: r.code, crew: r.world.divers.size, total: Math.floor(r.world.total) })),
    );
  });

  socket.on(C2S.POSE, (raw: unknown) => {
    const room = seatOf.get(socket.id);
    if (!room || !checkRateLimit(socket.id, C2S.POSE)) return;
    const pose = poseSchema.safeParse(raw);
    if (pose.success) room.world.pose(socket.id, pose.data);
  });

  socket.on(C2S.ACT, (raw: unknown) => {
    const room = seatOf.get(socket.id);
    if (!room || !checkRateLimit(socket.id, C2S.ACT)) return;
    const action = actionSchema.safeParse(raw);
    if (action.success) room.world.act(socket.id, action.data);
  });

  socket.on(C2S.LEAVE, () => leave(socket));
}

export function handleKeelsongDisconnect(_io: Server, socket: Socket): void {
  leave(socket);
}

/** Test seam: drop every room and stop the clock. */
export function resetKeelsong(): void {
  rooms.clear();
  seatOf.clear();
  if (timer) clearInterval(timer);
  timer = null;
}
