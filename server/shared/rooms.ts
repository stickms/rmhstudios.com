/**
 * Join and leave a Socket.IO room without waiting.
 *
 * With the in-memory adapter both are done when the call returns. With the Redis adapter (`redis-adapter.ts`) they
 * return a promise that can fail, and a member who never joined sees a frozen room, so the failure is logged with the
 * room and the socket.
 */

import type { Socket } from 'socket.io';
import { createLogger } from './logger';

const logger = createLogger('socket-rooms');

function settle(done: Promise<void> | void, event: string, socket: Socket, room: string): void {
  done?.catch((err: unknown) => {
    logger.error({ event, room, socketId: socket.id, userId: socket.data?.userId, error: String(err) });
  });
}

export function joinRoom(socket: Socket, room: string): void {
  settle(socket.join(room), 'room_join_failed', socket, room);
}

/** Does nothing when the socket has already gone. */
export function leaveRoom(socket: Socket | undefined, room: string): void {
  if (socket) settle(socket.leave(room), 'room_leave_failed', socket, room);
}
