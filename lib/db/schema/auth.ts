import { sql } from 'drizzle-orm';
import {
  bigserial,
  boolean,
  foreignKey,
  index,
  integer,
  jsonb,
  pgEnum,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  text,
  timestamp,
  uniqueIndex,
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue } from './columns';

export const securityReportStatusEnum = pgEnum('SecurityReportStatus', [
  'NEW',
  'TRIAGING',
  'ACCEPTED',
  'RESOLVED',
  'DUPLICATE',
  'NOT_APPLICABLE',
]);

export type SecurityReportStatus = (typeof securityReportStatusEnum.enumValues)[number];

export const appealStatusEnum = pgEnum('AppealStatus', ['NONE', 'PENDING', 'UPHELD', 'OVERTURNED']);

export type AppealStatus = (typeof appealStatusEnum.enumValues)[number];

export const user = pgTable(
  'user',
  {
    id: text().notNull().$defaultFn(cuid),
    name: text(),
    username: text(),
    handle: text(),
    handleChangedAt: timestamp({ precision: 3 }),
    email: text(),
    emailVerified: boolean(),
    twoFactorEnabled: boolean().default(false),
    password: text(),
    image: text(),
    stripeCustomerId: text(),
    isAdmin: boolean().notNull().default(false),
    isVerified: boolean().notNull().default(false),
    bannedUntil: timestamp({ precision: 3 }),
    banReason: varchar({ length: 500 }),
    lastSeenAt: timestamp({ precision: 3 }),
    referralCode: text(),
    isBot: boolean().notNull().default(false),
    botPersona: text(),
    botLastPostAt: timestamp({ precision: 3 }),
    followerCount: integer().notNull().default(0),
    followingCount: integer().notNull().default(0),
    postCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    libraryUploadQuota: integer(),
    doctrineTier: text().notNull().default('PUBLIC'),
    doctrineTierChangedAt: timestamp({ precision: 3 }),
    doctrineTimezone: text().notNull().default('America/New_York'),
    doctrineRecruitedById: text(),
    deletionScheduledAt: timestamp({ precision: 3 }),
    requireAltText: boolean().notNull().default(false),
    playtimePrivacy: varchar({ length: 10 }).notNull().default('public'),
    playtimeNoticeDismissedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_pkey', columns: [t.id] }),
    uniqueIndex('user_username_key').on(t.username),
    uniqueIndex('user_handle_key').on(t.handle),
    uniqueIndex('user_email_key').on(t.email),
    uniqueIndex('user_referralCode_key').on(t.referralCode),
    index('user_isBot_idx').on(t.isBot),
    index('user_followerCount_idx').on(t.followerCount),
    index('user_deletionScheduledAt_idx').on(t.deletionScheduledAt),
    index('user_lastSeenAt_idx').on(t.lastSeenAt),
    index('user_name_trgm_idx').using('gin', sql`lower(name) gin_trgm_ops`),
    index('user_username_trgm_idx').using('gin', sql`lower(username) gin_trgm_ops`),
    index('user_handle_trgm_idx').using('gin', sql`lower(handle) gin_trgm_ops`),
    index('user_name_norm_trgm_idx').using('gin', sql`rmh_search_norm(name) gin_trgm_ops`),
    index('user_username_norm_trgm_idx').using('gin', sql`rmh_search_norm(username) gin_trgm_ops`),
    index('user_handle_norm_trgm_idx').using('gin', sql`rmh_search_norm(handle) gin_trgm_ops`),
    index('user_handle_lower_idx').on(sql`lower(handle)`),
    foreignKey({
      name: 'user_doctrineRecruitedById_fkey',
      columns: [t.doctrineRecruitedById],
      foreignColumns: [user.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const referral = pgTable(
  'referral',
  {
    id: text().notNull().$defaultFn(cuid),
    referrerId: text().notNull(),
    refereeId: text().notNull(),
    code: varchar({ length: 32 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    rewardedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'referral_pkey', columns: [t.id] }),
    uniqueIndex('referral_refereeId_key').on(t.refereeId),
    index('referral_referrerId_idx').on(t.referrerId),
    foreignKey({ name: 'referral_referrerId_fkey', columns: [t.referrerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'referral_refereeId_fkey', columns: [t.refereeId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const session = pgTable(
  'session',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    token: text().notNull(),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    ipAddress: text(),
    userAgent: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    deviceFp: varchar({ length: 80 }),
    ipHash: varchar({ length: 64 }),
    alertedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'session_pkey', columns: [t.id] }),
    uniqueIndex('session_token_key').on(t.token),
    index('session_userId_deviceFp_idx').on(t.userId, t.deviceFp),
    foreignKey({ name: 'session_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const account = pgTable(
  'account',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    accountId: text().notNull(),
    providerId: text().notNull(),
    accessToken: text(),
    refreshToken: text(),
    accessTokenExpiresAt: timestamp({ precision: 3 }),
    refreshTokenExpiresAt: timestamp({ precision: 3 }),
    scope: text(),
    idToken: text(),
    expiresAt: timestamp({ precision: 3 }),
    password: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'account_pkey', columns: [t.id] }),
    index('account_userId_idx').on(t.userId),
    index('account_providerId_accountId_idx').on(t.providerId, t.accountId),
    foreignKey({ name: 'account_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const verification = pgTable(
  'verification',
  {
    id: text().notNull().$defaultFn(cuid),
    identifier: text().notNull(),
    value: text().notNull(),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    createdAt: timestamp({ precision: 3 }).default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 }).$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'verification_pkey', columns: [t.id] })],
);

export const pushSubscription = pgTable(
  'push_subscription',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    endpoint: text().notNull(),
    p256dh: text().notNull(),
    auth: text().notNull(),
    userAgent: varchar({ length: 255 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'push_subscription_pkey', columns: [t.id] }),
    uniqueIndex('push_subscription_endpoint_key').on(t.endpoint),
    index('push_subscription_userId_idx').on(t.userId),
    foreignKey({ name: 'push_subscription_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const passkey = pgTable(
  'passkey',
  {
    id: text().notNull().$defaultFn(cuid),
    name: text(),
    publicKey: text().notNull(),
    userId: text().notNull(),
    credentialID: text().notNull(),
    counter: integer().notNull(),
    deviceType: text().notNull(),
    backedUp: boolean().notNull(),
    transports: text(),
    createdAt: timestamp({ precision: 3 }).default(sql`CURRENT_TIMESTAMP`),
    aaguid: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'passkey_pkey', columns: [t.id] }),
    index('passkey_userId_idx').on(t.userId),
    index('passkey_credentialID_idx').on(t.credentialID),
    foreignKey({ name: 'passkey_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const twoFactor = pgTable(
  'two_factor',
  {
    id: text().notNull().$defaultFn(cuid),
    secret: text().notNull(),
    backupCodes: text().notNull(),
    userId: text().notNull(),
    verified: boolean().default(true),
    failedVerificationCount: integer().default(0),
    lockedUntil: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'two_factor_pkey', columns: [t.id] }),
    uniqueIndex('two_factor_userId_key').on(t.userId),
    foreignKey({ name: 'two_factor_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const securityReport = pgTable(
  'security_report',
  {
    id: text().notNull().$defaultFn(cuid),
    title: text().notNull(),
    category: text().notNull(),
    severity: text().notNull(),
    affectedArea: text(),
    description: text().notNull(),
    reporterName: text(),
    reporterEmail: text(),
    status: securityReportStatusEnum().notNull().default('NEW'),
    adminNotes: text(),
    userId: text(),
    ipHash: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'security_report_pkey', columns: [t.id] }),
    index('security_report_status_createdAt_idx').on(t.status, t.createdAt.desc().nullsFirst()),
    index('security_report_userId_idx').on(t.userId),
  ],
);

export const userStrike = pgTable(
  'user_strike',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    adminId: text().notNull(),
    reason: varchar({ length: 500 }).notNull(),
    expiresAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    entityType: varchar({ length: 32 }),
    entityId: varchar({ length: 64 }),
    acknowledgedAt: timestamp({ precision: 3 }),
    appealStatus: appealStatusEnum().notNull().default('NONE'),
    appealText: varchar({ length: 2000 }),
    appealedAt: timestamp({ precision: 3 }),
    appealNote: varchar({ length: 1000 }),
    appealAdminId: text(),
    decidedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_strike_pkey', columns: [t.id] }),
    index('user_strike_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('user_strike_appealStatus_appealedAt_idx').on(t.appealStatus, t.appealedAt),
    foreignKey({ name: 'user_strike_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'user_strike_adminId_fkey', columns: [t.adminId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'user_strike_appealAdminId_fkey', columns: [t.appealAdminId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const recoveryCode = pgTable(
  'recovery_code',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    codeHash: varchar({ length: 200 }).notNull(),
    usedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'recovery_code_pkey', columns: [t.id] }),
    index('recovery_code_userId_idx').on(t.userId),
    foreignKey({ name: 'recovery_code_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const trustedContact = pgTable(
  'trusted_contact',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    contactId: text().notNull(),
    confirmedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'trusted_contact_pkey', columns: [t.id] }),
    index('trusted_contact_contactId_idx').on(t.contactId),
    uniqueIndex('trusted_contact_userId_contactId_key').on(t.userId, t.contactId),
    foreignKey({ name: 'trusted_contact_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'trusted_contact_contactId_fkey', columns: [t.contactId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const recoveryRequest = pgTable(
  'recovery_request',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    status: varchar({ length: 12 }).notNull().default('PENDING'),
    approvals: integer().notNull().default(0),
    approvedBy: text().array().default([]),
    tokenHash: varchar({ length: 200 }).notNull(),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'recovery_request_pkey', columns: [t.id] }),
    index('recovery_request_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('recovery_request_status_expiresAt_idx').on(t.status, t.expiresAt),
    foreignKey({ name: 'recovery_request_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const handleChange = pgTable(
  'handle_change',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    oldHandle: varchar({ length: 30 }).notNull(),
    newHandle: varchar({ length: 30 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'handle_change_pkey', columns: [t.id] }),
    index('handle_change_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('handle_change_oldHandle_idx').on(t.oldHandle),
    foreignKey({ name: 'handle_change_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const securityEvent = pgTable(
  'security_event',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    kind: varchar({ length: 32 }).notNull(),
    device: varchar({ length: 80 }),
    ipHash: varchar({ length: 64 }),
    sessionId: varchar({ length: 64 }),
    detail: jsonb().$type<JsonValue>(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'security_event_pkey', columns: [t.id] }),
    index('security_event_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('security_event_createdAt_idx').on(t.createdAt),
    foreignKey({ name: 'security_event_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const userPlayLimits = pgTable(
  'user_play_limits',
  {
    userId: text().notNull(),
    dailyCoinCap: integer(),
    selfExcludedUntil: timestamp({ precision: 3 }),
    coolOffUntil: timestamp({ precision: 3 }),
    pendingCap: integer(),
    pendingCapAt: timestamp({ precision: 3 }),
    monthlySpendCap: integer(),
    pendingSpendCap: integer(),
    pendingSpendCapAt: timestamp({ precision: 3 }),
    spendNoticeMonth: varchar({ length: 7 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_play_limits_pkey', columns: [t.userId] }),
    foreignKey({ name: 'user_play_limits_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const userBirthday = pgTable(
  'user_birthday',
  {
    userId: text().notNull(),
    month: integer().notNull(),
    day: integer().notNull(),
    lastNotifiedYear: integer(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_birthday_pkey', columns: [t.userId] }),
    index('user_birthday_month_day_idx').on(t.month, t.day),
    foreignKey({ name: 'user_birthday_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
