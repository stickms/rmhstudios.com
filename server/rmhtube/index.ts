/**
 * RmhTube — Standalone WebSocket Server
 *
 * Runs as a separate Node.js process on port 7003.
 * Handles all RmhTube room, video sync, queue, and chat events.
 *
 * External URL: ws://rmhstudios.com/rmhtube-ws
 * Internal:     http://localhost:7003 with path "/rmhtube-ws/"
 */

import '@/server/shared/load-env';
import { installProcessGuards } from '../../lib/perf/process-guards';

import { createServer, IncomingMessage, ServerResponse } from 'http';
import { Server } from 'socket.io';
import { config } from './config';
import { authMiddleware, watchSession } from './auth';
import { RoomManager } from './room-manager';
import { SyncEngine } from './sync-engine';
import { MediaQueue } from './media-queue';
import { ChatHandler } from './chat-handler';
import { PartyHandler } from './party-handler';
import { ReconnectionHandler } from './reconnection';
import { cleanupRateLimits } from './rate-limit';
import { forgetPasswordSocket } from './room-password';
import { disconnectDb } from './db-client';
import { asyncMiddleware } from '../shared/middleware';
import { logger } from './logger';
import { protocolGuard, protocolLogger } from '../shared/protocol';
import { boundedFlush } from './shutdown';
import { statsRecorder } from './stats-recorder';
import { attachRedisAdapter } from '../shared/redis-adapter';
import { instrumentHub, handleInternalMetrics } from '../../lib/perf/hub';

// Log + count instead of dying on a stray rejection (lib/perf/process-guards.ts).
installProcessGuards({ service: 'rmhtube' });

if (!config.CORS_ORIGIN) {
  logger.error({ event: 'fatal_missing_cors', message: 'CORS_ORIGIN must be set (RMHTUBE_CORS_ORIGIN or SOCKET_CORS_ORIGIN)' });
  process.exit(1);
}

// ─── Health-check HTTP handler ───────────────────────────────────

function requestHandler(req: IncomingMessage, res: ServerResponse): void {
  // Process metrics for the admin performance page (compose-network only; see
  // lib/perf/hub.ts).
  if (handleInternalMetrics(req, res)) return;
  if (req.url === '/health' && req.method === 'GET') {
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({ status: 'ok', uptime: process.uptime() }));
    return;
  }
  res.writeHead(404);
  res.end();
}

// ─── HTTP + Socket.io Server ─────────────────────────────────────

const httpServer = createServer(requestHandler);

const io = new Server(httpServer, {
  path: config.SOCKET_PATH,
  cors: {
    origin: config.CORS_ORIGIN,
    methods: ['GET', 'POST'],
    credentials: true,
  },
  maxHttpBufferSize: config.MAX_HTTP_BUFFER_SIZE,
  pingInterval: config.PING_INTERVAL_MS,
  pingTimeout: config.PING_TIMEOUT_MS,
  connectionStateRecovery: {
    maxDisconnectionDuration: config.DISCONNECT_GRACE_PERIOD_MS,
    skipMiddlewares: false,
  },
});

// Opt-in Redis backplane (REDIS_URL); in-memory adapter otherwise. Awaited before listen().
const adapterReady = attachRedisAdapter(io, logger);

// Metrics: connection/room gauges + inbound-event counters (lib/perf/hub.ts).
instrumentHub(io, 'rmhtube');

// ─── Auth middleware ──────────────────────────────────────────────

// Protocol version first (no DB round-trip): an outdated tab is told so instead of
// silently no-op'ing mid-match (server/shared/protocol.ts, E2). Lenient: a client that
// sends no version still gets in.
io.use(protocolGuard(protocolLogger(logger)));
io.use(asyncMiddleware(authMiddleware, logger));

// ─── Service layer bootstrap ─────────────────────────────────────

const roomManager   = new RoomManager(io);
const syncEngine    = new SyncEngine(io, roomManager);
const mediaQueue    = new MediaQueue(io, roomManager, syncEngine);
syncEngine.setAdvanceHandler((room) => mediaQueue.advanceQueue(room));
const chatHandler   = new ChatHandler(io, roomManager);
const partyHandler  = new PartyHandler(io, roomManager);
mediaQueue.setReactionTap((room, userId) => partyHandler.noteReaction(room, userId));
const reconnection  = new ReconnectionHandler(io, roomManager);

// ─── Connection handler ──────────────────────────────────────────

io.on('connection', (socket) => {
  const userId = socket.data.userId as string;
  const userName = socket.data.userName as string;
  logger.info({ event: 'connection', userId, userName, socketId: socket.id });

  // A ban or a revoked session reaches an open socket too, not just the next handshake.
  watchSession(socket);

  // Attempt reconnection to an existing room first
  reconnection.attemptReconnect(socket);

  // Register domain event handlers
  roomManager.handleConnection(socket);
  partyHandler.handleConnection(socket); // before syncEngine: it reads a seek pre-apply
  syncEngine.handleConnection(socket);
  mediaQueue.handleConnection(socket);
  chatHandler.handleConnection(socket);

  socket.on('disconnect', (reason) => {
    logger.info({ event: 'disconnect', userId, userName, socketId: socket.id, reason });
    roomManager.handleDisconnect(socket);
    reconnection.handleDisconnect(socket);
    cleanupRateLimits(socket.id);
    forgetPasswordSocket(socket.id);
  });
});

// ─── Periodic tasks ──────────────────────────────────────────────

syncEngine.startHeartbeat();
partyHandler.start();
roomManager.startGarbageCollector();
// Watch statistics (lib/rmhtube/stats.ts): a 5 s sampler over the rooms and a 60 s batched flush, off the socket path.
statsRecorder.start(() => roomManager.rooms.values());

// ─── Graceful shutdown ───────────────────────────────────────────

/** Upper bound on a chat flush during shutdown; well inside SHUTDOWN_TIMEOUT_MS. */
const FLUSH_BOUND_MS = Math.max(1_000, Math.floor(config.SHUTDOWN_TIMEOUT_MS / 2));

let shuttingDown = false;

function shutdown(signal: string): void {
  // A second signal must not re-run the flushes or arm a second exit timer.
  if (shuttingDown) return;
  shuttingDown = true;
  logger.info({ event: 'shutdown_initiated', signal });
  // io.close() disconnects every socket: those must not start grace timers
  // or write member-leave rows as if the whole room had walked out.
  roomManager.shuttingDown = true;

  io.close(() => {
    logger.info({ event: 'sockets_closed' });
  }).catch((err: unknown) => logger.error({ event: 'sockets_close_error', error: String(err) }));

  syncEngine.stopHeartbeat();
  // Heat (party-handler) and chat (chat-handler) each own a batch writer; flush
  // both before the database pool closes.
  const partyStopped = partyHandler.stop().catch(() => undefined);
  roomManager.stopGarbageCollector();
  // Flush chat now, not only once the HTTP server has drained: `httpServer.close`
  // waits for open connections, and the forced-exit timer below can fire first,
  // which would drop every buffered message. Bounded so a hung write cannot hold
  // shutdown past its budget; the close callback flushes again for stragglers.
  const chatFlushed = boundedFlush(chatHandler.flushPersistence(), FLUSH_BOUND_MS);
  // Watch statistics: stop the sampler and write what is held, bounded like the chat flush.
  const statsFlushed = boundedFlush(statsRecorder.stop(), FLUSH_BOUND_MS);

  httpServer.close(() => {
    logger.info({ event: 'http_server_closed' });
    void Promise.allSettled([
      partyStopped,
      chatFlushed,
      statsFlushed,
      boundedFlush(chatHandler.flushPersistence(), FLUSH_BOUND_MS),
    ])
      .then(() => disconnectDb())
      .catch((err: unknown) => logger.error({ event: 'shutdown_cleanup_error', error: String(err) }))
      .finally(() => process.exit(0));
  });

  setTimeout(() => {
    logger.error({ event: 'forced_shutdown', reason: 'timeout' });
    process.exit(1);
  }, config.SHUTDOWN_TIMEOUT_MS);
}

process.on('SIGINT', () => shutdown('SIGINT'));
process.on('SIGTERM', () => shutdown('SIGTERM'));

// ─── Restore rooms from DB, then start listening ─────────────────

adapterReady
  .then(() => roomManager.restoreRoomsFromDb())
  .then(() => {
    httpServer.listen(config.PORT, () => {
      logger.info({ event: 'server_started', port: config.PORT, socketPath: config.SOCKET_PATH });
    });
  })
  .catch((err) => {
    logger.error({ event: 'db_restore_failed', error: String(err) });
    // Start anyway — rooms will be loaded on-demand when users join
    httpServer.listen(config.PORT, () => {
      logger.info({ event: 'server_started', port: config.PORT, socketPath: config.SOCKET_PATH, note: 'db_restore_failed' });
    });
  });
