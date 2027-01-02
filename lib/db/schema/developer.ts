import { sql } from 'drizzle-orm';
import {
  bigint,
  bigserial,
  boolean,
  char,
  date,
  doublePrecision,
  foreignKey,
  index,
  integer,
  jsonb,
  numeric,
  pgEnum,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  smallint,
  text,
  timestamp,
  uniqueIndex,
  varchar,
  vector,
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue } from './columns';
import { user } from './auth';
import { rMHarkReplyControlEnum } from './social';

export const webhookDeliveryStatusEnum = pgEnum('WebhookDeliveryStatus', ['PENDING', 'DELIVERED', 'FAILED']);

export type WebhookDeliveryStatus = (typeof webhookDeliveryStatusEnum.enumValues)[number];

export const developerApiKey = pgTable(
  'developer_api_key',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    name: varchar({ length: 100 }).notNull(),
    prefix: varchar({ length: 16 }).notNull(),
    hashedKey: text().notNull(),
    lastFour: varchar({ length: 8 }),
    scopes: text().array().notNull().default([]),
    expiresAt: timestamp({ precision: 3 }),
    lastUsedAt: timestamp({ precision: 3 }),
    revokedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    testMode: boolean().notNull().default(false),
    allowedCidrs: text().array().default([]),
    rateLimitPerMinute: integer(),
    suspendedAt: timestamp({ precision: 3 }),
    suspendReason: varchar({ length: 500 }),
    adminRateLimitPerMinute: integer(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'developer_api_key_pkey', columns: [t.id] }),
    uniqueIndex('developer_api_key_hashedKey_key').on(t.hashedKey),
    index('developer_api_key_userId_idx').on(t.userId),
    foreignKey({ name: 'developer_api_key_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const apiUsageDaily = pgTable(
  'api_usage_daily',
  {
    id: text().notNull().$defaultFn(cuid),
    keyId: text().notNull(),
    day: varchar({ length: 8 }).notNull(),
    requests: integer().notNull().default(0),
    units: integer().notNull().default(0),
    clientErrors: integer().notNull().default(0),
    serverErrors: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'api_usage_daily_pkey', columns: [t.id] }),
    index('api_usage_daily_keyId_day_idx').on(t.keyId, t.day.desc().nullsFirst()),
    uniqueIndex('api_usage_daily_keyId_day_key').on(t.keyId, t.day),
    foreignKey({ name: 'api_usage_daily_keyId_fkey', columns: [t.keyId], foreignColumns: [developerApiKey.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const apiKeyRefusalDaily = pgTable(
  'api_key_refusal_daily',
  {
    keyId: text().notNull(),
    day: varchar({ length: 10 }).notNull(),
    count: integer().notNull().default(0),
    lastPrefix: varchar({ length: 64 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'api_key_refusal_daily_pkey', columns: [t.keyId, t.day] }),
    foreignKey({ name: 'api_key_refusal_daily_keyId_fkey', columns: [t.keyId], foreignColumns: [developerApiKey.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const apiIdempotencyKey = pgTable(
  'api_idempotency_key',
  {
    id: text().notNull().$defaultFn(cuid),
    keyId: text().notNull(),
    idempotency: varchar({ length: 255 }).notNull(),
    method: varchar({ length: 8 }).notNull(),
    path: varchar({ length: 255 }).notNull(),
    requestHash: varchar({ length: 64 }).notNull(),
    statusCode: integer().notNull(),
    responseBody: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'api_idempotency_key_pkey', columns: [t.id] }),
    index('api_idempotency_key_createdAt_idx').on(t.createdAt),
    uniqueIndex('api_idempotency_key_keyId_idempotency_key').on(t.keyId, t.idempotency),
    foreignKey({ name: 'api_idempotency_key_keyId_fkey', columns: [t.keyId], foreignColumns: [developerApiKey.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const webhookEndpoint = pgTable(
  'webhook_endpoint',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    url: varchar({ length: 2048 }).notNull(),
    secret: varchar({ length: 128 }).notNull(),
    events: text().array().notNull().default([]),
    description: varchar({ length: 200 }),
    enabled: boolean().notNull().default(true),
    failureCount: integer().notNull().default(0),
    lastDeliveryAt: timestamp({ precision: 3 }),
    previousSecret: varchar({ length: 128 }),
    previousSecretExpiresAt: timestamp({ precision: 3 }),
    adminDisabledAt: timestamp({ precision: 3 }),
    adminDisabledReason: varchar({ length: 300 }),
    adminDisabledById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'webhook_endpoint_pkey', columns: [t.id] }),
    index('webhook_endpoint_userId_idx').on(t.userId),
    foreignKey({ name: 'webhook_endpoint_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const webhookDelivery = pgTable(
  'webhook_delivery',
  {
    id: text().notNull().$defaultFn(cuid),
    endpointId: text().notNull(),
    event: varchar({ length: 64 }).notNull(),
    payload: jsonb().$type<JsonValue>().notNull(),
    status: webhookDeliveryStatusEnum().notNull().default('PENDING'),
    attempts: integer().notNull().default(0),
    responseStatus: integer(),
    error: varchar({ length: 500 }),
    nextAttemptAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    deliveredAt: timestamp({ precision: 3 }),
    durationMs: integer(),
    redeliveryOfId: varchar({ length: 32 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'webhook_delivery_pkey', columns: [t.id] }),
    index('webhook_delivery_status_nextAttemptAt_idx').on(t.status, t.nextAttemptAt),
    index('webhook_delivery_endpointId_createdAt_idx').on(t.endpointId, t.createdAt.desc().nullsFirst()),
    foreignKey({
      name: 'webhook_delivery_endpointId_fkey',
      columns: [t.endpointId],
      foreignColumns: [webhookEndpoint.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const adminAuditLog = pgTable(
  'admin_audit_log',
  {
    id: text().notNull().$defaultFn(cuid),
    adminId: text().notNull(),
    action: varchar({ length: 64 }).notNull(),
    targetType: varchar({ length: 32 }),
    targetId: varchar({ length: 64 }),
    detail: varchar({ length: 500 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'admin_audit_log_pkey', columns: [t.id] }),
    index('admin_audit_log_createdAt_idx').on(t.createdAt.desc().nullsFirst()),
    index('admin_audit_log_targetType_targetId_idx').on(t.targetType, t.targetId),
    index('admin_audit_log_targetId_idx').on(t.targetId),
    foreignKey({ name: 'admin_audit_log_adminId_fkey', columns: [t.adminId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const bulkOperation = pgTable(
  'bulk_operation',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    kind: varchar({ length: 24 }).notNull(),
    filter: jsonb().$type<JsonValue>().notNull(),
    status: varchar({ length: 12 }).notNull().default('PENDING'),
    total: integer().notNull().default(0),
    processed: integer().notNull().default(0),
    error: varchar({ length: 300 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    finishedAt: timestamp({ precision: 3 }),
    heartbeatAt: timestamp({ precision: 3 }),
    cursorId: varchar({ length: 40 }),
    reclaims: integer().notNull().default(0),
    claimedAt: timestamp({ precision: 3 }),
    reclaimedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'bulk_operation_pkey', columns: [t.id] }),
    index('bulk_operation_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('bulk_operation_status_createdAt_idx').on(t.status, t.createdAt),
    foreignKey({ name: 'bulk_operation_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const siteIdempotencyKey = pgTable(
  'site_idempotency_key',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    idempotency: varchar({ length: 255 }).notNull(),
    method: varchar({ length: 8 }).notNull(),
    path: varchar({ length: 255 }).notNull(),
    requestHash: varchar({ length: 64 }).notNull(),
    statusCode: integer(),
    responseBody: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'site_idempotency_key_pkey', columns: [t.id] }),
    index('site_idempotency_key_createdAt_idx').on(t.createdAt),
    uniqueIndex('site_idempotency_key_userId_idempotency_key').on(t.userId, t.idempotency),
    foreignKey({ name: 'site_idempotency_key_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const outboxEvent = pgTable(
  'outbox_event',
  {
    id: bigserial({ mode: 'bigint' }),
    topic: varchar({ length: 80 }).notNull(),
    payload: jsonb().$type<JsonValue>().notNull(),
    attempts: integer().notNull().default(0),
    nextAttempt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    deliveredAt: timestamp({ precision: 3 }),
    deadAt: timestamp({ precision: 3 }),
    lastError: varchar({ length: 500 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'outbox_event_pkey', columns: [t.id] }),
    index('outbox_event_deliveredAt_deadAt_nextAttempt_idx').on(t.deliveredAt, t.deadAt, t.nextAttempt),
    index('outbox_event_topic_createdAt_idx').on(t.topic, t.createdAt.desc().nullsFirst()),
  ],
);

export const backfillCheckpoint = pgTable(
  'backfill_checkpoint',
  {
    name: varchar({ length: 80 }).notNull(),
    cursor: text(),
    processed: integer().notNull().default(0),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    doneAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'backfill_checkpoint_pkey', columns: [t.name] })],
);

export const embedding = pgTable(
  'embedding',
  {
    id: text().notNull().$defaultFn(cuid),
    kind: varchar({ length: 24 }).notNull(),
    entityId: varchar({ length: 64 }).notNull(),
    model: varchar({ length: 64 }).notNull(),
    dim: integer().notNull(),
    contentHash: varchar({ length: 64 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    vector: vector({ dimensions: 1536 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'embedding_pkey', columns: [t.id] }),
    index('embedding_kind_updatedAt_idx').on(t.kind, t.updatedAt),
    index('embedding_vector_hnsw_idx').using('hnsw', t.vector.op('vector_cosine_ops')),
    uniqueIndex('embedding_kind_entityId_key').on(t.kind, t.entityId),
  ],
);

export const linkCheck = pgTable(
  'link_check',
  {
    urlKey: varchar({ length: 64 }).notNull(),
    url: text().notNull(),
    title: varchar({ length: 300 }),
    description: varchar({ length: 500 }),
    siteName: varchar({ length: 120 }),
    status: varchar({ length: 10 }).notNull().default('ok'),
    failCount: integer().notNull().default(0),
    lastStatusCode: integer(),
    lastCheckedAt: timestamp({ precision: 3 }),
    nextCheckAt: timestamp({ precision: 3 }).notNull(),
    archiveUrl: text(),
    archiveTimestamp: varchar({ length: 14 }),
    lastSeenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'link_check_pkey', columns: [t.urlKey] }),
    index('link_check_nextCheckAt_idx').on(t.nextCheckAt),
    index('link_check_lastSeenAt_idx').on(t.lastSeenAt),
  ],
);

export const modMacro = pgTable(
  'mod_macro',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text(),
    createdById: text().notNull(),
    title: varchar({ length: 80 }).notNull(),
    body: varchar({ length: 1000 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'mod_macro_pkey', columns: [t.id] }),
    index('mod_macro_communityId_createdAt_idx').on(t.communityId, t.createdAt),
  ],
);

export const linkDomainRule = pgTable(
  'link_domain_rule',
  {
    domain: varchar({ length: 255 }).notNull(),
    kind: varchar({ length: 8 }).notNull(),
    note: varchar({ length: 200 }),
    addedById: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'link_domain_rule_pkey', columns: [t.domain] })],
);

export const seenLinkDomain = pgTable(
  'seen_link_domain',
  {
    domain: varchar({ length: 255 }).notNull(),
    firstSeenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'seen_link_domain_pkey', columns: [t.domain] })],
);

export const pileOnGuard = pgTable(
  'pile_on_guard',
  {
    postId: text().notNull(),
    authorId: text().notNull(),
    previousControl: rMHarkReplyControlEnum().notNull().default('EVERYONE'),
    status: varchar({ length: 12 }).notNull(),
    offeredAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    expiresAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'pile_on_guard_pkey', columns: [t.postId] }),
    index('pile_on_guard_authorId_idx').on(t.authorId),
    index('pile_on_guard_status_expiresAt_idx').on(t.status, t.expiresAt),
    foreignKey({ name: 'pile_on_guard_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const cohortRetention = pgTable(
  'cohort_retention',
  {
    cohortWeek: date({ mode: 'date' }).notNull(),
    weeksLater: integer().notNull(),
    cohortSize: integer().notNull(),
    active: integer().notNull(),
    computedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'cohort_retention_pkey', columns: [t.cohortWeek, t.weeksLater] }),
  ],
);

export const targetedNotice = pgTable(
  'targeted_notice',
  {
    id: text().notNull().$defaultFn(cuid),
    title: varchar({ length: 120 }).notNull(),
    body: varchar({ length: 500 }).notNull(),
    linkUrl: varchar({ length: 300 }),
    segment: varchar({ length: 12 }).notNull(),
    segmentValue: varchar({ length: 64 }),
    startsAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    endsAt: timestamp({ precision: 3 }),
    archivedAt: timestamp({ precision: 3 }),
    createdById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'targeted_notice_pkey', columns: [t.id] }),
    index('targeted_notice_archivedAt_startsAt_idx').on(t.archivedAt, t.startsAt),
  ],
);

export const targetedNoticeDismissal = pgTable(
  'targeted_notice_dismissal',
  {
    noticeId: text().notNull(),
    userId: text().notNull(),
    dismissedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'targeted_notice_dismissal_pkey', columns: [t.noticeId, t.userId] }),
    index('targeted_notice_dismissal_userId_idx').on(t.userId),
    foreignKey({
      name: 'targeted_notice_dismissal_noticeId_fkey',
      columns: [t.noticeId],
      foreignColumns: [targetedNotice.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'targeted_notice_dismissal_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const routeViewDay = pgTable(
  'route_view_day',
  {
    route: varchar({ length: 120 }).notNull(),
    day: date({ mode: 'date' }).notNull(),
    views: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'route_view_day_pkey', columns: [t.route, t.day] }),
    index('route_view_day_day_idx').on(t.day),
  ],
);

/** How many visits fell in each speed bucket (`lib/ops/page-speed.ts`) that day, by page, device and Web Vital. */
export const pageSpeedDay = pgTable(
  'page_speed_day',
  {
    day: date({ mode: 'date' }).notNull(),
    route: varchar({ length: 120 }).notNull(),
    device: varchar({ length: 8 }).notNull(),
    metric: varchar({ length: 4 }).notNull(),
    bucket: smallint().notNull(),
    samples: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'page_speed_day_pkey', columns: [t.day, t.route, t.device, t.metric, t.bucket] }),
  ],
);

export const clientErrorGroup = pgTable(
  'client_error_group',
  {
    id: text().notNull().$defaultFn(cuid),
    fingerprint: varchar({ length: 40 }).notNull(),
    message: varchar({ length: 500 }).notNull(),
    topFrame: varchar({ length: 300 }).notNull(),
    source: varchar({ length: 64 }).notNull(),
    sampleUrl: varchar({ length: 500 }).notNull(),
    count: integer().notNull().default(1),
    firstSeenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastSeenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    firstRelease: varchar({ length: 40 }).notNull(),
    lastRelease: varchar({ length: 40 }).notNull(),
    resolvedAt: timestamp({ precision: 3 }),
    regressedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'client_error_group_pkey', columns: [t.id] }),
    uniqueIndex('client_error_group_fingerprint_key').on(t.fingerprint),
    index('client_error_group_lastSeenAt_idx').on(t.lastSeenAt),
  ],
);

/** Industrial Messiah's anonymous crash reports, grouped (docs/game-reports.md). At most 1,000 rows. */
export const gameReportGroup = pgTable(
  'game_report_group',
  {
    id: text().notNull().$defaultFn(cuid),
    fingerprint: varchar({ length: 40 }).notNull(),
    kind: varchar({ length: 5 }).notNull(),
    message: varchar({ length: 300 }).notNull(),
    topFrame: varchar({ length: 200 }).notNull(),
    count: integer().notNull().default(1),
    firstSeenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastSeenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    firstVersion: varchar({ length: 12 }).notNull(),
    lastVersion: varchar({ length: 12 }).notNull(),
    /** Reports per version, at most 20 versions. */
    versions: jsonb().$type<JsonValue>().notNull(),
    /** The newest report, scrubbed. */
    sample: jsonb().$type<JsonValue>().notNull(),
    resolvedAt: timestamp({ precision: 3 }),
    regressedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_report_group_pkey', columns: [t.id] }),
    uniqueIndex('game_report_group_fingerprint_key').on(t.fingerprint),
    index('game_report_group_lastSeenAt_idx').on(t.lastSeenAt),
  ],
);

/** Industrial Messiah's play statistics, only as sums of a day. Never a row for a session. */
export const gamePlayDay = pgTable(
  'game_play_day',
  {
    day: date({ mode: 'date' }).notNull(),
    version: varchar({ length: 12 }).notNull(),
    preset: varchar({ length: 20 }).notNull(),
    sessions: integer().notNull().default(0),
    minutes: bigint({ mode: 'number' }).notNull().default(0),
    fpsSum: bigint({ mode: 'number' }).notNull().default(0),
    slowSum: bigint({ mode: 'number' }).notNull().default(0),
    crewSum: bigint({ mode: 'number' }).notNull().default(0),
    planetSum: bigint({ mode: 'number' }).notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_play_day_pkey', columns: [t.day, t.version, t.preset] }),
  ],
);

/** How many finished a step of the guide that day, by a bucket of the playing time (`lib/game-reports/stats.ts`). */
export const gamePlayStep = pgTable(
  'game_play_step',
  {
    day: date({ mode: 'date' }).notNull(),
    version: varchar({ length: 12 }).notNull(),
    step: varchar({ length: 40 }).notNull(),
    bucket: smallint().notNull(),
    finished: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_play_step_pkey', columns: [t.day, t.version, t.step, t.bucket] }),
  ],
);

export const experiment = pgTable(
  'experiment',
  {
    id: text().notNull().$defaultFn(cuid),
    key: varchar({ length: 64 }).notNull(),
    name: varchar({ length: 120 }).notNull(),
    status: varchar({ length: 10 }).notNull().default('DRAFT'),
    testPct: integer().notNull().default(50),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    startedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'experiment_pkey', columns: [t.id] }),
    uniqueIndex('experiment_key_key').on(t.key),
  ],
);

export const experimentExposure = pgTable(
  'experiment_exposure',
  {
    experimentId: text().notNull(),
    userId: text().notNull(),
    variant: varchar({ length: 8 }).notNull(),
    exposedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    convertedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'experiment_exposure_pkey', columns: [t.experimentId, t.userId] }),
    index('experiment_exposure_experimentId_variant_idx').on(t.experimentId, t.variant),
    index('experiment_exposure_userId_idx').on(t.userId),
    foreignKey({
      name: 'experiment_exposure_experimentId_fkey',
      columns: [t.experimentId],
      foreignColumns: [experiment.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'experiment_exposure_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const releaseNote = pgTable(
  'release_note',
  {
    id: text().notNull().$defaultFn(cuid),
    version: varchar({ length: 40 }).notNull(),
    title: varchar({ length: 160 }).notNull(),
    body: text().notNull(),
    authorId: text(),
    publishedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    commitSha: varchar({ length: 40 }),
    prNumber: integer(),
    catalogIds: text().array().default([]),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'release_note_pkey', columns: [t.id] }),
    uniqueIndex('release_note_commitSha_key').on(t.commitSha),
    index('release_note_publishedAt_idx').on(t.publishedAt),
  ],
);

export const deepseekBalanceSnapshot = pgTable(
  'deepseek_balance_snapshot',
  {
    id: text().notNull().$defaultFn(cuid),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    hourBucket: timestamp({ precision: 3 }).notNull(),
    currency: text().notNull(),
    isAvailable: boolean().notNull(),
    totalBalance: numeric({ precision: 14, scale: 4, mode: 'number' }).notNull(),
    grantedBalance: numeric({ precision: 14, scale: 4, mode: 'number' }).notNull(),
    toppedUpBalance: numeric({ precision: 14, scale: 4, mode: 'number' }).notNull(),
    source: text().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'deepseek_balance_snapshot_pkey', columns: [t.id] }),
    index('deepseek_balance_snapshot_currency_createdAt_idx').on(t.currency, t.createdAt),
    index('deepseek_balance_snapshot_createdAt_idx').on(t.createdAt),
    uniqueIndex('deepseek_balance_snapshot_currency_hourBucket_source_key').on(t.currency, t.hourBucket, t.source),
  ],
);

export const dbCensusSnapshot = pgTable(
  'db_census_snapshot',
  {
    month: char({ length: 7 }).notNull(),
    takenAt: timestamp({ precision: 3 }).notNull(),
    source: varchar({ length: 8 }).notNull(),
    data: jsonb().$type<JsonValue>().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'db_census_snapshot_pkey', columns: [t.month] })],
);

export const opsMetricMinute = pgTable(
  'ops_metric_minute',
  {
    id: bigserial({ mode: 'bigint' }),
    at: timestamp({ precision: 3 }).notNull(),
    metric: varchar({ length: 60 }).notNull(),
    dim: varchar({ length: 80 }).notNull().default(''),
    count: integer().notNull().default(0),
    p50: doublePrecision(),
    p95: doublePrecision(),
    p99: doublePrecision(),
    max: doublePrecision(),
    value: doublePrecision(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ops_metric_minute_pkey', columns: [t.id] }),
    index('ops_metric_minute_at_idx').on(t.at),
    uniqueIndex('ops_metric_minute_metric_dim_at_key').on(t.metric, t.dim, t.at),
  ],
);

export const opsAlarmOverride = pgTable(
  'ops_alarm_override',
  {
    key: varchar({ length: 160 }).notNull(),
    threshold: doublePrecision(),
    muted: boolean().notNull().default(false),
    updatedBy: text(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'ops_alarm_override_pkey', columns: [t.key] })],
);

export const opsDeployEvent = pgTable(
  'ops_deploy_event',
  {
    id: bigserial({ mode: 'bigint' }),
    at: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    sha: varchar({ length: 40 }).notNull(),
    status: varchar({ length: 20 }).notNull(),
    detail: varchar({ length: 300 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ops_deploy_event_pkey', columns: [t.id] }),
    index('ops_deploy_event_at_idx').on(t.at),
  ],
);

export const featureFlag = pgTable(
  'feature_flag',
  {
    key: varchar({ length: 64 }).notNull(),
    enabled: boolean().notNull().default(false),
    rolloutPercent: integer().notNull().default(100),
    description: varchar({ length: 280 }).notNull().default(''),
    updatedBy: text(),
    allowUserIds: text().array().default([]),
    denyUserIds: text().array().default([]),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'feature_flag_pkey', columns: [t.key] })],
);
