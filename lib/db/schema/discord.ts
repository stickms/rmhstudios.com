import { sql } from 'drizzle-orm';
import {
  boolean,
  doublePrecision,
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

export const discordActivityChannel = pgTable(
  'discord_activity_channel',
  {
    id: text().notNull().$defaultFn(cuid),
    guildId: text().notNull(),
    channelId: text().notNull(),
    activity: text().notNull(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    recapDateKey: text(),
    recapDueAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_activity_channel_pkey', columns: [t.id] }),
    index('idx_discord_activity_recap_due').on(t.recapDueAt),
    uniqueIndex('discord_activity_channel_guildId_activity_key').on(t.guildId, t.activity),
  ],
);

export const discordDailyParticipant = pgTable(
  'discord_daily_participant',
  {
    id: text().notNull().$defaultFn(cuid),
    discordId: text().notNull(),
    guildId: text().notNull(),
    dateKey: text().notNull(),
    username: text().notNull(),
    status: text().notNull().default('playing'),
    moves: integer(),
    ratingEmoji: text(),
    ratingLabel: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_daily_participant_pkey', columns: [t.id] }),
    index('idx_discord_daily_participant_guild_date').on(t.guildId, t.dateKey),
    index('idx_discord_daily_participant_user_date').on(t.discordId, t.dateKey),
    uniqueIndex('discord_daily_participant_discordId_guildId_dateKey_key').on(t.discordId, t.guildId, t.dateKey),
  ],
);

export const discordDailyProgress = pgTable(
  'discord_daily_progress',
  {
    id: text().notNull().$defaultFn(cuid),
    discordId: text().notNull(),
    dateKey: text().notNull(),
    gridJson: text().notNull(),
    moves: integer().notNull().default(0),
    completed: boolean().notNull().default(false),
    ratingLabel: text(),
    ratingEmoji: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_daily_progress_pkey', columns: [t.id] }),
    uniqueIndex('discord_daily_progress_discordId_dateKey_key').on(t.discordId, t.dateKey),
  ],
);

export const discordChatSession = pgTable(
  'discord_chat_session',
  {
    discordUserId: text().notNull(),
    username: text().notNull(),
    history: jsonb().$type<JsonValue>().notNull(),
    lastMessageId: text(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'discord_chat_session_pkey', columns: [t.discordUserId] })],
);

export const discordAlexChannelMemory = pgTable(
  'discord_alex_channel_memory',
  {
    channelId: text().notNull(),
    guildId: text().notNull(),
    messages: jsonb().$type<JsonValue>().notNull(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'discord_alex_channel_memory_pkey', columns: [t.channelId] })],
);

export const discordAlexPet = pgTable(
  'discord_alex_pet',
  {
    guildId: text().notNull(),
    name: text().notNull().default('Alex'),
    generation: integer().notNull().default(1),
    bornAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    hunger: doublePrecision().notNull().default(80),
    happiness: doublePrecision().notNull().default(80),
    energy: doublePrecision().notNull().default(90),
    hygiene: doublePrecision().notNull().default(90),
    health: doublePrecision().notNull().default(100),
    intelligence: doublePrecision().notNull().default(0),
    alive: boolean().notNull().default(true),
    lifeStage: text().notNull().default('infant'),
    career: text(),
    statsUpdatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastInteractionAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastChannelId: text(),
    lastFedAt: timestamp({ precision: 3 }),
    lastPlayedAt: timestamp({ precision: 3 }),
    lastCleanedAt: timestamp({ precision: 3 }),
    lastSleptAt: timestamp({ precision: 3 }),
    lastStudiedAt: timestamp({ precision: 3 }),
    lastChatAt: timestamp({ precision: 3 }),
    lastCareAlertAt: timestamp({ precision: 3 }),
    lastAmbientAt: timestamp({ precision: 3 }),
    diedAt: timestamp({ precision: 3 }),
    introSentAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'discord_alex_pet_pkey', columns: [t.guildId] })],
);

export const discordAlexGuild = pgTable(
  'discord_alex_guild',
  {
    guildId: text().notNull(),
    lastChannelId: text(),
    introSentAt: timestamp({ precision: 3 }),
    messageLevel: text().notNull().default('all'),
    customPrompt: text(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'discord_alex_guild_pkey', columns: [t.guildId] })],
);

export const discordAlexCaretaker = pgTable(
  'discord_alex_caretaker',
  {
    guildId: text().notNull(),
    userId: text().notNull(),
    username: text().notNull(),
    avatarHash: text(),
    feeds: integer().notNull().default(0),
    plays: integer().notNull().default(0),
    cleans: integer().notNull().default(0),
    naps: integer().notNull().default(0),
    talks: integer().notNull().default(0),
    studies: integer().notNull().default(0),
    interactions: integer().notNull().default(0),
    points: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_alex_caretaker_pkey', columns: [t.guildId, t.userId] }),
    index('discord_alex_caretaker_guildId_points_idx').on(t.guildId, t.points),
  ],
);

export const discordWatchVoiceSession = pgTable(
  'discord_watch_voice_session',
  {
    id: text().notNull().$defaultFn(cuid),
    discordId: text().notNull(),
    guildId: text().notNull(),
    channelId: text().notNull(),
    channelName: text(),
    joinedAt: timestamp({ precision: 3 }).notNull(),
    leftAt: timestamp({ precision: 3 }),
    endedReason: text(),
    durationSec: integer().notNull().default(0),
    mutedSec: integer().notNull().default(0),
    deafenedSec: integer().notNull().default(0),
    streamingSec: integer().notNull().default(0),
    videoSec: integer().notNull().default(0),
    aloneSec: integer().notNull().default(0),
    selfMute: boolean().notNull().default(false),
    selfDeaf: boolean().notNull().default(false),
    streaming: boolean().notNull().default(false),
    video: boolean().notNull().default(false),
    serverMute: boolean().notNull().default(false),
    serverDeaf: boolean().notNull().default(false),
    peerCount: integer().notNull().default(0),
    peakPeers: integer().notNull().default(0),
    flagsChangedAt: timestamp({ precision: 3 }).notNull(),
    peersChangedAt: timestamp({ precision: 3 }).notNull(),
    alertedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_watch_voice_session_pkey', columns: [t.id] }),
    index('idx_discord_watch_voice_user').on(t.discordId, t.joinedAt.desc().nullsFirst()),
    index('idx_discord_watch_voice_open').on(t.discordId, t.leftAt),
  ],
);

export const discordWatchMessage = pgTable(
  'discord_watch_message',
  {
    id: text().notNull().$defaultFn(cuid),
    discordId: text().notNull(),
    guildId: text().notNull(),
    channelId: text().notNull(),
    channelName: text(),
    messageId: text().notNull(),
    sentAt: timestamp({ precision: 3 }).notNull(),
    content: varchar({ length: 500 }),
    charCount: integer().notNull().default(0),
    wordCount: integer().notNull().default(0),
    attachments: integer().notNull().default(0),
    embeds: integer().notNull().default(0),
    links: integer().notNull().default(0),
    mentions: integer().notNull().default(0),
    emoji: integer().notNull().default(0),
    stickers: integer().notNull().default(0),
    isReply: boolean().notNull().default(false),
    isQuestion: boolean().notNull().default(false),
    isLateNight: boolean().notNull().default(false),
    mentionsJob: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_watch_message_pkey', columns: [t.id] }),
    uniqueIndex('discord_watch_message_messageId_key').on(t.messageId),
    index('idx_discord_watch_message_user').on(t.discordId, t.sentAt.desc().nullsFirst()),
  ],
);

export const discordWatchPresenceSession = pgTable(
  'discord_watch_presence_session',
  {
    id: text().notNull().$defaultFn(cuid),
    discordId: text().notNull(),
    guildId: text().notNull(),
    activityName: text().notNull(),
    activityType: integer().notNull().default(0),
    details: text(),
    state: text(),
    startedAt: timestamp({ precision: 3 }).notNull(),
    endedAt: timestamp({ precision: 3 }),
    durationSec: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_watch_presence_session_pkey', columns: [t.id] }),
    index('idx_discord_watch_presence_user').on(t.discordId, t.startedAt.desc().nullsFirst()),
    index('idx_discord_watch_presence_open').on(t.discordId, t.endedAt),
  ],
);

export const discordWatchDay = pgTable(
  'discord_watch_day',
  {
    discordId: text().notNull(),
    dateKey: text().notNull(),
    timeZone: text().notNull().default('America/New_York'),
    voiceSec: integer().notNull().default(0),
    voiceSessions: integer().notNull().default(0),
    longestVoiceSec: integer().notNull().default(0),
    mutedSec: integer().notNull().default(0),
    deafenedSec: integer().notNull().default(0),
    streamingSec: integer().notNull().default(0),
    videoSec: integer().notNull().default(0),
    aloneSec: integer().notNull().default(0),
    lateNightSec: integer().notNull().default(0),
    messages: integer().notNull().default(0),
    words: integer().notNull().default(0),
    characters: integer().notNull().default(0),
    attachments: integer().notNull().default(0),
    links: integer().notNull().default(0),
    mentions: integer().notNull().default(0),
    emoji: integer().notNull().default(0),
    stickers: integer().notNull().default(0),
    replies: integer().notNull().default(0),
    questions: integer().notNull().default(0),
    lateNightMessages: integer().notNull().default(0),
    reactionsGiven: integer().notNull().default(0),
    reactionsReceived: integer().notNull().default(0),
    jobMentions: integer().notNull().default(0),
    typingStarts: integer().notNull().default(0),
    typingAbandoned: integer().notNull().default(0),
    typingAbandonedSec: integer().notNull().default(0),
    onlineSec: integer().notNull().default(0),
    idleSec: integer().notNull().default(0),
    dndSec: integer().notNull().default(0),
    desktopSec: integer().notNull().default(0),
    mobileSec: integer().notNull().default(0),
    webSec: integer().notNull().default(0),
    gamingSec: integer().notNull().default(0),
    gameSessions: integer().notNull().default(0),
    topGame: text(),
    topGameSec: integer().notNull().default(0),
    topChannel: text(),
    topChannelMessages: integer().notNull().default(0),
    hourlyMessages: jsonb().$type<JsonValue>(),
    hourlyVoiceSec: jsonb().$type<JsonValue>(),
    hourlyGamingSec: jsonb().$type<JsonValue>(),
    firstSeenAt: timestamp({ precision: 3 }),
    lastSeenAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_watch_day_pkey', columns: [t.discordId, t.dateKey] }),
    index('idx_discord_watch_day_user_date').on(t.discordId, t.dateKey.desc().nullsFirst()),
  ],
);

export const discordWatchSummary = pgTable(
  'discord_watch_summary',
  {
    id: text().notNull().$defaultFn(cuid),
    discordId: text().notNull(),
    period: text().notNull(),
    periodKey: text().notNull(),
    headline: text().notNull(),
    summary: text().notNull(),
    verdict: text(),
    mood: text(),
    topics: jsonb().$type<JsonValue>(),
    model: text().notNull(),
    sourceHash: text().notNull(),
    generatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    digestPostedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_watch_summary_pkey', columns: [t.id] }),
    index('idx_discord_watch_summary_lookup').on(t.discordId, t.period, t.periodKey.desc().nullsFirst()),
    uniqueIndex('discord_watch_summary_discordId_period_periodKey_key').on(t.discordId, t.period, t.periodKey),
  ],
);

export const discordWatchTypingSession = pgTable(
  'discord_watch_typing_session',
  {
    id: text().notNull().$defaultFn(cuid),
    discordId: text().notNull(),
    guildId: text().notNull(),
    channelId: text().notNull(),
    channelName: text(),
    startedAt: timestamp({ precision: 3 }).notNull(),
    lastTypingAt: timestamp({ precision: 3 }).notNull(),
    settledAt: timestamp({ precision: 3 }),
    durationSec: integer().notNull().default(0),
    sent: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_watch_typing_session_pkey', columns: [t.id] }),
    index('idx_discord_watch_typing_user').on(t.discordId, t.startedAt.desc().nullsFirst()),
    index('idx_discord_watch_typing_open').on(t.discordId, t.settledAt),
  ],
);

export const discordWatchAlert = pgTable(
  'discord_watch_alert',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    discordId: text().notNull(),
    kind: text().notNull().default('voice'),
    lastNotifiedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_watch_alert_pkey', columns: [t.id] }),
    index('idx_discord_watch_alert_target').on(t.discordId, t.kind),
    uniqueIndex('discord_watch_alert_userId_discordId_kind_key').on(t.userId, t.discordId, t.kind),
    foreignKey({ name: 'discord_watch_alert_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const discordWatchStatusSession = pgTable(
  'discord_watch_status_session',
  {
    id: text().notNull().$defaultFn(cuid),
    discordId: text().notNull(),
    status: text().notNull(),
    desktop: boolean().notNull().default(false),
    mobile: boolean().notNull().default(false),
    web: boolean().notNull().default(false),
    startedAt: timestamp({ precision: 3 }).notNull(),
    endedAt: timestamp({ precision: 3 }),
    durationSec: integer().notNull().default(0),
    endedReason: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_watch_status_session_pkey', columns: [t.id] }),
    index('idx_discord_watch_status_user').on(t.discordId, t.startedAt.desc().nullsFirst()),
    index('idx_discord_watch_status_open').on(t.discordId, t.endedAt),
  ],
);

export const discordWatchLive = pgTable(
  'discord_watch_live',
  {
    discordId: text().notNull(),
    status: text().notNull().default('offline'),
    statusChangedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    username: text(),
    globalName: text(),
    avatarHash: text(),
    activityName: text(),
    activityType: integer(),
    activities: jsonb().$type<JsonValue>(),
    customStatus: text(),
    customEmoji: text(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'discord_watch_live_pkey', columns: [t.discordId] })],
);
