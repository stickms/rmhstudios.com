import { sql } from 'drizzle-orm';
import {
  bigint,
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
import { user } from './auth';

export const ladderPlatformEnum = pgEnum('LadderPlatform', [
  'greenhouse',
  'lever',
  'ashby',
  'smartrecruiters',
  'manual',
  'generic',
  'workday',
]);

export type LadderPlatform = (typeof ladderPlatformEnum.enumValues)[number];

export const ladderSourceStatusEnum = pgEnum('LadderSourceStatus', [
  'active',
  'unconfigured',
  'blocked',
  'error',
  'disabled',
]);

export type LadderSourceStatus = (typeof ladderSourceStatusEnum.enumValues)[number];

export const ladderJobStatusEnum = pgEnum('LadderJobStatus', ['active', 'expired', 'unknown']);

export type LadderJobStatus = (typeof ladderJobStatusEnum.enumValues)[number];

export const ladderRemoteStatusEnum = pgEnum('LadderRemoteStatus', ['onsite', 'hybrid', 'remote_us']);

export type LadderRemoteStatus = (typeof ladderRemoteStatusEnum.enumValues)[number];

export const ladderEmploymentTypeEnum = pgEnum('LadderEmploymentType', ['internship', 'full_time']);

export type LadderEmploymentType = (typeof ladderEmploymentTypeEnum.enumValues)[number];

export const ladderProgramTypeEnum = pgEnum('LadderProgramType', [
  'internship',
  'summer_analyst',
  'summer_associate',
  'analyst_program',
  'rotational_program',
  'new_grad',
  'leadership_development',
  'entry_level',
  'mba',
  'other',
]);

export type LadderProgramType = (typeof ladderProgramTypeEnum.enumValues)[number];

export const ladderEarlyCareerEnum = pgEnum('LadderEarlyCareer', ['yes', 'probable', 'no', 'unclear']);

export type LadderEarlyCareer = (typeof ladderEarlyCareerEnum.enumValues)[number];

export const ladderVerificationStatusEnum = pgEnum('LadderVerificationStatus', [
  'verified_active',
  'verified_probable',
  'unverified',
  'expired',
  'broken_link',
  'duplicate',
  'non_us_role',
  'blocked_or_inaccessible',
  'needs_manual_review',
]);

export type LadderVerificationStatus = (typeof ladderVerificationStatusEnum.enumValues)[number];

export const ladderReviewReasonEnum = pgEnum('LadderReviewReason', [
  'broken_link',
  'blocked',
  'js_required',
  'possible_duplicate',
  'ambiguous_early_career',
  'ambiguous_us_location',
  'low_confidence',
  'aggregator_unconfirmed',
  'mass_expiry_suspected',
]);

export type LadderReviewReason = (typeof ladderReviewReasonEnum.enumValues)[number];

export const ladderReviewStatusEnum = pgEnum('LadderReviewStatus', ['open', 'resolved', 'dismissed']);

export type LadderReviewStatus = (typeof ladderReviewStatusEnum.enumValues)[number];

export const ladderRunTriggerEnum = pgEnum('LadderRunTrigger', ['cron', 'manual']);

export type LadderRunTrigger = (typeof ladderRunTriggerEnum.enumValues)[number];

export const ladderKeywordTypeEnum = pgEnum('LadderKeywordType', ['boost', 'block']);

export type LadderKeywordType = (typeof ladderKeywordTypeEnum.enumValues)[number];

export const ladderJobActionTypeEnum = pgEnum('LadderJobActionType', ['saved', 'applied', 'ignored']);

export type LadderJobActionType = (typeof ladderJobActionTypeEnum.enumValues)[number];

export const ladderApplicationStatusEnum = pgEnum('LadderApplicationStatus', [
  'not_applied',
  'planning',
  'applied',
  'networking',
  'interviewing',
  'final_round',
  'rejected',
  'offer',
  'withdrawn',
]);

export type LadderApplicationStatus = (typeof ladderApplicationStatusEnum.enumValues)[number];

export const ladderAlertChannelEnum = pgEnum('LadderAlertChannel', ['in_app', 'email', 'discord', 'web_push']);

export type LadderAlertChannel = (typeof ladderAlertChannelEnum.enumValues)[number];

export const ladderAlertTypeEnum = pgEnum('LadderAlertType', [
  'immediate',
  'daily_digest',
  'weekly_digest',
  'deadline',
  'changed',
  'expired',
  'review_needed',
  'saved_search',
  'follow_up',
  'interview',
]);

export type LadderAlertType = (typeof ladderAlertTypeEnum.enumValues)[number];

export const ladderDigestFrequencyEnum = pgEnum('LadderDigestFrequency', ['immediate', 'daily', 'weekly']);

export type LadderDigestFrequency = (typeof ladderDigestFrequencyEnum.enumValues)[number];

export const ladderResumeParseStatusEnum = pgEnum('LadderResumeParseStatus', [
  'pending',
  'processing',
  'ready',
  'needs_correction',
  'failed',
]);

export type LadderResumeParseStatus = (typeof ladderResumeParseStatusEnum.enumValues)[number];

export const ladderResumeReviewStatusEnum = pgEnum('LadderResumeReviewStatus', [
  'pending',
  'processing',
  'complete',
  'failed',
]);

export type LadderResumeReviewStatus = (typeof ladderResumeReviewStatusEnum.enumValues)[number];

export const ladderAiTaskKindEnum = pgEnum('LadderAiTaskKind', [
  'resume_parse',
  'resume_review',
  'job_profile',
  'match_refresh',
]);

export type LadderAiTaskKind = (typeof ladderAiTaskKindEnum.enumValues)[number];

export const ladderAiTaskStatusEnum = pgEnum('LadderAiTaskStatus', ['queued', 'processing', 'complete', 'failed']);

export type LadderAiTaskStatus = (typeof ladderAiTaskStatusEnum.enumValues)[number];

export const ladderAlertDeliveryStatusEnum = pgEnum('LadderAlertDeliveryStatus', [
  'pending',
  'sent',
  'skipped',
  'failed',
]);

export type LadderAlertDeliveryStatus = (typeof ladderAlertDeliveryStatusEnum.enumValues)[number];

export const ladderCompany = pgTable(
  'ladder_company',
  {
    id: text().notNull().$defaultFn(cuid),
    name: text().notNull(),
    normalizedName: text().notNull(),
    industry: text().notNull(),
    firmType: text().notNull(),
    priorityLevel: integer().notNull().default(3),
    careerUrl: text(),
    usEarlyCareerUrl: text(),
    campusUrl: text(),
    notes: text(),
    enabled: boolean().notNull().default(true),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    ownerId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_company_pkey', columns: [t.id] }),
    uniqueIndex('ladder_company_normalizedName_key').on(t.normalizedName),
    index('ladder_company_ownerId_idx').on(t.ownerId),
    foreignKey({ name: 'ladder_company_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderSource = pgTable(
  'ladder_source',
  {
    id: text().notNull().$defaultFn(cuid),
    companyId: text().notNull(),
    platform: ladderPlatformEnum().notNull(),
    slug: text(),
    url: text(),
    status: ladderSourceStatusEnum().notNull().default('unconfigured'),
    config: jsonb().$type<JsonValue>(),
    lastAttemptAt: timestamp({ precision: 3 }),
    lastSuccessAt: timestamp({ precision: 3 }),
    lastProbedAt: timestamp({ precision: 3 }),
    nextProbeAt: timestamp({ precision: 3 }),
    consecutiveFailures: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_source_pkey', columns: [t.id] }),
    uniqueIndex('ladder_source_companyId_platform_slug_key').on(t.companyId, t.platform, t.slug),
    foreignKey({ name: 'ladder_source_companyId_fkey', columns: [t.companyId], foreignColumns: [ladderCompany.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderJob = pgTable(
  'ladder_job',
  {
    id: text().notNull().$defaultFn(cuid),
    companyId: text().notNull(),
    sourceId: text(),
    title: text().notNull(),
    normalizedTitle: text().notNull(),
    roleCategory: text(),
    programType: ladderProgramTypeEnum().notNull().default('other'),
    industry: text(),
    locationRaw: text(),
    city: text(),
    state: text(),
    country: text(),
    remoteStatus: ladderRemoteStatusEnum().notNull().default('onsite'),
    employmentType: ladderEmploymentTypeEnum().notNull().default('internship'),
    postingDate: timestamp({ precision: 3 }),
    applicationDeadline: timestamp({ precision: 3 }),
    startSeason: text(),
    graduationYearTarget: integer(),
    schoolYearTarget: text(),
    sourcePlatform: ladderPlatformEnum().notNull(),
    sourceUrl: text().notNull(),
    originalPostingUrl: text().notNull(),
    canonicalApplyUrl: text(),
    externalRequisitionId: text(),
    externalId: text(),
    descriptionSummary: text(),
    descriptionText: text(),
    fullDescription: text(),
    contentHash: text(),
    skills: text().array().notNull().default([]),
    compensationMin: integer(),
    compensationMax: integer(),
    compensationCurrency: text(),
    compensationInterval: text(),
    payMinAnnual: integer(),
    payMaxAnnual: integer(),
    payCurrency: varchar({ length: 3 }),
    payPeriod: varchar({ length: 8 }),
    sponsorshipStatus: text(),
    dedupeHash: text().notNull(),
    alternateUrls: text().array().default([]),
    matchingKeywords: text().array().default([]),
    status: ladderJobStatusEnum().notNull().default('unknown'),
    failedCheckCount: integer().notNull().default(0),
    earlyCareerScore: integer().notNull().default(0),
    earlyCareerClassification: ladderEarlyCareerEnum().notNull().default('unclear'),
    usLocationConfidence: integer().notNull().default(0),
    relevanceScoreBase: integer().notNull().default(0),
    urgencyFlag: boolean().notNull().default(false),
    discoveredAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastSeenAt: timestamp({ precision: 3 }),
    lastCheckedAt: timestamp({ precision: 3 }),
    lastVerifiedAt: timestamp({ precision: 3 }),
    ownerId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_job_pkey', columns: [t.id] }),
    index('ladder_job_status_earlyCareerClassification_idx').on(t.status, t.earlyCareerClassification),
    index('ladder_job_companyId_status_idx').on(t.companyId, t.status),
    index('ladder_job_dedupeHash_idx').on(t.dedupeHash),
    index('ladder_job_status_payMaxAnnual_idx').on(t.status, t.payMaxAnnual),
    index('ladder_job_ownerId_idx').on(t.ownerId),
    uniqueIndex('ladder_job_sourceId_externalId_key').on(t.sourceId, t.externalId),
    foreignKey({ name: 'ladder_job_companyId_fkey', columns: [t.companyId], foreignColumns: [ladderCompany.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_job_sourceId_fkey', columns: [t.sourceId], foreignColumns: [ladderSource.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_job_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderVerification = pgTable(
  'ladder_verification',
  {
    id: text().notNull().$defaultFn(cuid),
    jobId: text().notNull(),
    status: ladderVerificationStatusEnum().notNull(),
    confidence: integer().notNull(),
    evidence: text().notNull(),
    checkedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_verification_pkey', columns: [t.id] }),
    index('ladder_verification_jobId_checkedAt_idx').on(t.jobId, t.checkedAt),
    foreignKey({ name: 'ladder_verification_jobId_fkey', columns: [t.jobId], foreignColumns: [ladderJob.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderScrapeRun = pgTable(
  'ladder_scrape_run',
  {
    id: text().notNull().$defaultFn(cuid),
    trigger: ladderRunTriggerEnum().notNull(),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    finishedAt: timestamp({ precision: 3 }),
    discoveredCount: integer().notNull().default(0),
    newCount: integer().notNull().default(0),
    verifiedCount: integer().notNull().default(0),
    expiredCount: integer().notNull().default(0),
    errorCount: integer().notNull().default(0),
    stats: jsonb().$type<JsonValue>(),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'ladder_scrape_run_pkey', columns: [t.id] })],
);

export const ladderSourceError = pgTable(
  'ladder_source_error',
  {
    id: text().notNull().$defaultFn(cuid),
    runId: text().notNull(),
    sourceId: text().notNull(),
    errorClass: text().notNull(),
    message: text().notNull(),
    httpStatus: integer(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_source_error_pkey', columns: [t.id] }),
    foreignKey({ name: 'ladder_source_error_runId_fkey', columns: [t.runId], foreignColumns: [ladderScrapeRun.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_source_error_sourceId_fkey', columns: [t.sourceId], foreignColumns: [ladderSource.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderReviewTask = pgTable(
  'ladder_review_task',
  {
    id: text().notNull().$defaultFn(cuid),
    jobId: text(),
    sourceId: text(),
    reason: ladderReviewReasonEnum().notNull(),
    status: ladderReviewStatusEnum().notNull().default('open'),
    resolution: text(),
    resolvedById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    resolvedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_review_task_pkey', columns: [t.id] }),
    index('ladder_review_task_jobId_idx').on(t.jobId),
    index('ladder_review_task_sourceId_idx').on(t.sourceId),
    foreignKey({ name: 'ladder_review_task_jobId_fkey', columns: [t.jobId], foreignColumns: [ladderJob.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_review_task_sourceId_fkey', columns: [t.sourceId], foreignColumns: [ladderSource.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const ladderRelevanceRule = pgTable(
  'ladder_relevance_rule',
  {
    id: text().notNull().$defaultFn(cuid),
    key: text().notNull(),
    label: text().notNull(),
    weight: integer().notNull(),
    enabled: boolean().notNull().default(true),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_relevance_rule_pkey', columns: [t.id] }),
    uniqueIndex('ladder_relevance_rule_key_key').on(t.key),
  ],
);

export const ladderUserPrefs = pgTable(
  'ladder_user_prefs',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    relevanceThreshold: integer().notNull().default(60),
    preferredCities: text().array().default([]),
    preferredProgramTypes: ladderProgramTypeEnum().array().default([]),
    digestFrequency: ladderDigestFrequencyEnum().notNull().default('daily'),
    channelInApp: boolean().notNull().default(true),
    channelEmail: boolean().notNull().default(false),
    channelDiscord: boolean().notNull().default(false),
    discordUserId: text(),
    timezone: text().notNull().default('America/New_York'),
    quietHoursStart: integer(),
    quietHoursEnd: integer(),
    resumeMatchThreshold: integer(),
    calendarInFeed: boolean().notNull().default(false),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_user_prefs_pkey', columns: [t.id] }),
    uniqueIndex('ladder_user_prefs_userId_key').on(t.userId),
    foreignKey({ name: 'ladder_user_prefs_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderKeyword = pgTable(
  'ladder_keyword',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    keyword: text().notNull(),
    weight: integer().notNull().default(10),
    type: ladderKeywordTypeEnum().notNull().default('boost'),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_keyword_pkey', columns: [t.id] }),
    uniqueIndex('ladder_keyword_userId_keyword_type_key').on(t.userId, t.keyword, t.type),
    foreignKey({ name: 'ladder_keyword_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderWatchlistEntry = pgTable(
  'ladder_watchlist_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    companyId: text().notNull(),
    priority: integer().notNull().default(3),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_watchlist_entry_pkey', columns: [t.id] }),
    uniqueIndex('ladder_watchlist_entry_userId_companyId_key').on(t.userId, t.companyId),
    foreignKey({ name: 'ladder_watchlist_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'ladder_watchlist_entry_companyId_fkey',
      columns: [t.companyId],
      foreignColumns: [ladderCompany.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderJobAction = pgTable(
  'ladder_job_action',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    jobId: text().notNull(),
    action: ladderJobActionTypeEnum().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_job_action_pkey', columns: [t.id] }),
    uniqueIndex('ladder_job_action_userId_jobId_key').on(t.userId, t.jobId),
    index('ladder_job_action_jobId_idx').on(t.jobId),
    foreignKey({ name: 'ladder_job_action_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_job_action_jobId_fkey', columns: [t.jobId], foreignColumns: [ladderJob.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderApplication = pgTable(
  'ladder_application',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    jobId: text().notNull(),
    status: ladderApplicationStatusEnum().notNull().default('not_applied'),
    appliedDate: timestamp({ precision: 3 }),
    resumeVersion: text(),
    resumeVersionId: text(),
    coverLetter: text(),
    referralName: text(),
    contactEmail: text(),
    notes: text(),
    followUpDate: timestamp({ precision: 3 }),
    interviewDates: timestamp({ precision: 3 }).array().default([]),
    outcome: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_application_pkey', columns: [t.id] }),
    uniqueIndex('ladder_application_userId_jobId_key').on(t.userId, t.jobId),
    index('ladder_application_jobId_idx').on(t.jobId),
    foreignKey({ name: 'ladder_application_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_application_jobId_fkey', columns: [t.jobId], foreignColumns: [ladderJob.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'ladder_application_resumeVersionId_fkey',
      columns: [t.resumeVersionId],
      foreignColumns: [ladderResumeVersion.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const ladderOffer = pgTable(
  'ladder_offer',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    applicationId: text().notNull(),
    currency: varchar({ length: 3 }).notNull(),
    basePay: bigint({ mode: 'bigint' }).notNull(),
    payPeriod: varchar({ length: 6 }).notNull(),
    hoursPerWeek: integer(),
    bonusAmount: bigint({ mode: 'bigint' }),
    bonusPercent: integer(),
    signOn: bigint({ mode: 'bigint' }),
    equityGrant: bigint({ mode: 'bigint' }),
    equityYears: integer(),
    equityNote: varchar({ length: 300 }),
    location: varchar({ length: 120 }),
    remote: varchar({ length: 8 }),
    ptoDays: integer(),
    startDate: timestamp({ precision: 3 }),
    deadline: timestamp({ precision: 3 }),
    notes: varchar({ length: 2000 }),
    state: varchar({ length: 10 }).notNull().default('open'),
    revisions: jsonb().$type<JsonValue>().notNull().default([]),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_offer_pkey', columns: [t.id] }),
    uniqueIndex('ladder_offer_applicationId_key').on(t.applicationId),
    index('ladder_offer_userId_idx').on(t.userId),
    foreignKey({ name: 'ladder_offer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'ladder_offer_applicationId_fkey',
      columns: [t.applicationId],
      foreignColumns: [ladderApplication.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderAlert = pgTable(
  'ladder_alert',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    jobId: text().notNull(),
    channel: ladderAlertChannelEnum().notNull(),
    type: ladderAlertTypeEnum().notNull(),
    sentAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    readAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_alert_pkey', columns: [t.id] }),
    uniqueIndex('ladder_alert_userId_jobId_type_key').on(t.userId, t.jobId, t.type),
    foreignKey({ name: 'ladder_alert_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_alert_jobId_fkey', columns: [t.jobId], foreignColumns: [ladderJob.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderResume = pgTable(
  'ladder_resume',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    name: text().notNull(),
    activeVersionId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_resume_pkey', columns: [t.id] }),
    uniqueIndex('ladder_resume_activeVersionId_key').on(t.activeVersionId),
    index('ladder_resume_userId_updatedAt_idx').on(t.userId, t.updatedAt),
    foreignKey({ name: 'ladder_resume_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'ladder_resume_activeVersionId_fkey',
      columns: [t.activeVersionId],
      foreignColumns: [ladderResumeVersion.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const ladderResumeVersion = pgTable(
  'ladder_resume_version',
  {
    id: text().notNull().$defaultFn(cuid),
    resumeId: text().notNull(),
    userId: text().notNull(),
    versionNumber: integer().notNull(),
    storageKey: text().notNull(),
    filename: text().notNull(),
    mimeType: text().notNull(),
    sizeBytes: integer().notNull(),
    sha256: text().notNull(),
    parseStatus: ladderResumeParseStatusEnum().notNull().default('pending'),
    parseConfidence: integer(),
    extractedTextEncrypted: text(),
    redactedTextEncrypted: text(),
    confirmedProfile: jsonb().$type<JsonValue>(),
    confirmedAt: timestamp({ precision: 3 }),
    matchesRefreshedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_resume_version_pkey', columns: [t.id] }),
    index('ladder_resume_version_userId_createdAt_idx').on(t.userId, t.createdAt),
    index('ladder_resume_version_sha256_idx').on(t.sha256),
    uniqueIndex('ladder_resume_version_resumeId_versionNumber_key').on(t.resumeId, t.versionNumber),
    foreignKey({
      name: 'ladder_resume_version_resumeId_fkey',
      columns: [t.resumeId],
      foreignColumns: [ladderResume.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_resume_version_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderResumeReview = pgTable(
  'ladder_resume_review',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    resumeVersionId: text().notNull(),
    provider: text().notNull(),
    model: text().notNull(),
    status: ladderResumeReviewStatusEnum().notNull().default('pending'),
    profile: jsonb().$type<JsonValue>(),
    review: jsonb().$type<JsonValue>(),
    promptVersion: text().notNull().default('1'),
    schemaVersion: text().notNull().default('1'),
    error: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    completedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_resume_review_pkey', columns: [t.id] }),
    index('ladder_resume_review_userId_createdAt_idx').on(t.userId, t.createdAt),
    index('ladder_resume_review_resumeVersionId_createdAt_idx').on(t.resumeVersionId, t.createdAt),
    foreignKey({ name: 'ladder_resume_review_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'ladder_resume_review_resumeVersionId_fkey',
      columns: [t.resumeVersionId],
      foreignColumns: [ladderResumeVersion.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderJobProfile = pgTable(
  'ladder_job_profile',
  {
    id: text().notNull().$defaultFn(cuid),
    jobId: text().notNull(),
    profile: jsonb().$type<JsonValue>().notNull(),
    profileVersion: text().notNull().default('1'),
    sourceHash: text().notNull(),
    provider: text(),
    model: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_job_profile_pkey', columns: [t.id] }),
    uniqueIndex('ladder_job_profile_jobId_key').on(t.jobId),
    index('ladder_job_profile_sourceHash_idx').on(t.sourceHash),
    foreignKey({ name: 'ladder_job_profile_jobId_fkey', columns: [t.jobId], foreignColumns: [ladderJob.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderJobMatch = pgTable(
  'ladder_job_match',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    jobId: text().notNull(),
    resumeVersionId: text().notNull(),
    score: integer().notNull(),
    confidence: integer().notNull(),
    breakdown: jsonb().$type<JsonValue>().notNull(),
    matchedSkills: text().array().notNull().default([]),
    missingSkills: text().array().notNull().default([]),
    explanation: text(),
    scoreVersion: text().notNull().default('1'),
    feedback: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_job_match_pkey', columns: [t.id] }),
    index('ladder_job_match_userId_score_idx').on(t.userId, t.score),
    index('ladder_job_match_jobId_score_idx').on(t.jobId, t.score),
    uniqueIndex('ladder_job_match_resumeVersionId_jobId_key').on(t.resumeVersionId, t.jobId),
    foreignKey({ name: 'ladder_job_match_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_job_match_jobId_fkey', columns: [t.jobId], foreignColumns: [ladderJob.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'ladder_job_match_resumeVersionId_fkey',
      columns: [t.resumeVersionId],
      foreignColumns: [ladderResumeVersion.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderAiTask = pgTable(
  'ladder_ai_task',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text(),
    kind: ladderAiTaskKindEnum().notNull(),
    status: ladderAiTaskStatusEnum().notNull().default('queued'),
    provider: text(),
    resumeVersionId: text(),
    jobId: text(),
    inputRef: text(),
    outputRef: text(),
    dedupeKey: text(),
    attempts: integer().notNull().default(0),
    error: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    startedAt: timestamp({ precision: 3 }),
    finishedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_ai_task_pkey', columns: [t.id] }),
    uniqueIndex('ladder_ai_task_dedupeKey_key').on(t.dedupeKey),
    index('ladder_ai_task_status_createdAt_idx').on(t.status, t.createdAt),
    index('ladder_ai_task_userId_createdAt_idx').on(t.userId, t.createdAt),
    foreignKey({ name: 'ladder_ai_task_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'ladder_ai_task_resumeVersionId_fkey',
      columns: [t.resumeVersionId],
      foreignColumns: [ladderResumeVersion.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_ai_task_jobId_fkey', columns: [t.jobId], foreignColumns: [ladderJob.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderApplicationEvent = pgTable(
  'ladder_application_event',
  {
    id: text().notNull().$defaultFn(cuid),
    applicationId: text().notNull(),
    userId: text().notNull(),
    type: text().notNull(),
    fromStatus: ladderApplicationStatusEnum(),
    toStatus: ladderApplicationStatusEnum(),
    data: jsonb().$type<JsonValue>(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_application_event_pkey', columns: [t.id] }),
    index('ladder_application_event_applicationId_createdAt_idx').on(t.applicationId, t.createdAt),
    index('ladder_application_event_userId_createdAt_idx').on(t.userId, t.createdAt),
    foreignKey({
      name: 'ladder_application_event_applicationId_fkey',
      columns: [t.applicationId],
      foreignColumns: [ladderApplication.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_application_event_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderSavedSearch = pgTable(
  'ladder_saved_search',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    name: text().notNull(),
    filters: jsonb().$type<JsonValue>().notNull(),
    alertsOn: boolean().notNull().default(true),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_saved_search_pkey', columns: [t.id] }),
    index('ladder_saved_search_userId_updatedAt_idx').on(t.userId, t.updatedAt),
    foreignKey({ name: 'ladder_saved_search_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderAlertEvent = pgTable(
  'ladder_alert_event',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    jobId: text(),
    type: ladderAlertTypeEnum().notNull(),
    fingerprint: text().notNull(),
    payload: jsonb().$type<JsonValue>(),
    readAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_alert_event_pkey', columns: [t.id] }),
    index('ladder_alert_event_userId_createdAt_idx').on(t.userId, t.createdAt),
    uniqueIndex('ladder_alert_event_userId_type_fingerprint_key').on(t.userId, t.type, t.fingerprint),
    index('ladder_alert_event_jobId_idx').on(t.jobId),
    foreignKey({ name: 'ladder_alert_event_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_alert_event_jobId_fkey', columns: [t.jobId], foreignColumns: [ladderJob.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderAlertDelivery = pgTable(
  'ladder_alert_delivery',
  {
    id: text().notNull().$defaultFn(cuid),
    alertId: text().notNull(),
    channel: ladderAlertChannelEnum().notNull(),
    status: ladderAlertDeliveryStatusEnum().notNull().default('pending'),
    attempts: integer().notNull().default(0),
    lastError: text(),
    sentAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_alert_delivery_pkey', columns: [t.id] }),
    index('ladder_alert_delivery_status_createdAt_idx').on(t.status, t.createdAt),
    uniqueIndex('ladder_alert_delivery_alertId_channel_key').on(t.alertId, t.channel),
    foreignKey({
      name: 'ladder_alert_delivery_alertId_fkey',
      columns: [t.alertId],
      foreignColumns: [ladderAlertEvent.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderProductEvent = pgTable(
  'ladder_product_event',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text(),
    jobId: text(),
    type: text().notNull(),
    metadata: jsonb().$type<JsonValue>(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_product_event_pkey', columns: [t.id] }),
    index('ladder_product_event_type_createdAt_idx').on(t.type, t.createdAt),
    index('ladder_product_event_userId_createdAt_idx').on(t.userId, t.createdAt),
    index('ladder_product_event_jobId_idx').on(t.jobId),
    foreignKey({ name: 'ladder_product_event_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'ladder_product_event_jobId_fkey', columns: [t.jobId], foreignColumns: [ladderJob.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const ladderWorkerLease = pgTable(
  'ladder_worker_lease',
  {
    name: text().notNull(),
    ownerId: text().notNull(),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    heartbeatAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'ladder_worker_lease_pkey', columns: [t.name] })],
);

export const ladderAnswerBank = pgTable(
  'ladder_answer_bank',
  {
    userId: text().notNull(),
    workAuthorization: varchar({ length: 120 }),
    needsSponsorship: boolean(),
    noticePeriod: varchar({ length: 60 }),
    salaryExpectation: varchar({ length: 60 }),
    locationPreference: varchar({ length: 120 }),
    linkedinUrl: varchar({ length: 300 }),
    portfolioUrl: varchar({ length: 300 }),
    essays: jsonb().$type<JsonValue>().notNull().default([]),
    stories: jsonb().$type<JsonValue>().notNull().default([]),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_answer_bank_pkey', columns: [t.userId] }),
    foreignKey({ name: 'ladder_answer_bank_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderReferralOffer = pgTable(
  'ladder_referral_offer',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    companyName: varchar({ length: 120 }).notNull(),
    normalizedCompany: varchar({ length: 120 }).notNull(),
    roles: varchar({ length: 200 }).notNull(),
    note: varchar({ length: 500 }),
    capacity: integer().notNull().default(3),
    status: varchar({ length: 8 }).notNull().default('open'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_referral_offer_pkey', columns: [t.id] }),
    index('ladder_referral_offer_status_normalizedCompany_createdAt_idx').on(
      t.status,
      t.normalizedCompany,
      t.createdAt,
    ),
    index('ladder_referral_offer_userId_status_idx').on(t.userId, t.status),
    foreignKey({ name: 'ladder_referral_offer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderReferralRequest = pgTable(
  'ladder_referral_request',
  {
    id: text().notNull().$defaultFn(cuid),
    offerId: text().notNull(),
    applicantId: text().notNull(),
    pitch: varchar({ length: 600 }).notNull(),
    status: varchar({ length: 10 }).notNull().default('pending'),
    respondedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_referral_request_pkey', columns: [t.id] }),
    index('ladder_referral_request_offerId_status_createdAt_idx').on(t.offerId, t.status, t.createdAt),
    index('ladder_referral_request_applicantId_status_createdAt_idx').on(t.applicantId, t.status, t.createdAt),
    uniqueIndex('ladder_referral_request_offerId_applicantId_key').on(t.offerId, t.applicantId),
    foreignKey({
      name: 'ladder_referral_request_offerId_fkey',
      columns: [t.offerId],
      foreignColumns: [ladderReferralOffer.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'ladder_referral_request_applicantId_fkey',
      columns: [t.applicantId],
      foreignColumns: [user.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ladderInterviewReport = pgTable(
  'ladder_interview_report',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    companyId: text().notNull(),
    roleTitle: varchar({ length: 120 }).notNull(),
    rounds: integer().notNull(),
    questionTypes: text().array().default([]),
    outcome: varchar({ length: 10 }).notNull(),
    difficulty: integer().notNull(),
    body: varchar({ length: 2000 }),
    status: varchar({ length: 8 }).notNull().default('visible'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ladder_interview_report_pkey', columns: [t.id] }),
    index('ladder_interview_report_companyId_status_createdAt_idx').on(
      t.companyId,
      t.status,
      t.createdAt.desc().nullsFirst(),
    ),
    index('ladder_interview_report_userId_createdAt_idx').on(t.userId, t.createdAt),
    foreignKey({ name: 'ladder_interview_report_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'ladder_interview_report_companyId_fkey',
      columns: [t.companyId],
      foreignColumns: [ladderCompany.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
