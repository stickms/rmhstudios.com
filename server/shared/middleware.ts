/**
 * An async Socket.IO middleware. Socket.IO ignores the promise, so one that rejects never calls `next` and leaves the
 * client waiting for its handshake to time out. Here the connection is refused and the failure logged.
 */

import type { ExtendedError, Socket } from 'socket.io';
import type { Logger } from './logger';

type Next = (err?: ExtendedError) => void;

export const asyncMiddleware =
  (run: (socket: Socket, next: Next) => Promise<void>, logger: Logger) =>
  (socket: Socket, next: Next): void => {
    run(socket, next).catch((err: unknown) => {
      logger.error({ event: 'middleware_error', socketId: socket.id, error: String(err) });
      next(new Error('SERVICE_UNAVAILABLE'));
    });
  };
