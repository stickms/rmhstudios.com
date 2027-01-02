import { sql } from 'drizzle-orm';
import {
  bigserial,
  boolean,
  doublePrecision,
  foreignKey,
  index,
  integer,
  jsonb,
  pgEnum,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  smallint,
  text,
  timestamp,
  uniqueIndex,
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue, uuidv7 } from './columns';
import { user } from './auth';
import { community } from './social';

export const notificationTypeEnum = pgEnum('NotificationType', [
  'LIKE',
  'COMMENT',
  'REPLY',
  'FOLLOW',
  'MENTION',
  'REPOST',
  'SYSTEM',
]);

export type NotificationType = (typeof notificationTypeEnum.enumValues)[number];

export const callStatusEnum = pgEnum('CallStatus', [
  'RINGING',
  'CONNECTED',
  'ENDED',
  'MISSED',
  'DECLINED',
  'CANCELLED',
  'BUSY',
  'FAILED',
]);

export type CallStatus = (typeof callStatusEnum.enumValues)[number];

export const groupCallOriginEnum = pgEnum('GroupCallOrigin', ['ADHOC', 'COMMUNITY', 'PARTY', 'PROFILE']);

export type GroupCallOrigin = (typeof groupCallOriginEnum.enumValues)[number];

export const groupCallStatusEnum = pgEnum('GroupCallStatus', [
  'RINGING',
  'ACTIVE',
  'ENDED',
  'MISSED',
  'DECLINED',
  'FAILED',
  'SCHEDULED',
]);

export type GroupCallStatus = (typeof groupCallStatusEnum.enumValues)[number];

export const groupCallParticipantStatusEnum = pgEnum('GroupCallParticipantStatus', [
  'INVITED',
  'JOINED',
  'LEFT',
  'DECLINED',
  'MISSED',
  'FAILED',
]);

export type GroupCallParticipantStatus = (typeof groupCallParticipantStatusEnum.enumValues)[number];

export const chat = pgTable(
  'chat',
  {
    id: text().notNull().$defaultFn(cuid),
    kind: varchar({ length: 8 }).notNull(),
    dmKey: varchar({ length: 80 }),
    name: varchar({ length: 60 }),
    ownerId: text(),
    lastMessageAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    disappearAfterSec: integer(),
    themeKey: varchar({ length: 24 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_pkey', columns: [t.id] }),
    uniqueIndex('chat_dmKey_key').on(t.dmKey),
    index('chat_ownerId_idx').on(t.ownerId),
    foreignKey({ name: 'chat_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const scheduledChatMessage = pgTable(
  'scheduled_chat_message',
  {
    id: text().notNull().$defaultFn(cuid),
    chatId: text().notNull(),
    senderId: text().notNull(),
    content: varchar({ length: 2000 }).notNull(),
    gifUrl: text(),
    gifAlt: varchar({ length: 1000 }),
    imageUrls: text().array().default([]),
    imageAlts: text().array().default([]),
    sendAt: timestamp({ precision: 3 }).notNull(),
    status: varchar({ length: 10 }).notNull().default('pending'),
    failCode: varchar({ length: 24 }),
    attempts: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'scheduled_chat_message_pkey', columns: [t.id] }),
    index('scheduled_chat_message_status_sendAt_idx').on(t.status, t.sendAt),
    index('scheduled_chat_message_senderId_chatId_idx').on(t.senderId, t.chatId),
    foreignKey({ name: 'scheduled_chat_message_chatId_fkey', columns: [t.chatId], foreignColumns: [chat.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'scheduled_chat_message_senderId_fkey', columns: [t.senderId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatMember = pgTable(
  'chat_member',
  {
    id: text().notNull().$defaultFn(cuid),
    chatId: text().notNull(),
    userId: text().notNull(),
    slot: smallint(),
    lastReadAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    joinedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    joinedViaInviteId: text(),
    role: varchar({ length: 8 }).notNull().default('member'),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_member_pkey', columns: [t.id] }),
    index('chat_member_userId_idx').on(t.userId),
    uniqueIndex('chat_member_chatId_userId_key').on(t.chatId, t.userId),
    foreignKey({ name: 'chat_member_chatId_fkey', columns: [t.chatId], foreignColumns: [chat.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'chat_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatMessage = pgTable(
  'chat_message',
  {
    id: text().notNull().$defaultFn(cuid),
    chatId: text().notNull(),
    senderId: text().notNull(),
    content: varchar({ length: 2000 }).notNull(),
    gifUrl: text(),
    gifAlt: varchar({ length: 1000 }),
    imageUrls: text().array().default([]),
    imageAlts: text().array().default([]),
    altsEditedAt: timestamp({ precision: 3 }),
    pollQuestion: varchar({ length: 300 }),
    pollOptions: text().array().default([]),
    read: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    editedAt: timestamp({ precision: 3 }),
    deletedAt: timestamp({ precision: 3 }),
    deletedBy: varchar({ length: 12 }),
    audioUrl: varchar({ length: 500 }),
    audioDurationMs: integer(),
    audioPeaks: doublePrecision().array().default([]),
    kind: varchar({ length: 16 }).notNull().default('text'),
    meta: jsonb().$type<JsonValue>(),
    expiresAt: timestamp({ precision: 3 }),
    attachFlags: integer().notNull().default(0),
    forwardCount: integer().notNull().default(0),
    threadParentId: text(),
    replyCount: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_message_pkey', columns: [t.id] }),
    index('chat_message_chatId_createdAt_idx').on(t.chatId, t.createdAt),
    index('chat_message_senderId_idx').on(t.senderId),
    index('chat_message_chatId_attachFlags_createdAt_idx').on(t.chatId, t.attachFlags, t.createdAt),
    index('chat_message_threadParentId_createdAt_idx').on(t.threadParentId, t.createdAt),
    index('chat_message_expiresAt_idx').on(t.expiresAt),
    index('chat_message_chatId_read_senderId_idx').on(t.chatId, t.read, t.senderId),
    foreignKey({ name: 'chat_message_chatId_fkey', columns: [t.chatId], foreignColumns: [chat.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'chat_message_senderId_fkey', columns: [t.senderId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'chat_message_threadParentId_fkey',
      columns: [t.threadParentId],
      foreignColumns: [chatMessage.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatMessageEdit = pgTable(
  'chat_message_edit',
  {
    id: text().notNull().$defaultFn(cuid),
    messageId: text().notNull(),
    content: varchar({ length: 2000 }).notNull(),
    replacedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_message_edit_pkey', columns: [t.id] }),
    index('chat_message_edit_messageId_replacedAt_idx').on(t.messageId, t.replacedAt),
    foreignKey({ name: 'chat_message_edit_messageId_fkey', columns: [t.messageId], foreignColumns: [chatMessage.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatMention = pgTable(
  'chat_mention',
  {
    messageId: text().notNull(),
    chatId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_mention_pkey', columns: [t.messageId, t.userId] }),
    index('chat_mention_userId_chatId_createdAt_idx').on(t.userId, t.chatId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'chat_mention_messageId_fkey', columns: [t.messageId], foreignColumns: [chatMessage.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'chat_mention_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatMessageReaction = pgTable(
  'chat_message_reaction',
  {
    id: text().notNull().$defaultFn(cuid),
    messageId: text().notNull(),
    userId: text().notNull(),
    emoji: varchar({ length: 32 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_message_reaction_pkey', columns: [t.id] }),
    uniqueIndex('chat_message_reaction_messageId_userId_emoji_key').on(t.messageId, t.userId, t.emoji),
    foreignKey({
      name: 'chat_message_reaction_messageId_fkey',
      columns: [t.messageId],
      foreignColumns: [chatMessage.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'chat_message_reaction_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatPollVote = pgTable(
  'chat_poll_vote',
  {
    id: text().notNull().$defaultFn(cuid),
    messageId: text().notNull(),
    userId: text().notNull(),
    optionIdx: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_poll_vote_pkey', columns: [t.id] }),
    uniqueIndex('chat_poll_vote_messageId_userId_key').on(t.messageId, t.userId),
    foreignKey({ name: 'chat_poll_vote_messageId_fkey', columns: [t.messageId], foreignColumns: [chatMessage.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'chat_poll_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const notification = pgTable(
  'notification',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    actorId: text(),
    type: notificationTypeEnum().notNull(),
    entityType: varchar({ length: 32 }),
    entityId: varchar({ length: 64 }),
    preview: varchar({ length: 280 }),
    previewKey: varchar({ length: 64 }),
    previewParams: jsonb().$type<JsonValue>(),
    link: varchar({ length: 500 }),
    read: boolean().notNull().default(false),
    groupKey: varchar({ length: 80 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'notification_pkey', columns: [t.id] }),
    index('notification_userId_read_createdAt_idx').on(t.userId, t.read, t.createdAt.desc().nullsFirst()),
    index('notification_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('notification_userId_groupKey_idx').on(t.userId, t.groupKey),
    index('notification_userId_read_type_entityId_idx').on(t.userId, t.read, t.type, t.entityId),
    index('notification_userId_type_createdAt_idx').on(t.userId, t.type, t.createdAt.desc().nullsFirst()),
    index('notification_actorId_idx').on(t.actorId),
    foreignKey({ name: 'notification_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'notification_actorId_fkey', columns: [t.actorId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const callMute = pgTable(
  'call_mute',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    mutedUserId: text().notNull(),
    until: timestamp({ precision: 3 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'call_mute_pkey', columns: [t.id] }),
    index('call_mute_userId_until_idx').on(t.userId, t.until),
    index('call_mute_mutedUserId_idx').on(t.mutedUserId),
    uniqueIndex('call_mute_userId_mutedUserId_key').on(t.userId, t.mutedUserId),
    foreignKey({ name: 'call_mute_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'call_mute_mutedUserId_fkey', columns: [t.mutedUserId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const reminder = pgTable(
  'reminder',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    kind: varchar({ length: 24 }).notNull(),
    targetId: varchar({ length: 128 }).notNull(),
    label: varchar({ length: 140 }).notNull(),
    url: varchar({ length: 512 }).notNull(),
    note: varchar({ length: 140 }),
    remindAt: timestamp({ precision: 3 }).notNull(),
    firedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'reminder_pkey', columns: [t.id] }),
    index('reminder_remindAt_firedAt_idx').on(t.remindAt, t.firedAt),
    index('reminder_userId_firedAt_remindAt_idx').on(t.userId, t.firedAt, t.remindAt),
    uniqueIndex('reminder_userId_kind_targetId_key').on(t.userId, t.kind, t.targetId),
    foreignKey({ name: 'reminder_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const call = pgTable(
  'call',
  {
    id: text().notNull().$defaultFn(cuid),
    callerId: text().notNull(),
    calleeId: text().notNull(),
    conversationId: text(),
    status: callStatusEnum().notNull().default('RINGING'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    connectedAt: timestamp({ precision: 3 }),
    endedAt: timestamp({ precision: 3 }),
    durationSec: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'call_pkey', columns: [t.id] }),
    index('call_calleeId_createdAt_idx').on(t.calleeId, t.createdAt.desc().nullsFirst()),
    index('call_callerId_createdAt_idx').on(t.callerId, t.createdAt.desc().nullsFirst()),
    index('call_conversationId_createdAt_idx').on(t.conversationId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'call_callerId_fkey', columns: [t.callerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'call_calleeId_fkey', columns: [t.calleeId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const directMessageHide = pgTable(
  'direct_message_hide',
  {
    messageId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'direct_message_hide_pkey', columns: [t.messageId, t.userId] }),
    index('direct_message_hide_userId_idx').on(t.userId),
    foreignKey({ name: 'direct_message_hide_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const heldNotification = pgTable(
  'held_notification',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    category: varchar({ length: 40 }).notNull(),
    channel: varchar({ length: 10 }).notNull(),
    payload: jsonb().$type<JsonValue>().notNull(),
    dedupeKey: varchar({ length: 160 }),
    heldAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    flushedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'held_notification_pkey', columns: [t.id] }),
    index('held_notification_userId_flushedAt_heldAt_idx').on(t.userId, t.flushedAt, t.heldAt),
    foreignKey({ name: 'held_notification_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const conversationPref = pgTable(
  'conversation_pref',
  {
    userId: text().notNull(),
    scopeKey: varchar({ length: 80 }).notNull(),
    muteUntil: timestamp({ precision: 3 }),
    mentionsOnly: boolean().notNull().default(false),
    pinned: boolean().notNull().default(false),
    hideReceipts: boolean().notNull().default(false),
    hideTyping: boolean().notNull().default(false),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'conversation_pref_pkey', columns: [t.userId, t.scopeKey] }),
    index('conversation_pref_userId_pinned_idx').on(t.userId, t.pinned),
    foreignKey({ name: 'conversation_pref_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const groupCall = pgTable(
  'group_call',
  {
    id: text().notNull().$defaultFn(uuidv7),
    hostId: text().notNull(),
    origin: groupCallOriginEnum().notNull(),
    communityId: text(),
    partyId: varchar({ length: 64 }),
    conversationId: text(),
    status: groupCallStatusEnum().notNull().default('RINGING'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    startedAt: timestamp({ precision: 3 }),
    endedAt: timestamp({ precision: 3 }),
    peakParticipants: integer().notNull().default(0),
    title: varchar({ length: 120 }),
    scheduledAt: timestamp({ precision: 3 }),
    pinned: jsonb().$type<JsonValue>(),
    recordChat: boolean().notNull().default(true),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'group_call_pkey', columns: [t.id] }),
    index('group_call_hostId_createdAt_idx').on(t.hostId, t.createdAt.desc().nullsFirst()),
    index('group_call_conversationId_createdAt_idx').on(t.conversationId, t.createdAt.desc().nullsFirst()),
    index('group_call_communityId_status_idx').on(t.communityId, t.status),
    index('group_call_partyId_status_idx').on(t.partyId, t.status),
    index('group_call_status_createdAt_idx').on(t.status, t.createdAt.desc().nullsFirst()),
    index('group_call_status_startedAt_idx').on(t.status, t.startedAt.desc().nullsFirst()),
    foreignKey({ name: 'group_call_hostId_fkey', columns: [t.hostId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'group_call_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const groupCallMessage = pgTable(
  'group_call_message',
  {
    id: text().notNull().$defaultFn(uuidv7),
    callId: text().notNull(),
    userId: text().notNull(),
    body: varchar({ length: 500 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'group_call_message_pkey', columns: [t.id] }),
    index('group_call_message_callId_createdAt_idx').on(t.callId, t.createdAt),
    foreignKey({ name: 'group_call_message_callId_fkey', columns: [t.callId], foreignColumns: [groupCall.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'group_call_message_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const groupCallParticipant = pgTable(
  'group_call_participant',
  {
    id: bigserial({ mode: 'bigint' }),
    callId: text().notNull(),
    userId: text().notNull(),
    status: groupCallParticipantStatusEnum().notNull().default('INVITED'),
    invitedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    joinedAt: timestamp({ precision: 3 }),
    leftAt: timestamp({ precision: 3 }),
    durationSec: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'group_call_participant_pkey', columns: [t.id] }),
    index('group_call_participant_userId_invitedAt_idx').on(t.userId, t.invitedAt.desc().nullsFirst()),
    uniqueIndex('group_call_participant_callId_userId_key').on(t.callId, t.userId),
    foreignKey({ name: 'group_call_participant_callId_fkey', columns: [t.callId], foreignColumns: [groupCall.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'group_call_participant_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatFolder = pgTable(
  'chat_folder',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    name: varchar({ length: 40 }).notNull(),
    position: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_folder_pkey', columns: [t.id] }),
    index('chat_folder_userId_position_idx').on(t.userId, t.position),
    foreignKey({ name: 'chat_folder_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatFolderItem = pgTable(
  'chat_folder_item',
  {
    folderId: text().notNull(),
    scopeKey: varchar({ length: 80 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_folder_item_pkey', columns: [t.folderId, t.scopeKey] }),
    foreignKey({ name: 'chat_folder_item_folderId_fkey', columns: [t.folderId], foreignColumns: [chatFolder.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatPin = pgTable(
  'chat_pin',
  {
    id: text().notNull().$defaultFn(cuid),
    scopeKey: varchar({ length: 80 }).notNull(),
    messageId: varchar({ length: 40 }).notNull(),
    pinnedById: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_pin_pkey', columns: [t.id] }),
    index('chat_pin_scopeKey_createdAt_idx').on(t.scopeKey, t.createdAt.desc().nullsFirst()),
    index('chat_pin_messageId_idx').on(t.messageId),
    uniqueIndex('chat_pin_scopeKey_messageId_key').on(t.scopeKey, t.messageId),
    foreignKey({ name: 'chat_pin_pinnedById_fkey', columns: [t.pinnedById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const availabilityPoll = pgTable(
  'availability_poll',
  {
    id: text().notNull().$defaultFn(cuid),
    creatorId: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    description: varchar({ length: 500 }).notNull().default(''),
    tz: varchar({ length: 64 }).notNull(),
    firstDay: varchar({ length: 10 }).notNull(),
    days: integer().notNull(),
    dayStartHour: integer().notNull(),
    dayEndHour: integer().notNull(),
    slotMin: integer().notNull(),
    communityId: varchar({ length: 40 }),
    groupChatId: varchar({ length: 40 }),
    lockedStartMin: integer(),
    lockedEndMin: integer(),
    lockedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'availability_poll_pkey', columns: [t.id] }),
    index('availability_poll_creatorId_createdAt_idx').on(t.creatorId, t.createdAt.desc().nullsFirst()),
    index('availability_poll_communityId_idx').on(t.communityId),
    index('availability_poll_groupChatId_idx').on(t.groupChatId),
    foreignKey({ name: 'availability_poll_creatorId_fkey', columns: [t.creatorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const availabilityPollResponse = pgTable(
  'availability_poll_response',
  {
    id: text().notNull().$defaultFn(cuid),
    pollId: text().notNull(),
    userId: text().notNull(),
    answers: varchar({ length: 720 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'availability_poll_response_pkey', columns: [t.id] }),
    index('availability_poll_response_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    uniqueIndex('availability_poll_response_pollId_userId_key').on(t.pollId, t.userId),
    foreignKey({
      name: 'availability_poll_response_pollId_fkey',
      columns: [t.pollId],
      foreignColumns: [availabilityPoll.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'availability_poll_response_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const availabilityPollInvitee = pgTable(
  'availability_poll_invitee',
  {
    id: text().notNull().$defaultFn(cuid),
    pollId: text().notNull(),
    userId: text().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'availability_poll_invitee_pkey', columns: [t.id] }),
    index('availability_poll_invitee_userId_idx').on(t.userId),
    uniqueIndex('availability_poll_invitee_pollId_userId_key').on(t.pollId, t.userId),
    foreignKey({
      name: 'availability_poll_invitee_pollId_fkey',
      columns: [t.pollId],
      foreignColumns: [availabilityPoll.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'availability_poll_invitee_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const officeHoursConfig = pgTable(
  'office_hours_config',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    title: varchar({ length: 80 }).notNull().default(''),
    blurb: varchar({ length: 300 }).notNull().default(''),
    tz: varchar({ length: 64 }).notNull(),
    slotMin: integer().notNull().default(30),
    maxPerWeek: integer(),
    enabled: boolean().notNull().default(true),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'office_hours_config_pkey', columns: [t.id] }),
    uniqueIndex('office_hours_config_userId_key').on(t.userId),
    foreignKey({ name: 'office_hours_config_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const officeHoursWindow = pgTable(
  'office_hours_window',
  {
    id: text().notNull().$defaultFn(cuid),
    configId: text().notNull(),
    weekday: integer().notNull(),
    startMinute: integer().notNull(),
    endMinute: integer().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'office_hours_window_pkey', columns: [t.id] }),
    index('office_hours_window_configId_idx').on(t.configId),
    foreignKey({
      name: 'office_hours_window_configId_fkey',
      columns: [t.configId],
      foreignColumns: [officeHoursConfig.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const calendarFeed = pgTable(
  'calendar_feed',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    token: varchar({ length: 64 }).notNull(),
    enabled: boolean().notNull().default(true),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    rotatedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'calendar_feed_pkey', columns: [t.id] }),
    uniqueIndex('calendar_feed_userId_key').on(t.userId),
    uniqueIndex('calendar_feed_token_key').on(t.token),
    foreignKey({ name: 'calendar_feed_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const messageRequest = pgTable(
  'message_request',
  {
    id: text().notNull().$defaultFn(cuid),
    chatId: text().notNull(),
    senderId: text().notNull(),
    recipientId: text().notNull(),
    status: varchar({ length: 10 }).notNull().default('pending'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    decidedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'message_request_pkey', columns: [t.id] }),
    uniqueIndex('message_request_chatId_key').on(t.chatId),
    index('message_request_recipientId_status_createdAt_idx').on(
      t.recipientId,
      t.status,
      t.createdAt.desc().nullsFirst(),
    ),
    index('message_request_senderId_recipientId_decidedAt_idx').on(t.senderId, t.recipientId, t.decidedAt),
    foreignKey({ name: 'message_request_chatId_fkey', columns: [t.chatId], foreignColumns: [chat.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'message_request_senderId_fkey', columns: [t.senderId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'message_request_recipientId_fkey', columns: [t.recipientId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const savedReply = pgTable(
  'saved_reply',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    title: varchar({ length: 60 }).notNull(),
    body: varchar({ length: 2000 }).notNull(),
    position: integer().notNull(),
    useCount: integer().notNull().default(0),
    lastUsedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'saved_reply_pkey', columns: [t.id] }),
    index('saved_reply_userId_position_idx').on(t.userId, t.position),
    foreignKey({ name: 'saved_reply_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatInvite = pgTable(
  'chat_invite',
  {
    id: text().notNull().$defaultFn(cuid),
    chatId: text().notNull(),
    createdById: text().notNull(),
    code: varchar({ length: 16 }).notNull(),
    maxUses: integer(),
    uses: integer().notNull().default(0),
    expiresAt: timestamp({ precision: 3 }),
    revokedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_invite_pkey', columns: [t.id] }),
    uniqueIndex('chat_invite_code_key').on(t.code),
    index('chat_invite_chatId_revokedAt_idx').on(t.chatId, t.revokedAt),
    index('chat_invite_createdById_idx').on(t.createdById),
    foreignKey({ name: 'chat_invite_chatId_fkey', columns: [t.chatId], foreignColumns: [chat.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'chat_invite_createdById_fkey', columns: [t.createdById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chatRemoval = pgTable(
  'chat_removal',
  {
    chatId: text().notNull(),
    userId: text().notNull(),
    removedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chat_removal_pkey', columns: [t.chatId, t.userId] }),
    index('chat_removal_userId_idx').on(t.userId),
    foreignKey({ name: 'chat_removal_chatId_fkey', columns: [t.chatId], foreignColumns: [chat.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const awayMessage = pgTable(
  'away_message',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    body: varchar({ length: 300 }).notNull(),
    startsAt: timestamp({ precision: 3 }).notNull(),
    endsAt: timestamp({ precision: 3 }).notNull(),
    tz: varchar({ length: 64 }).notNull(),
    showOnProfile: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'away_message_pkey', columns: [t.id] }),
    uniqueIndex('away_message_userId_key').on(t.userId),
    foreignKey({ name: 'away_message_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const awayReplySent = pgTable(
  'away_reply_sent',
  {
    awayId: text().notNull(),
    chatId: text().notNull(),
    sentAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'away_reply_sent_pkey', columns: [t.awayId, t.chatId] }),
    index('away_reply_sent_chatId_idx').on(t.chatId),
    foreignKey({ name: 'away_reply_sent_awayId_fkey', columns: [t.awayId], foreignColumns: [awayMessage.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
