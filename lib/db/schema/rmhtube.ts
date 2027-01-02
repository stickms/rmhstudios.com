import { sql } from 'drizzle-orm';
import {
  boolean,
  foreignKey,
  index,
  integer,
  jsonb,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  text,
  timestamp,
  uniqueIndex,
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue } from './columns';
import { user } from './auth';

export const rmhTubeRoom = pgTable(
  'rmhtube_room',
  {
    id: text().notNull(),
    name: text(),
    hostId: text().notNull(),
    isPublic: boolean().notNull().default(true),
    password: text(),
    maxMembers: integer().notNull().default(20),
    allowMemberQueue: boolean().notNull().default(true),
    allowMemberSkip: boolean().notNull().default(true),
    autoPlay: boolean().notNull().default(true),
    queueVoting: boolean().notNull().default(false),
    autoSortByVotes: boolean().notNull().default(false),
    loopQueue: boolean().notNull().default(false),
    customReactions: text().array().default([]),
    waitForSlowPeers: boolean().notNull().default(true),
    scheduledFor: timestamp({ precision: 3 }),
    description: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    closedAt: timestamp({ precision: 3 }),
    moderatedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_room_pkey', columns: [t.id] }),
    index('rmhtube_room_isPublic_closedAt_idx').on(t.isPublic, t.closedAt),
    index('rmhtube_room_isPublic_scheduledFor_idx').on(t.isPublic, t.scheduledFor),
    index('rmhtube_room_hostId_idx').on(t.hostId),
    foreignKey({ name: 'rmhtube_room_hostId_fkey', columns: [t.hostId], foreignColumns: [user.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeRoomRsvp = pgTable(
  'rmhtube_room_rsvp',
  {
    roomId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    remindedAt: timestamp({ precision: 3 }),
    startedNotifiedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_room_rsvp_pkey', columns: [t.roomId, t.userId] }),
    index('rmhtube_room_rsvp_userId_idx').on(t.userId),
    foreignKey({ name: 'rmhtube_room_rsvp_roomId_fkey', columns: [t.roomId], foreignColumns: [rmhTubeRoom.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmhtube_room_rsvp_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeRoomMember = pgTable(
  'rmhtube_room_member',
  {
    id: text().notNull().$defaultFn(cuid),
    roomId: text().notNull(),
    userId: text().notNull(),
    joinedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    leftAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_room_member_pkey', columns: [t.id] }),
    index('rmhtube_room_member_userId_leftAt_idx').on(t.userId, t.leftAt),
    uniqueIndex('rmhtube_room_member_roomId_userId_key').on(t.roomId, t.userId),
    foreignKey({ name: 'rmhtube_room_member_roomId_fkey', columns: [t.roomId], foreignColumns: [rmhTubeRoom.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmhtube_room_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeChatMessage = pgTable(
  'rmhtube_chat_message',
  {
    id: text().notNull().$defaultFn(cuid),
    roomId: text().notNull(),
    userId: text().notNull(),
    userName: text().notNull(),
    content: text().notNull(),
    replyToId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_chat_message_pkey', columns: [t.id] }),
    index('rmhtube_chat_message_roomId_createdAt_idx').on(t.roomId, t.createdAt),
    index('rmhtube_chat_message_replyToId_idx').on(t.replyToId),
    foreignKey({ name: 'rmhtube_chat_message_roomId_fkey', columns: [t.roomId], foreignColumns: [rmhTubeRoom.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'rmhtube_chat_message_replyToId_fkey',
      columns: [t.replyToId],
      foreignColumns: [rmhTubeChatMessage.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeQueueItem = pgTable(
  'rmhtube_queue_item',
  {
    id: text().notNull().$defaultFn(cuid),
    roomId: text().notNull(),
    url: text().notNull(),
    mediaType: text().notNull(),
    title: text().notNull(),
    duration: integer(),
    thumbnailUrl: text(),
    addedById: text().notNull(),
    addedByName: text().notNull(),
    position: integer().notNull(),
    playedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_queue_item_pkey', columns: [t.id] }),
    index('rmhtube_queue_item_roomId_position_idx').on(t.roomId, t.position),
    foreignKey({ name: 'rmhtube_queue_item_roomId_fkey', columns: [t.roomId], foreignColumns: [rmhTubeRoom.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmhtube_queue_item_addedById_fkey', columns: [t.addedById], foreignColumns: [user.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeSubtitle = pgTable(
  'rmhtube_subtitle',
  {
    id: text().notNull().$defaultFn(cuid),
    queueItemId: text().notNull(),
    roomId: text().notNull(),
    addedById: text().notNull(),
    label: varchar({ length: 40 }).notNull(),
    lang: varchar({ length: 16 }),
    cues: jsonb().$type<JsonValue>().notNull(),
    cueCount: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_subtitle_pkey', columns: [t.id] }),
    index('rmhtube_subtitle_addedById_idx').on(t.addedById),
    uniqueIndex('rmhtube_subtitle_queueItemId_label_key').on(t.queueItemId, t.label),
    foreignKey({
      name: 'rmhtube_subtitle_queueItemId_fkey',
      columns: [t.queueItemId],
      foreignColumns: [rmhTubeQueueItem.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmhtube_subtitle_addedById_fkey', columns: [t.addedById], foreignColumns: [user.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeSubscription = pgTable(
  'rmhtube_subscription',
  {
    id: text().notNull().$defaultFn(cuid),
    subscriberId: text().notNull(),
    channelId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_subscription_pkey', columns: [t.id] }),
    index('rmhtube_subscription_channelId_idx').on(t.channelId),
    uniqueIndex('rmhtube_subscription_subscriberId_channelId_key').on(t.subscriberId, t.channelId),
    foreignKey({ name: 'rmhtube_subscription_subscriberId_fkey', columns: [t.subscriberId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmhtube_subscription_channelId_fkey', columns: [t.channelId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeUserStats = pgTable(
  'rmhtube_user_stats',
  {
    userId: text().notNull(),
    totalWatchTimeMinutes: integer().notNull().default(0),
    videosWatched: integer().notNull().default(0),
    roomsCreated: integer().notNull().default(0),
    roomsJoined: integer().notNull().default(0),
    messagesSent: integer().notNull().default(0),
    reactionsUsed: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    paused: boolean().notNull().default(false),
    pausedAt: timestamp({ precision: 3 }),
    clearedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_user_stats_pkey', columns: [t.userId] }),
    foreignKey({ name: 'rmhtube_user_stats_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeWatchDay = pgTable(
  'rmhtube_watch_day',
  {
    userId: text().notNull(),
    day: text().notNull(),
    minutes: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_watch_day_pkey', columns: [t.userId, t.day] }),
    foreignKey({ name: 'rmhtube_watch_day_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const playlist = pgTable(
  'playlist',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    name: varchar({ length: 100 }).notNull(),
    kind: varchar({ length: 16 }).notNull().default('video'),
    itemCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'playlist_pkey', columns: [t.id] }),
    index('playlist_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    foreignKey({ name: 'playlist_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const playlistCollaborator = pgTable(
  'playlist_collaborator',
  {
    id: text().notNull().$defaultFn(cuid),
    playlistId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'playlist_collaborator_pkey', columns: [t.id] }),
    index('playlist_collaborator_userId_idx').on(t.userId),
    uniqueIndex('playlist_collaborator_playlistId_userId_key').on(t.playlistId, t.userId),
    foreignKey({
      name: 'playlist_collaborator_playlistId_fkey',
      columns: [t.playlistId],
      foreignColumns: [playlist.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'playlist_collaborator_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const playlistItem = pgTable(
  'playlist_item',
  {
    id: text().notNull().$defaultFn(cuid),
    playlistId: text().notNull(),
    position: integer().notNull().default(0),
    externalId: varchar({ length: 255 }).notNull(),
    title: varchar({ length: 300 }).notNull(),
    subtitle: varchar({ length: 300 }),
    thumbnail: varchar({ length: 500 }),
    url: varchar({ length: 1000 }),
    durationMs: integer(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'playlist_item_pkey', columns: [t.id] }),
    index('playlist_item_playlistId_position_idx').on(t.playlistId, t.position),
    foreignKey({ name: 'playlist_item_playlistId_fkey', columns: [t.playlistId], foreignColumns: [playlist.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeTimedComment = pgTable(
  'rmhtube_timed_comment',
  {
    id: text().notNull().$defaultFn(cuid),
    mediaUrl: varchar({ length: 1024 }).notNull(),
    userId: text().notNull(),
    atSec: integer().notNull(),
    body: varchar({ length: 200 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_timed_comment_pkey', columns: [t.id] }),
    index('rmhtube_timed_comment_mediaUrl_atSec_idx').on(t.mediaUrl, t.atSec),
    index('rmhtube_timed_comment_userId_idx').on(t.userId),
    foreignKey({ name: 'rmhtube_timed_comment_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeWatchLater = pgTable(
  'rmhtube_watch_later',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    url: varchar({ length: 1024 }).notNull(),
    title: varchar({ length: 256 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_watch_later_pkey', columns: [t.id] }),
    index('rmhtube_watch_later_userId_createdAt_idx').on(t.userId, t.createdAt),
    uniqueIndex('rmhtube_watch_later_userId_url_key').on(t.userId, t.url),
    foreignKey({ name: 'rmhtube_watch_later_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTubeHeatBucket = pgTable(
  'rmhtube_heat_bucket',
  {
    mediaUrl: varchar({ length: 1024 }).notNull(),
    bucket: integer().notNull(),
    count: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'rmhtube_heat_bucket_pkey', columns: [t.mediaUrl, t.bucket] })],
);

export const rmhTubeCommentaryTrack = pgTable(
  'rmhtube_commentary_track',
  {
    id: text().notNull().$defaultFn(cuid),
    mediaUrl: varchar({ length: 1024 }).notNull(),
    userId: text().notNull(),
    title: varchar({ length: 80 }).notNull(),
    lines: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtube_commentary_track_pkey', columns: [t.id] }),
    index('rmhtube_commentary_track_mediaUrl_createdAt_idx').on(t.mediaUrl, t.createdAt),
    index('rmhtube_commentary_track_userId_idx').on(t.userId),
    foreignKey({ name: 'rmhtube_commentary_track_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
