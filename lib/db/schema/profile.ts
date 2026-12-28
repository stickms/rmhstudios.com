import { sql } from 'drizzle-orm';
import {
  bigint,
  boolean,
  check,
  date,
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
import { cuid, type JsonValue } from './columns';
import { user } from './auth';

export const dmPrivacyEnum = pgEnum('DmPrivacy', ['EVERYONE', 'FOLLOWERS', 'NONE']);

export type DmPrivacy = (typeof dmPrivacyEnum.enumValues)[number];

export const userThemeStatusEnum = pgEnum('UserThemeStatus', ['DRAFT', 'PUBLISHED', 'DELISTED']);

export type UserThemeStatus = (typeof userThemeStatusEnum.enumValues)[number];

export const notificationPreference = pgTable(
  'notification_preference',
  {
    userId: text().notNull(),
    likes: boolean().notNull().default(true),
    comments: boolean().notNull().default(true),
    follows: boolean().notNull().default(true),
    mentions: boolean().notNull().default(true),
    reposts: boolean().notNull().default(true),
    system: boolean().notNull().default(true),
    emailDigest: boolean().notNull().default(false),
    emailSecurity: boolean().notNull().default(true),
    emailAnnouncements: boolean().notNull().default(true),
    emailProduct: boolean().notNull().default(false),
    matrix: jsonb().$type<JsonValue>().notNull().default({}),
    quietStart: integer(),
    quietEnd: integer(),
    tz: varchar({ length: 40 }),
    callPrivacy: varchar({ length: 10 }).notNull().default('mutuals'),
    callAnswerMode: varchar({ length: 12 }).notNull().default('ring'),
    callBusyNote: varchar({ length: 200 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'notification_preference_pkey', columns: [t.userId] }),
    foreignKey({ name: 'notification_preference_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const appearancePreference = pgTable(
  'appearance_preference',
  {
    userId: text().notNull(),
    style: text(),
    accent: text(),
    reduceTransparency: boolean().notNull().default(false),
    fontScale: integer(),
    density: varchar({ length: 8 }),
    readableFont: boolean().notNull().default(false),
    customAccent: varchar({ length: 7 }),
    reduceMotion: boolean().notNull().default(false),
    glassLevel: integer(),
    colorVision: varchar({ length: 16 }),
    navTransition: varchar({ length: 16 }),
    alwaysEvertGlobe: boolean().notNull().default(false),
    eversionLevel: varchar({ length: 8 }),
    jellyMotion: varchar({ length: 8 }),
    flyover: varchar({ length: 8 }),
    fontMain: varchar({ length: 32 }),
    fontReading: varchar({ length: 32 }),
    fontMono: varchar({ length: 32 }),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    electricArcs: varchar({ length: 8 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'appearance_preference_pkey', columns: [t.userId] }),
    foreignKey({ name: 'appearance_preference_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const layoutPreference = pgTable(
  'layout_preference',
  {
    userId: text().notNull(),
    sidebar: jsonb().$type<JsonValue>().notNull().default({}),
    homeStack: jsonb().$type<JsonValue>().notNull().default([]),
    toolPins: jsonb().$type<JsonValue>().notNull().default([]),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'layout_preference_pkey', columns: [t.userId] }),
    foreignKey({ name: 'layout_preference_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const keyboardPreference = pgTable(
  'keyboard_preference',
  {
    userId: text().notNull(),
    singleKeys: varchar({ length: 8 }).notNull().default('on'),
    overrides: jsonb().$type<JsonValue>().notNull().default({}),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'keyboard_preference_pkey', columns: [t.userId] }),
    foreignKey({ name: 'keyboard_preference_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const userProfile = pgTable(
  'user_profile',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    displayName: varchar({ length: 50 }),
    customImage: text(),
    customImageSizeBytes: integer(),
    bio: varchar({ length: 160 }),
    location: varchar({ length: 100 }),
    website: varchar({ length: 200 }),
    links: jsonb().$type<JsonValue>(),
    bannerUrl: varchar({ length: 300 }),
    bannerSizeBytes: integer(),
    showLikes: boolean().notNull().default(false),
    showSupporterMarks: boolean().notNull().default(true),
    dmPrivacy: dmPrivacyEnum().notNull().default('EVERYONE'),
    dmRequests: boolean().notNull().default(false),
    readReceipts: boolean().notNull().default(true),
    typingIndicators: boolean().notNull().default(true),
    presenceVisibility: varchar({ length: 12 }).notNull().default('mutuals'),
    presenceDetail: boolean().notNull().default(true),
    followListVisibility: varchar({ length: 10 }).notNull().default('everyone'),
    hideCountsOnMine: boolean().notNull().default(false),
    hideCountsInFeed: boolean().notNull().default(false),
    showContentWarnings: boolean().notNull().default(false),
    hideFromLeaderboards: boolean().notNull().default(false),
    guestbookMode: varchar({ length: 12 }).notNull().default('off'),
    mutedWords: text().array().default([]),
    mutedWordExpiries: jsonb().$type<JsonValue>().notNull().default({}),
    profileSongSpotifyId: varchar({ length: 50 }),
    profileSongTitle: varchar({ length: 200 }),
    profileSongArtist: varchar({ length: 200 }),
    profileSongPreviewUrl: varchar({ length: 500 }),
    profileSongAlbumArt: varchar({ length: 500 }),
    statusEmoji: varchar({ length: 16 }),
    statusText: varchar({ length: 80 }),
    statusExpires: timestamp({ precision: 3 }),
    statusAuto: boolean().notNull().default(false),
    historyPaused: boolean().notNull().default(false),
    wishlistPublic: boolean().notNull().default(true),
    coins: bigint({ mode: 'bigint' }).notNull().default(10n),
    hasProfilePet: boolean().notNull().default(false),
    showProfilePet: boolean().notNull().default(true),
    xp: integer().notNull().default(0),
    tipGoal: integer(),
    tipGoalLabel: varchar({ length: 80 }),
    membershipPriceCoins: integer(),
    onboardingRewardedAt: timestamp({ precision: 3 }),
    firstWeekRewardedAt: timestamp({ precision: 3 }),
    receiveGifts: boolean().notNull().default(true),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_profile_pkey', columns: [t.id] }),
    uniqueIndex('user_profile_userId_key').on(t.userId),
    index('user_profile_xp_idx').on(t.xp.desc().nullsFirst()),
    index('user_profile_coins_idx').on(t.coins.desc().nullsFirst()),
    index('user_profile_display_name_trgm_idx').using('gin', sql`rmh_search_norm("displayName"::text) gin_trgm_ops`),
    index('user_profile_bio_trgm_idx').using('gin', sql`rmh_search_norm(bio::text) gin_trgm_ops`),
    check('user_profile_coins_nonneg', sql`(coins >= 0)`),
    check('user_profile_coins_non_negative', sql`(coins >= 0)`),
    foreignKey({ name: 'user_profile_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const userCard = pgTable(
  'user_card',
  {
    userId: text().notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    cardIndex: smallint().notNull(),
    foil: boolean().notNull().default(false),
    count: integer().notNull(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_card_pkey', columns: [t.userId, t.gameId, t.cardIndex, t.foil] }),
    check('user_card_count_positive', sql`(count > 0)`),
    foreignKey({ name: 'user_card_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const guestbookEntry = pgTable(
  'guestbook_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    ownerId: text().notNull(),
    authorId: text().notNull(),
    body: varchar({ length: 280 }).notNull(),
    hiddenAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'guestbook_entry_pkey', columns: [t.id] }),
    index('guestbook_entry_ownerId_createdAt_idx').on(t.ownerId, t.createdAt.desc().nullsFirst()),
    index('guestbook_entry_authorId_ownerId_createdAt_idx').on(t.authorId, t.ownerId, t.createdAt),
    foreignKey({ name: 'guestbook_entry_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'guestbook_entry_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const closeFriend = pgTable(
  'close_friend',
  {
    ownerId: text().notNull(),
    memberId: text().notNull(),
    addedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'close_friend_pkey', columns: [t.ownerId, t.memberId] }),
    index('close_friend_memberId_idx').on(t.memberId),
    foreignKey({ name: 'close_friend_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'close_friend_memberId_fkey', columns: [t.memberId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const userTheme = pgTable(
  'user_theme',
  {
    id: text().notNull().$defaultFn(cuid),
    authorId: text().notNull(),
    name: varchar({ length: 40 }).notNull(),
    tokens: jsonb().$type<JsonValue>().notNull(),
    status: userThemeStatusEnum().notNull().default('DRAFT'),
    priceCoins: integer(),
    sales: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_theme_pkey', columns: [t.id] }),
    index('user_theme_status_sales_idx').on(t.status, t.sales.desc().nullsFirst()),
    index('user_theme_authorId_idx').on(t.authorId),
    foreignKey({ name: 'user_theme_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const profileLayout = pgTable(
  'profile_layout',
  {
    userId: text().notNull(),
    modules: jsonb().$type<JsonValue>().notNull().default([]),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'profile_layout_pkey', columns: [t.userId] }),
    foreignKey({ name: 'profile_layout_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const profileLink = pgTable(
  'profile_link',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    url: varchar({ length: 300 }).notNull(),
    label: varchar({ length: 60 }),
    position: integer().notNull().default(0),
    verifiedAt: timestamp({ precision: 3 }),
    lastCheckedAt: timestamp({ precision: 3 }),
    host: varchar({ length: 200 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'profile_link_pkey', columns: [t.id] }),
    index('profile_link_userId_position_idx').on(t.userId, t.position),
    index('profile_link_host_idx').on(t.host),
    foreignKey({ name: 'profile_link_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameAssistPreference = pgTable(
  'game_assist_preference',
  {
    userId: text().notNull(),
    holdToPress: boolean().notNull().default(false),
    speedFloorPerMille: integer().notNull().default(1000),
    calmVisuals: boolean().notNull().default(false),
    colorSafe: boolean().notNull().default(false),
    noTimedInput: boolean().notNull().default(false),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_assist_preference_pkey', columns: [t.userId] }),
    foreignKey({ name: 'game_assist_preference_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const memberMemory = pgTable(
  'member_memory',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    key: varchar({ length: 64 }).notNull(),
    value: varchar({ length: 400 }).notNull(),
    source: varchar({ length: 16 }).notNull(),
    confirmedAt: timestamp({ precision: 3 }),
    expiresAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'member_memory_pkey', columns: [t.id] }),
    index('member_memory_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    uniqueIndex('member_memory_userId_key_key').on(t.userId, t.key),
    foreignKey({ name: 'member_memory_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const loadoutPreset = pgTable(
  'loadout_preset',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    name: varchar({ length: 40 }).notNull(),
    itemIds: text().array(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'loadout_preset_pkey', columns: [t.id] }),
    uniqueIndex('loadout_preset_userId_name_key').on(t.userId, t.name),
    foreignKey({ name: 'loadout_preset_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const profilePlus = pgTable(
  'profile_plus',
  {
    userId: text().notNull(),
    pronouns: varchar({ length: 40 }),
    timezone: varchar({ length: 64 }),
    nowText: varchar({ length: 500 }),
    nowUpdatedAt: timestamp({ precision: 3 }),
    pronunciationKey: varchar({ length: 200 }),
    pronunciationMs: integer(),
    counterEnabled: boolean().notNull().default(false),
    visitCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'profile_plus_pkey', columns: [t.userId] }),
    foreignKey({ name: 'profile_plus_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const profileVisitDay = pgTable(
  'profile_visit_day',
  {
    profileId: text().notNull(),
    day: date({ mode: 'date' }).notNull(),
    visitor: varchar({ length: 40 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'profile_visit_day_pkey', columns: [t.profileId, t.day, t.visitor] }),
    index('profile_visit_day_day_idx').on(t.day),
    foreignKey({
      name: 'profile_visit_day_profileId_fkey',
      columns: [t.profileId],
      foreignColumns: [profilePlus.userId],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const stamp = pgTable(
  'stamp',
  {
    id: text().notNull().$defaultFn(cuid),
    creatorId: text().notNull(),
    name: varchar({ length: 40 }).notNull(),
    imageKey: varchar({ length: 200 }).notNull(),
    imageUrl: varchar({ length: 300 }).notNull(),
    width: integer().notNull(),
    height: integer().notNull(),
    bytes: integer().notNull(),
    addCount: integer().notNull().default(0),
    removedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'stamp_pkey', columns: [t.id] }),
    index('stamp_creatorId_createdAt_idx').on(t.creatorId, t.createdAt.desc().nullsFirst()),
    index('stamp_removedAt_createdAt_idx').on(t.removedAt, t.createdAt.desc().nullsFirst()),
    index('stamp_removedAt_addCount_idx').on(t.removedAt, t.addCount.desc().nullsFirst()),
    foreignKey({ name: 'stamp_creatorId_fkey', columns: [t.creatorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const profileStamp = pgTable(
  'profile_stamp',
  {
    userId: text().notNull(),
    stampId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'profile_stamp_pkey', columns: [t.userId, t.stampId] }),
    index('profile_stamp_stampId_idx').on(t.stampId),
    index('profile_stamp_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'profile_stamp_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'profile_stamp_stampId_fkey', columns: [t.stampId], foreignColumns: [stamp.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const webring = pgTable(
  'webring',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: varchar({ length: 64 }).notNull(),
    name: varchar({ length: 60 }).notNull(),
    description: varchar({ length: 280 }),
    ownerId: text().notNull(),
    memberCount: integer().notNull().default(0),
    removedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'webring_pkey', columns: [t.id] }),
    uniqueIndex('webring_slug_key').on(t.slug),
    index('webring_ownerId_idx').on(t.ownerId),
    index('webring_removedAt_memberCount_idx').on(t.removedAt, t.memberCount.desc().nullsFirst()),
    foreignKey({ name: 'webring_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const webringMember = pgTable(
  'webring_member',
  {
    ringId: text().notNull(),
    userId: text().notNull(),
    joinedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'webring_member_pkey', columns: [t.ringId, t.userId] }),
    index('webring_member_userId_idx').on(t.userId),
    index('webring_member_ringId_joinedAt_idx').on(t.ringId, t.joinedAt),
    foreignKey({ name: 'webring_member_ringId_fkey', columns: [t.ringId], foreignColumns: [webring.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'webring_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const skillEndorsement = pgTable(
  'skill_endorsement',
  {
    endorserId: text().notNull(),
    targetId: text().notNull(),
    skill: varchar({ length: 32 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'skill_endorsement_pkey', columns: [t.endorserId, t.targetId, t.skill] }),
    index('skill_endorsement_targetId_skill_idx').on(t.targetId, t.skill),
    foreignKey({ name: 'skill_endorsement_endorserId_fkey', columns: [t.endorserId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'skill_endorsement_targetId_fkey', columns: [t.targetId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const delightSetting = pgTable(
  'delight_setting',
  {
    key: varchar({ length: 40 }).notNull(),
    value: varchar({ length: 200 }).notNull(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'delight_setting_pkey', columns: [t.key] })],
);

export const siteEra = pgTable(
  'site_era',
  {
    id: text().notNull().$defaultFn(cuid),
    eraDate: date({ mode: 'date' }).notNull(),
    title: varchar({ length: 120 }).notNull(),
    body: varchar({ length: 2000 }).notNull(),
    imageUrl: varchar({ length: 500 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'site_era_pkey', columns: [t.id] }),
    index('site_era_eraDate_idx').on(t.eraDate),
  ],
);
