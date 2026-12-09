/**
 * RmhTube — Chat Handler
 *
 * Handles in-room text chat with rate limiting, sanitization,
 * ring buffer history, and DB persistence.
 *
 * Also handles: message replies, @mentions, timestamp sharing,
 * typing indicators, chat reactions, and pinned messages.
 */

import type { Server, Socket } from 'socket.io';
import { z } from 'zod';
import { nanoid } from '@/lib/toolbox/ids';
import { config } from './config';
import { logger } from './logger';
import { getPrismaClient } from './prisma-client';
import { isMemberRestricted, restrictedChatError } from '../shared/member-restrictions';
import { statsRecorder } from './stats-recorder';
import { validated } from './schemas';
import { C2S, S2C, CHAT_REMOVED_CHANNEL } from '../../lib/rmhtube/events';
import { redisSubscribe } from '../../lib/redis.server';
import { ChatSchema, ChatReactSchema, ChatPinSchema } from '../../lib/rmhtube/schemas';
import { sanitizeString } from '../../lib/rmhtube/utils';
import type { RoomManager } from './room-manager';
import { RoomSlowMode } from '../shared/room-slow-mode';
import { createBatchWriter } from '../shared/batch-writer';
import { slowModeEvents } from '../../lib/safety/slow-mode-events';
import type { ChatMessage } from './types';

const EmptySchema = z.object({}).optional();
const SLOW = slowModeEvents('tube');
const SlowSetSchema = z.object({
  seconds: z.number().int().min(0).max(300),
});

const ChatRemovedSchema = z.object({ roomId: z.string().min(1).max(64), messageId: z.string().min(1).max(64) });

interface ChatRow {
  id: string;
  roomId: string;
  userId: string;
  userName: string;
  content: string;
  createdAt: Date;
}

function logRestrictionFailure(userId: string, err: unknown): void {
  logger.error({ event: 'restriction_check_failed', userId, error: String(err) });
}

export class ChatHandler {
  // Chat is the one per-event DB write on this hub. Rows are append-only and
  // gameplay never waits on them, so they are written as one createMany per
  // second instead of one INSERT per message. If a batch is rejected (e.g. one
  // row's room insert has not landed yet) it is retried row by row, so a single
  // bad row costs one message, exactly as before.
  private chatWriter = createBatchWriter<ChatRow>({
    flushMs: 1_000,
    maxBatch: 200,
    write: async (rows) => {
      const prisma = getPrismaClient();
      try {
        await prisma.rmhTubeChatMessage.createMany({
          data: rows,
          skipDuplicates: true,
        });
      } catch {
        for (const data of rows) {
          await prisma.rmhTubeChatMessage
            .create({
              data,
            })
            .catch((err: unknown) => {
              logger.error({
                event: 'db_chat_persist_failed',
                roomId: data.roomId,
                error: String(err),
              });
            });
        }
      }
    },
    onError: (err, dropped) =>
      logger.error({
        event: 'db_chat_persist_failed',
        dropped,
        error: String(err),
      }),
  });

  /** Write any buffered chat rows now (graceful shutdown). */
  flushPersistence(): Promise<void> {
    return this.chatWriter.flush();
  }

  // S3: host-set slow mode + raid protection, enforced before a message exists.
  private slowMode = new RoomSlowMode(async (userId) => {
    const row = await getPrismaClient().user.findUnique({
      where: {
        id: userId,
      },
      select: {
        createdAt: true,
      },
    });
    return row ? row.createdAt.getTime() : null;
  });

  constructor(
    private io: Server,
    private roomManager: RoomManager,
  ) {
    // s13-06: the web tier publishes here when a moderator removes a message. Without Redis this is a no-op, and the
    // live room keeps the message until its next restart (the row is gone, so the restore no longer has it).
    redisSubscribe(CHAT_REMOVED_CHANNEL, (data) => {
      const parsed = ChatRemovedSchema.safeParse(data);
      if (parsed.success) this.removeMessage(parsed.data.roomId, parsed.data.messageId);
    });
  }

  /**
   * Drop a removed message from a running room: its buffer, reactions, pin and the quoted text of replies to it,
   * then tell every client. An unknown room is a no-op (it restores from the table, which no longer has the row).
   */
  removeMessage(roomId: string, messageId: string): boolean {
    const room = this.roomManager.rooms.get(roomId);
    if (!room) return false;
    const at = room.chat.findIndex((m) => m.id === messageId);
    if (at !== -1) room.chat.splice(at, 1);
    room.chatReactions.delete(messageId);
    for (const m of room.chat) {
      if (m.replyToId !== messageId) continue;
      m.replyToContent = null;
      m.replyToUserName = null;
      m.replyToRemoved = true;
    }
    if (room.pinnedMessage?.id === messageId) {
      room.pinnedMessage = null;
      this.roomManager.broadcastAction(room, 'MESSAGE_UNPINNED', {});
    }
    this.io.to(room.id).emit(S2C.CHAT_REMOVED, { messageId });
    return true;
  }

  handleConnection(socket: Socket): void {
    socket.on(
      C2S.ROOM_CHAT,
      validated(socket, C2S.ROOM_CHAT, ChatSchema, (s, p) => this.onChat(s, p)),
    );

    socket.on(
      SLOW.SET,
      validated(socket, SLOW.SET, SlowSetSchema, (s, p) => this.onSlowModeSet(s, p.seconds)),
    );

    socket.on(
      C2S.CHAT_TYPING,
      validated(socket, C2S.CHAT_TYPING, EmptySchema, (s) => this.onTyping(s)),
    );

    socket.on(
      C2S.CHAT_REACT,
      validated(socket, C2S.CHAT_REACT, ChatReactSchema, (s, p) => this.onChatReact(s, p)),
    );

    socket.on(
      C2S.CHAT_PIN,
      validated(socket, C2S.CHAT_PIN, ChatPinSchema, (s, p) => this.onChatPin(s, p)),
    );
  }

  // ─── Chat Message ───────────────────────────────────────────

  private async onChat(
    socket: Socket,
    payload: {
      content: string;
      replyToId?: string;
      mentions?: string[];
      timestamp?: number | null;
    },
  ): Promise<void> {
    const userId = socket.data.userId as string;
    const userName = socket.data.userName as string;
    const room = this.roomManager.getRoomForUser(userId);
    if (!room) return;

    const content = sanitizeString(payload.content, config.CHAT_MAX_LENGTH);
    if (!content) return;

    // s14-17: a member a moderator timed out of messages and chats is refused before the line is counted, kept or sent.
    if (await isMemberRestricted(getPrismaClient(), userId, 'message', (err) => logRestrictionFailure(userId, err))) {
      socket.emit(S2C.ERROR, restrictedChatError());
      return;
    }

    const verdict = await this.slowMode.check(room.id, userId, room.hostUserId === userId);
    if (!verdict.ok) {
      socket.emit(SLOW.REJECTED, {
        roomId: room.id,
        reason: verdict.reason,
        retryInMs: verdict.reason === 'cooldown' ? verdict.retryInMs : 0,
      });
      socket.emit(SLOW.STATE, this.slowMode.state(room.id));
      return;
    }

    // ── Reply resolution ──
    let replyToId: string | null = null;
    let replyToContent: string | null = null;
    let replyToUserName: string | null = null;

    if (payload.replyToId) {
      const referencedMessage = room.chat.find((m) => m.id === payload.replyToId);
      if (referencedMessage) {
        replyToId = referencedMessage.id;
        replyToContent = referencedMessage.content.slice(0, 80);
        replyToUserName = referencedMessage.userName;
      }
    }

    // ── Mentions validation ──
    let mentions: string[] = [];
    if (payload.mentions && payload.mentions.length > 0) {
      mentions = payload.mentions.filter((mentionedUserId) => room.members.has(mentionedUserId));
    }

    // ── Timestamp pass-through ──
    const timestamp: number | null = payload.timestamp ?? null;

    const now = Date.now();
    const message: ChatMessage = {
      id: nanoid(12),
      userId,
      userName,
      content,
      createdAt: now,
      replyToId,
      replyToContent,
      replyToUserName,
      mentions,
      timestamp,
    };

    // Ring buffer: trim to max history
    room.chat.push(message);
    if (room.chat.length > config.CHAT_HISTORY_LENGTH) {
      // The reactions of the lines that fall off go with them.
      for (const gone of room.chat.splice(0, room.chat.length - config.CHAT_HISTORY_LENGTH)) {
        room.chatReactions.delete(gone.id);
      }
    }

    room.lastActivityAt = now;

    this.roomManager.broadcastAction(room, 'CHAT_MESSAGE', message);
    statsRecorder.messageSent(userId);

    // Persist to DB (fire-and-forget)
    this.chatWriter.add({
      id: message.id,
      roomId: room.id,
      userId: message.userId,
      userName: message.userName,
      content: message.content,
      createdAt: new Date(message.createdAt),
    });
  }

  private onSlowModeSet(socket: Socket, seconds: number): void {
    const userId = socket.data.userId as string;
    const room = this.roomManager.getRoomForUser(userId);
    if (!room || room.hostUserId !== userId) return;
    if (this.slowMode.setCooldown(room.id, seconds) === null) return;
    this.io.to(room.id).emit(SLOW.STATE, this.slowMode.state(room.id));
  }

  // ─── Typing Indicators ─────────────────────────────────────

  private onTyping(socket: Socket): void {
    const userId = socket.data.userId as string;
    const userName = socket.data.userName as string;
    const room = this.roomManager.getRoomForUser(userId);
    if (!room) return;

    // Clear any existing typing timer for this user
    const existingTimer = room.typingTimers.get(userId);
    if (existingTimer) {
      clearTimeout(existingTimer);
    }

    // Broadcast typing indicator to other room members (not the sender)
    socket.to(room.id).emit(S2C.CHAT_TYPING_INDICATOR, {
      userId,
      userName,
    });

    // Auto-clear after 3 seconds
    const timer = setTimeout(() => {
      room.typingTimers.delete(userId);
    }, 3_000);
    room.typingTimers.set(userId, timer);
  }

  // ─── Chat Reactions ─────────────────────────────────────────

  private onChatReact(
    socket: Socket,
    payload: {
      messageId: string;
      emoji: string;
    },
  ): void {
    const userId = socket.data.userId as string;
    const room = this.roomManager.getRoomForUser(userId);
    if (!room) return;

    const { messageId, emoji } = payload;

    // Verify the message exists in the chat history
    const messageExists = room.chat.some((m) => m.id === messageId);
    if (!messageExists) return;

    // Get or create the reactions map for this message
    if (!room.chatReactions.has(messageId)) {
      room.chatReactions.set(messageId, new Map());
    }
    const messageReactions = room.chatReactions.get(messageId)!;

    // Get or create the set of users for this emoji
    if (!messageReactions.has(emoji)) {
      messageReactions.set(emoji, new Set());
    }
    const emojiUsers = messageReactions.get(emoji)!;

    // Toggle: if user already reacted with this emoji, remove; otherwise add
    if (emojiUsers.has(userId)) {
      emojiUsers.delete(userId);
      // Clean up empty sets
      if (emojiUsers.size === 0) {
        messageReactions.delete(emoji);
      }
      // Clean up empty maps
      if (messageReactions.size === 0) {
        room.chatReactions.delete(messageId);
      }
    } else {
      emojiUsers.add(userId);
      statsRecorder.reactionUsed(userId);
    }

    // Build the serialized reactions: Record<string, string[]>
    const reactions: Record<string, string[]> = {};
    const currentReactions = room.chatReactions.get(messageId);
    if (currentReactions) {
      for (const [emojiKey, userSet] of currentReactions) {
        reactions[emojiKey] = Array.from(userSet);
      }
    }

    this.roomManager.broadcastAction(room, 'CHAT_REACTION', {
      messageId,
      reactions,
    });
  }

  // ─── Pinned Messages ───────────────────────────────────────

  private onChatPin(
    socket: Socket,
    payload: {
      messageId: string | null;
    },
  ): void {
    const userId = socket.data.userId as string;
    const room = this.roomManager.getRoomForUser(userId);
    if (!room) return;

    // Host-only
    if (room.hostUserId !== userId) {
      socket.emit(S2C.ERROR, {
        code: 'NOT_HOST',
        message: 'Only the host can pin messages.',
      });
      return;
    }

    if (payload.messageId === null) {
      // Unpin
      room.pinnedMessage = null;
      this.roomManager.broadcastAction(room, 'MESSAGE_UNPINNED', {});
    } else {
      // Find the message to pin
      const message = room.chat.find((m) => m.id === payload.messageId);
      if (!message) {
        socket.emit(S2C.ERROR, {
          code: 'MESSAGE_NOT_FOUND',
          message: 'Message not found.',
        });
        return;
      }

      room.pinnedMessage = message;
      this.roomManager.broadcastAction(room, 'MESSAGE_PINNED', {
        message,
      });
    }
  }
}
