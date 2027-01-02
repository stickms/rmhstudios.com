import { sql } from 'drizzle-orm';
import {
  boolean,
  check,
  date,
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
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue } from './columns';
import { user } from './auth';

export const doctrinePuzzleModeEnum = pgEnum('DoctrinePuzzleMode', [
  'ALIBI',
  'SPECTRUM',
  'OUTCAST',
  'CHAINLINK',
  'IMPOSTOR',
  'SAHUR_SPECIAL',
]);

export type DoctrinePuzzleMode = (typeof doctrinePuzzleModeEnum.enumValues)[number];

export const doctrineSafehouseTypeEnum = pgEnum('DoctrineSafehouseType', [
  'DEV_LOG',
  'BUILD',
  'POSTMORTEM',
  'DECISION',
  'RAW_FOOTAGE',
  'FINANCIAL',
  'VOTE',
]);

export type DoctrineSafehouseType = (typeof doctrineSafehouseTypeEnum.enumValues)[number];

export const doctrineDisclosureStatusEnum = pgEnum('DoctrineDisclosureStatus', [
  'CLASSIFIED',
  'TEASED',
  'DISCLOSED',
  'ARCHIVED',
]);

export type DoctrineDisclosureStatus = (typeof doctrineDisclosureStatusEnum.enumValues)[number];

export const doctrineIncidentSeverityEnum = pgEnum('DoctrineIncidentSeverity', [
  'COSMETIC',
  'DEGRADED',
  'CRITICAL',
  'CATASTROPHIC',
]);

export type DoctrineIncidentSeverity = (typeof doctrineIncidentSeverityEnum.enumValues)[number];

export const doctrineIncidentStatusEnum = pgEnum('DoctrineIncidentStatus', [
  'ACTIVE',
  'MITIGATED',
  'RESOLVED',
  'LEGENDARY',
]);

export type DoctrineIncidentStatus = (typeof doctrineIncidentStatusEnum.enumValues)[number];

export const doctrineReactionTypeEnum = pgEnum('DoctrineReactionType', [
  'FIRE',
  'BASED',
  'MID',
  'CRINGE',
  'TRASH',
  'TUNG',
]);

export type DoctrineReactionType = (typeof doctrineReactionTypeEnum.enumValues)[number];

export const doctrineReputation = pgTable(
  'doctrine_reputation',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    totalXp: integer().notNull().default(0),
    currentStreak: integer().notNull().default(0),
    longestStreak: integer().notNull().default(0),
    lastActiveAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    coalitionScore: doublePrecision().notNull().default(1),
    sahurCount: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_reputation_pkey', columns: [t.id] }),
    uniqueIndex('doctrine_reputation_userId_key').on(t.userId),
    index('doctrine_reputation_totalXp_idx').on(t.totalXp.desc().nullsFirst()),
    foreignKey({ name: 'doctrine_reputation_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const doctrineReputationLedger = pgTable(
  'doctrine_reputation_ledger',
  {
    id: text().notNull().$defaultFn(cuid),
    reputationId: text().notNull(),
    action: text().notNull(),
    xpDelta: integer().notNull(),
    reason: text().notNull(),
    metadata: jsonb().$type<JsonValue>(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_reputation_ledger_pkey', columns: [t.id] }),
    index('doctrine_reputation_ledger_reputationId_createdAt_idx').on(t.reputationId, t.createdAt.desc().nullsFirst()),
    foreignKey({
      name: 'doctrine_reputation_ledger_reputationId_fkey',
      columns: [t.reputationId],
      foreignColumns: [doctrineReputation.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const doctrinePuzzle = pgTable(
  'doctrine_puzzle',
  {
    id: text().notNull().$defaultFn(cuid),
    mode: doctrinePuzzleModeEnum().notNull(),
    date: date({ mode: 'date' }).notNull(),
    seed: integer().notNull(),
    data: jsonb().$type<JsonValue>().notNull(),
    difficulty: smallint().notNull(),
    resetsAt: timestamp({ precision: 3 }).notNull(),
    isSahur: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_puzzle_pkey', columns: [t.id] }),
    index('doctrine_puzzle_date_idx').on(t.date.desc().nullsFirst()),
    uniqueIndex('doctrine_puzzle_mode_date_key').on(t.mode, t.date),
  ],
);

export const doctrinePuzzleSubmission = pgTable(
  'doctrine_puzzle_submission',
  {
    id: text().notNull().$defaultFn(cuid),
    puzzleId: text().notNull(),
    userId: text().notNull(),
    answer: jsonb().$type<JsonValue>().notNull(),
    timeMs: integer().notNull(),
    attempts: integer().notNull(),
    correct: boolean().notNull(),
    score: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_puzzle_submission_pkey', columns: [t.id] }),
    index('doctrine_puzzle_submission_puzzleId_score_idx').on(t.puzzleId, t.score.desc().nullsFirst()),
    index('doctrine_puzzle_submission_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    uniqueIndex('doctrine_puzzle_submission_puzzleId_userId_key').on(t.puzzleId, t.userId),
    foreignKey({
      name: 'doctrine_puzzle_submission_puzzleId_fkey',
      columns: [t.puzzleId],
      foreignColumns: [doctrinePuzzle.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'doctrine_puzzle_submission_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const doctrinePuzzleReplay = pgTable(
  'doctrine_puzzle_replay',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    mode: doctrinePuzzleModeEnum().notNull(),
    seed: integer().notNull(),
    data: jsonb().$type<JsonValue>().notNull(),
    difficulty: smallint().notNull(),
    answer: jsonb().$type<JsonValue>(),
    timeMs: integer(),
    attempts: integer(),
    correct: boolean(),
    score: integer(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_puzzle_replay_pkey', columns: [t.id] }),
    index('doctrine_puzzle_replay_userId_mode_createdAt_idx').on(t.userId, t.mode, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'doctrine_puzzle_replay_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const doctrineSafehouseContent = pgTable(
  'doctrine_safehouse_content',
  {
    id: text().notNull().$defaultFn(cuid),
    type: doctrineSafehouseTypeEnum().notNull(),
    title: text().notNull(),
    body: text().notNull(),
    minTier: text().notNull().default('INSIDER'),
    authorId: text().notNull(),
    mediaUrls: text().array(),
    publishedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_safehouse_content_pkey', columns: [t.id] }),
    index('doctrine_safehouse_content_minTier_publishedAt_idx').on(t.minTier, t.publishedAt.desc().nullsFirst()),
  ],
);

export const doctrineAccessLog = pgTable(
  'doctrine_access_log',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    contentId: text().notNull(),
    viewedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_access_log_pkey', columns: [t.id] }),
    index('doctrine_access_log_contentId_idx').on(t.contentId),
    uniqueIndex('doctrine_access_log_userId_contentId_key').on(t.userId, t.contentId),
    foreignKey({ name: 'doctrine_access_log_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
    foreignKey({
      name: 'doctrine_access_log_contentId_fkey',
      columns: [t.contentId],
      foreignColumns: [doctrineSafehouseContent.id],
    })
      .onDelete('restrict')
      .onUpdate('cascade'),
  ],
);

export const doctrineDisclosure = pgTable(
  'doctrine_disclosure',
  {
    id: text().notNull().$defaultFn(cuid),
    codename: text().notNull(),
    publicTitle: text().notNull(),
    content: text().notNull(),
    narrative: text().notNull(),
    minTierTeaser: text().notNull().default('OPERATOR'),
    status: doctrineDisclosureStatusEnum().notNull().default('CLASSIFIED'),
    scheduledAt: timestamp({ precision: 3 }),
    teasedAt: timestamp({ precision: 3 }),
    disclosedAt: timestamp({ precision: 3 }),
    mediaUrls: text().array(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_disclosure_pkey', columns: [t.id] }),
    index('doctrine_disclosure_status_scheduledAt_idx').on(t.status, t.scheduledAt),
  ],
);

export const doctrineRecruitmentCode = pgTable(
  'doctrine_recruitment_code',
  {
    id: text().notNull().$defaultFn(cuid),
    code: text().notNull(),
    recruiterId: text().notNull(),
    personalMessage: text().notNull(),
    targetSkills: text().array(),
    uses: integer().notNull().default(0),
    maxUses: integer().notNull().default(5),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    convertedIds: text().array(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_recruitment_code_pkey', columns: [t.id] }),
    uniqueIndex('doctrine_recruitment_code_code_key').on(t.code),
    index('doctrine_recruitment_code_recruiterId_idx').on(t.recruiterId),
    foreignKey({
      name: 'doctrine_recruitment_code_recruiterId_fkey',
      columns: [t.recruiterId],
      foreignColumns: [user.id],
    })
      .onDelete('restrict')
      .onUpdate('cascade'),
  ],
);

export const doctrineIncident = pgTable(
  'doctrine_incident',
  {
    id: text().notNull().$defaultFn(cuid),
    codename: text().notNull(),
    severity: doctrineIncidentSeverityEnum().notNull(),
    title: text().notNull(),
    narrative: text().notNull(),
    status: doctrineIncidentStatusEnum().notNull().default('ACTIVE'),
    firstReporterId: text(),
    postmortemId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    resolvedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_incident_pkey', columns: [t.id] }),
    index('doctrine_incident_status_createdAt_idx').on(t.status, t.createdAt.desc().nullsFirst()),
  ],
);

export const doctrineIncidentEvent = pgTable(
  'doctrine_incident_event',
  {
    id: text().notNull().$defaultFn(cuid),
    incidentId: text().notNull(),
    type: text().notNull(),
    message: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_incident_event_pkey', columns: [t.id] }),
    index('doctrine_incident_event_incidentId_createdAt_idx').on(t.incidentId, t.createdAt),
    foreignKey({
      name: 'doctrine_incident_event_incidentId_fkey',
      columns: [t.incidentId],
      foreignColumns: [doctrineIncident.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const doctrineIncidentReport = pgTable(
  'doctrine_incident_report',
  {
    id: text().notNull().$defaultFn(cuid),
    incidentId: text().notNull(),
    userId: text().notNull(),
    message: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_incident_report_pkey', columns: [t.id] }),
    index('doctrine_incident_report_incidentId_idx').on(t.incidentId),
    foreignKey({
      name: 'doctrine_incident_report_incidentId_fkey',
      columns: [t.incidentId],
      foreignColumns: [doctrineIncident.id],
    })
      .onDelete('restrict')
      .onUpdate('cascade'),
    foreignKey({ name: 'doctrine_incident_report_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
  ],
);

export const doctrineReaction = pgTable(
  'doctrine_reaction',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    reaction: doctrineReactionTypeEnum().notNull(),
    safehouseId: text(),
    disclosureId: text(),
    incidentId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_reaction_pkey', columns: [t.id] }),
    uniqueIndex('doctrine_reaction_userId_safehouseId_key').on(t.userId, t.safehouseId),
    uniqueIndex('doctrine_reaction_userId_disclosureId_key').on(t.userId, t.disclosureId),
    uniqueIndex('doctrine_reaction_userId_incidentId_key').on(t.userId, t.incidentId),
    index('doctrine_reaction_incidentId_idx').on(t.incidentId),
    foreignKey({ name: 'doctrine_reaction_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
    foreignKey({
      name: 'doctrine_reaction_safehouseId_fkey',
      columns: [t.safehouseId],
      foreignColumns: [doctrineSafehouseContent.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({
      name: 'doctrine_reaction_disclosureId_fkey',
      columns: [t.disclosureId],
      foreignColumns: [doctrineDisclosure.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({
      name: 'doctrine_reaction_incidentId_fkey',
      columns: [t.incidentId],
      foreignColumns: [doctrineIncident.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const doctrineSahurSession = pgTable(
  'doctrine_sahur_session',
  {
    id: text().notNull().$defaultFn(cuid),
    dateKey: text().notNull(),
    timezone: text().notNull(),
    activatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    deactivatedAt: timestamp({ precision: 3 }),
    participantCount: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'doctrine_sahur_session_pkey', columns: [t.id] }),
    uniqueIndex('doctrine_sahur_session_dateKey_timezone_key').on(t.dateKey, t.timezone),
    check('doctrine_sahur_session_pkey_exists', sql`true`),
  ],
);
