/**
 * RMHbox — Chat Handler
 *
 * In-lobby text chat with rate limiting, sanitization,
 * and ring buffer chat history management.
 *
 * Reference: docs/rmhbox/design-spec/core.md §6 (chat)
 * Implementation: docs/rmhbox/implementation/phase-2.md §6
 */

import { Server, Socket } from 'socket.io';
import { nanoid } from '@/lib/toolbox/ids';
import { LobbyManager } from './lobby-manager';
import { config } from './config';
import { logger } from './logger';
import { getPrismaClient } from './prisma-client';
import { isMemberRestricted, restrictedChatError } from '../shared/member-restrictions';
import { sanitizeString } from '../../lib/rmhbox/utils';
import { S2C } from '../../lib/rmhbox/events';
import { ChatSchema, validated } from './schemas';
import type { ChatMessage } from '../../lib/rmhbox/types';

export class ChatHandler {
  private readonly io: Server;
  private readonly lobbyManager: LobbyManager;

  constructor(io: Server, lobbyManager: LobbyManager) {
    this.io = io;
    this.lobbyManager = lobbyManager;
  }

  handleConnection(socket: Socket): void {
    socket.on(
      'rmhbox:lobby:chat',
      validated(socket, 'rmhbox:lobby:chat', ChatSchema, (s, d) => this.onChat(s, d)),
    );
  }

  private async onChat(
    socket: Socket,
    payload: {
      lobbyId: string;
      content: string;
    },
  ): Promise<void> {
    const userId = socket.data.userId as string;
    const userName = socket.data.userName as string;

    const lobby = this.lobbyManager.getLobbyByUserId(userId);
    if (!lobby) {
      socket.emit(S2C.ERROR, {
        code: 'NOT_IN_LOBBY',
        message: 'You are not in a lobby.',
      });
      return;
    }

    // Validate user is in the lobby (player or spectator)
    if (!lobby.players.has(userId) && !lobby.spectators.has(userId)) {
      socket.emit(S2C.ERROR, {
        code: 'NOT_IN_LOBBY',
        message: 'You are not in this lobby.',
      });
      return;
    }

    // Sanitize content
    const content = sanitizeString(payload.content, config.CHAT_MAX_LENGTH);
    if (content.length === 0) return;

    // s14-17: a member a moderator timed out of messages and chats is refused before the line is kept or sent.
    const restricted = await isMemberRestricted(getPrismaClient(), userId, 'message', (err) =>
      logger.error({ event: 'restriction_check_failed', userId, error: String(err) }),
    );
    if (restricted) {
      socket.emit(S2C.ERROR, restrictedChatError());
      return;
    }

    const chatMsg: ChatMessage = {
      id: nanoid(),
      userId,
      userName,
      content,
      timestamp: Date.now(),
      type: 'user',
    };

    // Add to chat history (ring buffer)
    lobby.chat.push(chatMsg);
    if (lobby.chat.length > config.CHAT_HISTORY_LENGTH) {
      lobby.chat.splice(0, lobby.chat.length - config.CHAT_HISTORY_LENGTH);
    }

    // Broadcast to all lobby members
    this.lobbyManager.broadcastAction(lobby.id, {
      type: 'CHAT_MESSAGE',
      payload: chatMsg,
    });

    lobby.lastActivityAt = Date.now();

    logger.debug({
      event: 'chat_message',
      lobbyId: lobby.id,
      userId,
      contentLength: content.length,
    });
  }
}
