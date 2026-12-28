import { sql } from 'drizzle-orm';
import {
  boolean,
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
  text,
  timestamp,
  uniqueIndex,
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue } from './columns';
import { user } from './auth';

export const medDegreeEnum = pgEnum('MedDegree', ['MD', 'DO']);

export type MedDegree = (typeof medDegreeEnum.enumValues)[number];

export const medProgramEnum = pgEnum('MedProgram', ['REG', 'PHD']);

export type MedProgram = (typeof medProgramEnum.enumValues)[number];

export const medMilestoneTypeEnum = pgEnum('MedMilestoneType', [
  'SUBMITTED',
  'COMPLETE',
  'SECONDARY',
  'SECONDARY_SUBMITTED',
  'INTERVIEW',
  'WAITLIST',
  'REJECTION',
  'ACCEPTANCE',
  'MATRICULATED',
  'WITHDRAWN',
  'HOLD',
]);

export type MedMilestoneType = (typeof medMilestoneTypeEnum.enumValues)[number];

export const medProgramFilterEnum = pgEnum('MedProgramFilter', ['ALL', 'REG', 'PHD']);

export type MedProgramFilter = (typeof medProgramFilterEnum.enumValues)[number];

export const medListProgramEnum = pgEnum('MedListProgram', ['ANY', 'REG', 'PHD']);

export type MedListProgram = (typeof medListProgramEnum.enumValues)[number];

export const medEventTypeEnum = pgEnum('MedEventType', [
  'SECONDARY',
  'INTERVIEW',
  'WAITLIST',
  'REJECTION',
  'ACCEPTANCE',
  'WITHDRAWN',
  'HOLD',
]);

export type MedEventType = (typeof medEventTypeEnum.enumValues)[number];

export const medResidenceEnum = pgEnum('MedResidence', ['GLOBAL', 'IN_STATE', 'OUT_OF_STATE']);

export type MedResidence = (typeof medResidenceEnum.enumValues)[number];

export const medSourceEnum = pgEnum('MedSource', ['CYCLETRACK', 'ADMIT', 'SDN', 'MDAPPLICANTS', 'RMH']);

export type MedSource = (typeof medSourceEnum.enumValues)[number];

export const medRunStatusEnum = pgEnum('MedRunStatus', ['RUNNING', 'OK', 'PARTIAL', 'FAILED']);

export type MedRunStatus = (typeof medRunStatusEnum.enumValues)[number];

export const medRunTriggerEnum = pgEnum('MedRunTrigger', ['CRON', 'MANUAL', 'BOOTSTRAP']);

export type MedRunTrigger = (typeof medRunTriggerEnum.enumValues)[number];

export const medForecastModeEnum = pgEnum('MedForecastMode', ['FULL', 'EARLY', 'NONE']);

export type MedForecastMode = (typeof medForecastModeEnum.enumValues)[number];

export const medQaLimitStatusEnum = pgEnum('MedQaLimitStatus', ['PENDING', 'APPROVED', 'DECLINED', 'REVOKED']);

export type MedQaLimitStatus = (typeof medQaLimitStatusEnum.enumValues)[number];

export const medPromptSourceEnum = pgEnum('MedPromptSource', ['ADMIT', 'SDN', 'SCHOOL']);

export type MedPromptSource = (typeof medPromptSourceEnum.enumValues)[number];

export const medLimitKindEnum = pgEnum('MedLimitKind', ['WORDS', 'CHARS']);

export type MedLimitKind = (typeof medLimitKindEnum.enumValues)[number];

export const medCheckStatusEnum = pgEnum('MedCheckStatus', ['OK', 'EMPTY', 'UNAVAILABLE']);

export type MedCheckStatus = (typeof medCheckStatusEnum.enumValues)[number];

export const medFactSourceEnum = pgEnum('MedFactSource', [
  'AAMC_MSAR_REPORT',
  'SCHOOL_PROFILE',
  'ADMIT',
  'SCHOOL_PAGE',
  'NIH_REPORTER',
]);

export type MedFactSource = (typeof medFactSourceEnum.enumValues)[number];

export const medSchool = pgTable(
  'med_school',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: text().notNull(),
    name: text().notNull(),
    shortName: text().notNull(),
    degree: medDegreeEnum().notNull(),
    city: text().notNull(),
    state: text().notNull(),
    country: text().notNull().default('US'),
    website: text(),
    interviewFormat: text(),
    interviewType: text(),
    active: boolean().notNull().default(true),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_school_pkey', columns: [t.id] }),
    uniqueIndex('med_school_slug_key').on(t.slug),
    index('med_school_degree_state_idx').on(t.degree, t.state),
  ],
);

export const medSchoolAlias = pgTable(
  'med_school_alias',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    source: medSourceEnum().notNull(),
    sourceKey: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_school_alias_pkey', columns: [t.id] }),
    index('med_school_alias_schoolId_idx').on(t.schoolId),
    uniqueIndex('med_school_alias_source_sourceKey_key').on(t.source, t.sourceKey),
    foreignKey({ name: 'med_school_alias_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSchoolAliasMiss = pgTable(
  'med_school_alias_miss',
  {
    id: text().notNull().$defaultFn(cuid),
    source: medSourceEnum().notNull(),
    sourceKey: text().notNull(),
    firstSeenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastSeenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    seenCount: integer().notNull().default(1),
    resolvedSchoolId: text(),
    ignored: boolean().notNull().default(false),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_school_alias_miss_pkey', columns: [t.id] }),
    uniqueIndex('med_school_alias_miss_source_sourceKey_key').on(t.source, t.sourceKey),
  ],
);

export const medCycle = pgTable(
  'med_cycle',
  {
    cycleYear: integer().notNull(),
    amcasOpensOn: date({ mode: 'date' }),
    amcasSubmitOn: date({ mode: 'date' }),
    aacomasOpensOn: date({ mode: 'date' }),
    dayZeroOn: date({ mode: 'date' }).notNull(),
    dateEstimated: boolean().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'med_cycle_pkey', columns: [t.cycleYear] })],
);

export const medCycleCount = pgTable(
  'med_cycle_count',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    program: medProgramEnum().notNull(),
    cycleYear: integer().notNull(),
    date: date({ mode: 'date' }).notNull(),
    eventType: medEventTypeEnum().notNull(),
    source: medSourceEnum().notNull(),
    count: integer().notNull(),
    contributors: integer(),
    publishedCount: integer(),
    publishedContributors: integer(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_cycle_count_pkey', columns: [t.id] }),
    index('med_cycle_count_schoolId_cycleYear_idx').on(t.schoolId, t.cycleYear),
    index('med_cycle_count_cycleYear_date_idx').on(t.cycleYear, t.date),
    uniqueIndex('med_cycle_count_schoolId_program_cycleYear_date_eventType_s_key').on(
      t.schoolId,
      t.program,
      t.cycleYear,
      t.date,
      t.eventType,
      t.source,
    ),
    foreignKey({ name: 'med_cycle_count_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medCycleEvent = pgTable(
  'med_cycle_event',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    cycleYear: integer().notNull(),
    program: medProgramEnum(),
    eventType: medEventTypeEnum().notNull(),
    occurredAt: timestamp({ precision: 3 }).notNull(),
    source: medSourceEnum().notNull(),
    dedupeHash: text().notNull(),
    inState: boolean(),
    ingestedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_cycle_event_pkey', columns: [t.id] }),
    uniqueIndex('med_cycle_event_dedupeHash_key').on(t.dedupeHash),
    index('med_cycle_event_occurredAt_idx').on(t.occurredAt),
    index('med_cycle_event_schoolId_cycleYear_program_idx').on(t.schoolId, t.cycleYear, t.program),
    foreignKey({ name: 'med_cycle_event_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSchoolStats = pgTable(
  'med_school_stats',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    source: medSourceEnum().notNull().default('CYCLETRACK'),
    residence: medResidenceEnum().notNull().default('GLOBAL'),
    program: medProgramEnum(),
    cycleYear: integer().notNull(),
    gpaMedian: doublePrecision(),
    gpaLow: doublePrecision(),
    gpaHigh: doublePrecision(),
    mcatMedian: integer(),
    mcatLow: integer(),
    mcatHigh: integer(),
    interviewToAcceptancePct: doublePrecision(),
    applicationToInterviewPct: doublePrecision(),
    applicationCount: integer(),
    interviewCount: integer(),
    admittedCount: integer(),
    contributors: integer(),
    researchHours: doublePrecision(),
    clinicalHours: doublePrecision(),
    nonClinicalHours: doublePrecision(),
    firstSecondaryOn: date({ mode: 'date' }),
    firstInterviewOn: date({ mode: 'date' }),
    firstAcceptanceOn: date({ mode: 'date' }),
    sourceUpdatedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_school_stats_pkey', columns: [t.id] }),
    index('med_school_stats_schoolId_cycleYear_source_idx').on(t.schoolId, t.cycleYear, t.source),
    uniqueIndex('med_school_stats_schoolId_program_cycleYear_source_residenc_key').on(
      t.schoolId,
      t.program,
      t.cycleYear,
      t.source,
      t.residence,
    ),
    foreignKey({ name: 'med_school_stats_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medInterviewQuestion = pgTable(
  'med_interview_question',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    text: text().notNull(),
    source: medSourceEnum().notNull(),
    votes: integer(),
    cycleYear: integer(),
    dedupeHash: text().notNull(),
    ingestedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_interview_question_pkey', columns: [t.id] }),
    uniqueIndex('med_interview_question_dedupeHash_key').on(t.dedupeHash),
    index('med_interview_question_schoolId_source_idx').on(t.schoolId, t.source),
    foreignKey({ name: 'med_interview_question_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medInterviewProfile = pgTable(
  'med_interview_profile',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    source: medSourceEnum().notNull(),
    format: text(),
    fileType: text(),
    avgDifficulty: doublePrecision(),
    interviewCount: integer(),
    feedbackPositive: text().array(),
    feedbackNegative: text().array(),
    feedbackBefore: text().array(),
    fetchedAt: timestamp({ precision: 3 }).notNull(),
    interviewStyle: text(),
    interviewLength: text(),
    avgStress: doublePrecision(),
    avgImpression: doublePrecision(),
    inStateCount: integer(),
    outOfStateCount: integer(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_interview_profile_pkey', columns: [t.id] }),
    uniqueIndex('med_interview_profile_schoolId_source_key').on(t.schoolId, t.source),
    foreignKey({ name: 'med_interview_profile_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSdnThread = pgTable(
  'med_sdn_thread',
  {
    threadId: integer().notNull(),
    slug: text().notNull(),
    schoolId: text().notNull(),
    cycleYear: integer().notNull(),
    degree: medDegreeEnum().notNull(),
    archive: boolean().notNull().default(false),
    repliesSeen: integer().notNull().default(0),
    repliesDone: integer().notNull().default(-1),
    lastActivityAt: timestamp({ precision: 3 }),
    cursorPage: integer().notNull().default(1),
    cursorPostHash: text(),
    postsProcessed: integer().notNull().default(0),
    parkedAt: timestamp({ precision: 3 }),
    failCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_sdn_thread_pkey', columns: [t.threadId] }),
    index('med_sdn_thread_archive_cycleYear_idx').on(t.archive, t.cycleYear),
    index('med_sdn_thread_schoolId_cycleYear_idx').on(t.schoolId, t.cycleYear),
    foreignKey({ name: 'med_sdn_thread_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSourceRun = pgTable(
  'med_source_run',
  {
    id: text().notNull().$defaultFn(cuid),
    source: medSourceEnum().notNull(),
    job: text().notNull(),
    trigger: medRunTriggerEnum().notNull(),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    finishedAt: timestamp({ precision: 3 }),
    status: medRunStatusEnum().notNull(),
    stats: jsonb().$type<JsonValue>(),
    error: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_source_run_pkey', columns: [t.id] }),
    index('med_source_run_source_job_startedAt_idx').on(t.source, t.job, t.startedAt),
  ],
);

export const medTrackerCycle = pgTable(
  'med_tracker_cycle',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    cycleYear: integer().notNull(),
    homeState: varchar({ length: 2 }),
    shareAnonymously: boolean().notNull().default(false),
    everShared: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_tracker_cycle_pkey', columns: [t.id] }),
    uniqueIndex('med_tracker_cycle_userId_cycleYear_key').on(t.userId, t.cycleYear),
    foreignKey({ name: 'med_tracker_cycle_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medTrackerApplication = pgTable(
  'med_tracker_application',
  {
    id: text().notNull().$defaultFn(cuid),
    cycleId: text().notNull(),
    schoolId: text().notNull(),
    program: medProgramEnum().notNull(),
    notes: varchar({ length: 1000 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_tracker_application_pkey', columns: [t.id] }),
    index('med_tracker_application_schoolId_idx').on(t.schoolId),
    uniqueIndex('med_tracker_application_cycleId_schoolId_program_key').on(t.cycleId, t.schoolId, t.program),
    foreignKey({
      name: 'med_tracker_application_cycleId_fkey',
      columns: [t.cycleId],
      foreignColumns: [medTrackerCycle.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'med_tracker_application_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medTrackerMilestone = pgTable(
  'med_tracker_milestone',
  {
    id: text().notNull().$defaultFn(cuid),
    applicationId: text().notNull(),
    type: medMilestoneTypeEnum().notNull(),
    date: date({ mode: 'date' }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_tracker_milestone_pkey', columns: [t.id] }),
    uniqueIndex('med_tracker_milestone_applicationId_type_key').on(t.applicationId, t.type),
    foreignKey({
      name: 'med_tracker_milestone_applicationId_fkey',
      columns: [t.applicationId],
      foreignColumns: [medTrackerApplication.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSchoolList = pgTable(
  'med_school_list',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    name: varchar({ length: 60 }).notNull(),
    position: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_school_list_pkey', columns: [t.id] }),
    index('med_school_list_userId_position_idx').on(t.userId, t.position),
    foreignKey({ name: 'med_school_list_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSchoolListItem = pgTable(
  'med_school_list_item',
  {
    id: text().notNull().$defaultFn(cuid),
    listId: text().notNull(),
    schoolId: text().notNull(),
    program: medListProgramEnum().notNull().default('ANY'),
    position: integer().notNull(),
    note: varchar({ length: 500 }),
    addedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_school_list_item_pkey', columns: [t.id] }),
    index('med_school_list_item_listId_position_idx').on(t.listId, t.position),
    index('med_school_list_item_schoolId_idx').on(t.schoolId),
    uniqueIndex('med_school_list_item_listId_schoolId_program_key').on(t.listId, t.schoolId, t.program),
    foreignKey({ name: 'med_school_list_item_listId_fkey', columns: [t.listId], foreignColumns: [medSchoolList.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'med_school_list_item_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medUserPrefs = pgTable(
  'med_user_prefs',
  {
    userId: text().notNull(),
    programFilter: medProgramFilterEnum().notNull().default('ALL'),
    degree: medDegreeEnum(),
    homeState: varchar({ length: 2 }),
    chartCategories: medEventTypeEnum().array().default([]),
    programs: text().array().default([]),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_user_prefs_pkey', columns: [t.userId] }),
    foreignKey({ name: 'med_user_prefs_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medAdmitMember = pgTable(
  'med_admit_member',
  {
    memberHash: text().notNull(),
    state: text().notNull().default('DONE'),
    attempts: integer().notNull().default(0),
    personAt: timestamp({ precision: 3 }),
    personProfileAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_admit_member_pkey', columns: [t.memberHash] }),
    index('med_admit_member_updatedAt_idx').on(t.updatedAt),
  ],
);

export const medAdmitPersonProfile = pgTable(
  'med_admit_person_profile',
  {
    personHash: text().notNull(),
    program: medProgramEnum(),
    cycleYear: integer().notNull(),
    gpa: doublePrecision(),
    mcat: integer(),
    profile: jsonb().$type<JsonValue>().notNull(),
    fetchedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_admit_person_profile_pkey', columns: [t.personHash] }),
    index('med_admit_person_profile_cycleYear_idx').on(t.cycleYear),
  ],
);

export const medAdmitPersonEvent = pgTable(
  'med_admit_person_event',
  {
    id: text().notNull().$defaultFn(cuid),
    personHash: text().notNull(),
    schoolId: text().notNull(),
    cycleYear: integer().notNull(),
    program: medProgramEnum(),
    eventType: medEventTypeEnum().notNull(),
    occurredAt: timestamp({ precision: 3 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_admit_person_event_pkey', columns: [t.id] }),
    index('med_admit_person_event_schoolId_cycleYear_eventType_idx').on(t.schoolId, t.cycleYear, t.eventType),
    uniqueIndex('med_admit_person_event_personHash_schoolId_cycleYear_eventT_key').on(
      t.personHash,
      t.schoolId,
      t.cycleYear,
      t.eventType,
    ),
    foreignKey({ name: 'med_admit_person_event_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medAdmitCycleTotal = pgTable(
  'med_admit_cycle_total',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    cycleYear: integer().notNull(),
    applications: integer(),
    interviews: integer(),
    acceptances: integer(),
    rejections: integer(),
    fetchedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_admit_cycle_total_pkey', columns: [t.id] }),
    uniqueIndex('med_admit_cycle_total_schoolId_cycleYear_key').on(t.schoolId, t.cycleYear),
    foreignKey({ name: 'med_admit_cycle_total_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medAdmitForumThread = pgTable(
  'med_admit_forum_thread',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    cycleYear: integer().notNull(),
    remoteCount: integer().notNull().default(0),
    cursorOffset: integer().notNull().default(0),
    cursorPostHash: text(),
    postsProcessed: integer().notNull().default(0),
    lastPostAt: timestamp({ precision: 3 }),
    parkedAt: timestamp({ precision: 3 }),
    failCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_admit_forum_thread_pkey', columns: [t.id] }),
    index('med_admit_forum_thread_cycleYear_idx').on(t.cycleYear),
    uniqueIndex('med_admit_forum_thread_schoolId_cycleYear_key').on(t.schoolId, t.cycleYear),
    foreignKey({ name: 'med_admit_forum_thread_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medRequestBudget = pgTable(
  'med_request_budget',
  {
    key: text().notNull(),
    day: date({ mode: 'date' }).notNull(),
    requests: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'med_request_budget_pkey', columns: [t.key, t.day] })],
);

export const medForecast = pgTable(
  'med_forecast',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    program: medProgramEnum().notNull(),
    cycleYear: integer().notNull(),
    eventType: medEventTypeEnum().notNull(),
    modelVersion: integer().notNull(),
    mode: medForecastModeEnum().notNull(),
    source: medSourceEnum().notNull(),
    asOf: date({ mode: 'date' }).notNull(),
    computedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    curve: jsonb().$type<JsonValue>().notNull(),
    summary: jsonb().$type<JsonValue>().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_forecast_pkey', columns: [t.id] }),
    index('med_forecast_cycleYear_idx').on(t.cycleYear),
    uniqueIndex('med_forecast_schoolId_program_cycleYear_eventType_source_key').on(
      t.schoolId,
      t.program,
      t.cycleYear,
      t.eventType,
      t.source,
    ),
    foreignKey({ name: 'med_forecast_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medWaitCurve = pgTable(
  'med_wait_curve',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    program: medProgramEnum().notNull(),
    asOf: date({ mode: 'date' }).notNull(),
    computedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    members: integer().notNull(),
    invited: integer().notNull(),
    maxDay: integer().notNull(),
    curve: jsonb().$type<JsonValue>().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_wait_curve_pkey', columns: [t.id] }),
    uniqueIndex('med_wait_curve_schoolId_program_key').on(t.schoolId, t.program),
    foreignKey({ name: 'med_wait_curve_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medQaLimitRequest = pgTable(
  'med_qa_limit_request',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    status: medQaLimitStatusEnum().notNull().default('PENDING'),
    note: varchar({ length: 500 }).notNull().default(''),
    adminNote: varchar({ length: 500 }).notNull().default(''),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    decidedAt: timestamp({ precision: 3 }),
    decidedBy: text(),
    revokedAt: timestamp({ precision: 3 }),
    revokedBy: text(),
    revokeNote: varchar({ length: 500 }).notNull().default(''),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_qa_limit_request_pkey', columns: [t.id] }),
    index('med_qa_limit_request_userId_createdAt_idx').on(t.userId, t.createdAt),
    index('med_qa_limit_request_status_createdAt_idx').on(t.status, t.createdAt),
    uniqueIndex('med_qa_limit_request_one_pending')
      .on(t.userId)
      .where(sql`(status = 'PENDING'::"MedQaLimitStatus")`),
    uniqueIndex('med_qa_limit_request_one_approved')
      .on(t.userId)
      .where(sql`(status = 'APPROVED'::"MedQaLimitStatus")`),
    foreignKey({ name: 'med_qa_limit_request_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSecondaryPrompt = pgTable(
  'med_secondary_prompt',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    program: medProgramEnum().notNull(),
    key: text().notNull(),
    text: text().notNull(),
    themes: text().array(),
    themesVersion: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_secondary_prompt_pkey', columns: [t.id] }),
    uniqueIndex('med_secondary_prompt_schoolId_program_key_key').on(t.schoolId, t.program, t.key),
    foreignKey({ name: 'med_secondary_prompt_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSecondaryObservation = pgTable(
  'med_secondary_observation',
  {
    id: text().notNull().$defaultFn(cuid),
    promptId: text().notNull(),
    cycleYear: integer().notNull(),
    source: medPromptSourceEnum().notNull(),
    limitKind: medLimitKindEnum(),
    limitValue: integer(),
    optional: boolean().notNull().default(false),
    sourceRef: text(),
    firstSeenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastCheckedAt: timestamp({ precision: 3 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_secondary_observation_pkey', columns: [t.id] }),
    index('med_secondary_observation_cycleYear_idx').on(t.cycleYear),
    uniqueIndex('med_secondary_observation_promptId_cycleYear_source_key').on(t.promptId, t.cycleYear, t.source),
    foreignKey({
      name: 'med_secondary_observation_promptId_fkey',
      columns: [t.promptId],
      foreignColumns: [medSecondaryPrompt.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSecondaryCheck = pgTable(
  'med_secondary_check',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    source: medPromptSourceEnum().notNull(),
    checkedAt: timestamp({ precision: 3 }).notNull(),
    status: medCheckStatusEnum().notNull(),
    promptCount: integer().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_secondary_check_pkey', columns: [t.id] }),
    uniqueIndex('med_secondary_check_schoolId_source_key').on(t.schoolId, t.source),
    foreignKey({ name: 'med_secondary_check_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSchoolAdmissionsPolicy = pgTable(
  'med_school_admissions_policy',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    program: medProgramEnum().notNull(),
    rolling: boolean().notNull(),
    evidence: text().notNull(),
    url: text().notNull(),
    checkedOn: date({ mode: 'date' }).notNull(),
    source: medPromptSourceEnum().notNull().default('SCHOOL'),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_school_admissions_policy_pkey', columns: [t.id] }),
    uniqueIndex('med_school_admissions_policy_schoolId_program_key').on(t.schoolId, t.program),
    foreignKey({
      name: 'med_school_admissions_policy_schoolId_fkey',
      columns: [t.schoolId],
      foreignColumns: [medSchool.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSecondaryTurnaround = pgTable(
  'med_secondary_turnaround',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    program: medProgramEnum().notNull(),
    asOf: date({ mode: 'date' }).notNull(),
    computedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    members: integer().notNull(),
    p25Days: integer().notNull(),
    medianDays: integer().notNull(),
    p75Days: integer().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_secondary_turnaround_pkey', columns: [t.id] }),
    uniqueIndex('med_secondary_turnaround_schoolId_program_key').on(t.schoolId, t.program),
    foreignKey({
      name: 'med_secondary_turnaround_schoolId_fkey',
      columns: [t.schoolId],
      foreignColumns: [medSchool.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medSchoolFact = pgTable(
  'med_school_fact',
  {
    id: text().notNull().$defaultFn(cuid),
    schoolId: text().notNull(),
    program: medProgramEnum().notNull().default('REG'),
    cycleYear: integer().notNull(),
    kind: text().notNull(),
    valueNum: doublePrecision(),
    valueText: text(),
    valueJson: jsonb().$type<JsonValue>(),
    note: text(),
    source: medFactSourceEnum().notNull(),
    sourceUrl: text().notNull(),
    sourceLabel: text().notNull(),
    reportId: integer(),
    page: integer(),
    checkedOn: date({ mode: 'date' }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_school_fact_pkey', columns: [t.id] }),
    uniqueIndex('med_school_fact_schoolId_program_cycleYear_kind_source_key').on(
      t.schoolId,
      t.program,
      t.cycleYear,
      t.kind,
      t.source,
    ),
    foreignKey({ name: 'med_school_fact_schoolId_fkey', columns: [t.schoolId], foreignColumns: [medSchool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medApplicantProfile = pgTable(
  'med_applicant_profile',
  {
    userId: text().notNull(),
    gpaCumulative: doublePrecision(),
    gpaScience: doublePrecision(),
    gpaPostbacc: doublePrecision(),
    postbaccType: varchar({ length: 16 }),
    gpaGraduate: doublePrecision(),
    graduateType: varchar({ length: 16 }),
    missions: text().array().default([]),
    publications: integer(),
    presentations: integer(),
    onboardedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_applicant_profile_pkey', columns: [t.userId] }),
    foreignKey({ name: 'med_applicant_profile_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medMcatAttempt = pgTable(
  'med_mcat_attempt',
  {
    id: text().notNull().$defaultFn(cuid),
    profileId: text().notNull(),
    year: integer().notNull(),
    month: integer().notNull(),
    day: integer(),
    total: integer(),
    cpbs: integer(),
    cars: integer(),
    bbls: integer(),
    psbb: integer(),
    position: integer().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_mcat_attempt_pkey', columns: [t.id] }),
    index('med_mcat_attempt_profileId_position_idx').on(t.profileId, t.position),
    foreignKey({
      name: 'med_mcat_attempt_profileId_fkey',
      columns: [t.profileId],
      foreignColumns: [medApplicantProfile.userId],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medApplicantHours = pgTable(
  'med_applicant_hours',
  {
    id: text().notNull().$defaultFn(cuid),
    profileId: text().notNull(),
    category: varchar({ length: 24 }).notNull(),
    hours: integer(),
    note: varchar({ length: 300 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_applicant_hours_pkey', columns: [t.id] }),
    uniqueIndex('med_applicant_hours_profileId_category_key').on(t.profileId, t.category),
    foreignKey({
      name: 'med_applicant_hours_profileId_fkey',
      columns: [t.profileId],
      foreignColumns: [medApplicantProfile.userId],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const medApplicantActivity = pgTable(
  'med_applicant_activity',
  {
    id: text().notNull().$defaultFn(cuid),
    profileId: text().notNull(),
    category: varchar({ length: 24 }).notNull(),
    title: varchar({ length: 80 }).notNull(),
    hours: integer(),
    note: varchar({ length: 300 }),
    position: integer().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'med_applicant_activity_pkey', columns: [t.id] }),
    index('med_applicant_activity_profileId_position_idx').on(t.profileId, t.position),
    foreignKey({
      name: 'med_applicant_activity_profileId_fkey',
      columns: [t.profileId],
      foreignColumns: [medApplicantProfile.userId],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
