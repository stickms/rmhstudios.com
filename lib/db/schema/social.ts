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
import { cuid, type JsonValue, tsvector } from './columns';
import { user } from './auth';

export const communityRoleEnum = pgEnum('CommunityRole', ['MEMBER', 'MOD', 'ADMIN']);

export type CommunityRole = (typeof communityRoleEnum.enumValues)[number];

export const communityJoinRequestStatusEnum = pgEnum('CommunityJoinRequestStatus', [
  'PENDING',
  'APPROVED',
  'DENIED',
  'REMOVED',
  'CANCELLED',
]);

export type CommunityJoinRequestStatus = (typeof communityJoinRequestStatusEnum.enumValues)[number];

export const eventVenueKindEnum = pgEnum('EventVenueKind', ['SPACE', 'TOURNAMENT', 'GAME', 'URL', 'IRL']);

export type EventVenueKind = (typeof eventVenueKindEnum.enumValues)[number];

export const listVisibilityEnum = pgEnum('ListVisibility', ['PRIVATE', 'UNLISTED', 'PUBLIC']);

export type ListVisibility = (typeof listVisibilityEnum.enumValues)[number];

export const rMHarkAudienceEnum = pgEnum('RMHarkAudience', ['PUBLIC', 'FOLLOWERS', 'PRIVATE', 'SUPPORTERS', 'CIRCLE']);

export type RMHarkAudience = (typeof rMHarkAudienceEnum.enumValues)[number];

export const rMHarkReplyControlEnum = pgEnum('RMHarkReplyControl', ['EVERYONE', 'FOLLOWING', 'MENTIONED']);

export type RMHarkReplyControl = (typeof rMHarkReplyControlEnum.enumValues)[number];

export const activityVerbEnum = pgEnum('ActivityVerb', ['VIEWED', 'PLAYED', 'SAVED', 'COMPLETED', 'RATED', 'SHARED']);

export type ActivityVerb = (typeof activityVerbEnum.enumValues)[number];

export const community = pgTable(
  'community',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: text().notNull(),
    name: varchar({ length: 60 }).notNull(),
    description: varchar({ length: 500 }),
    color: varchar({ length: 16 }),
    icon: varchar({ length: 8 }),
    isPrivate: boolean().notNull().default(false),
    memberCount: integer().notNull().default(1),
    postCount: integer().notNull().default(0),
    verificationLevel: varchar({ length: 16 }).notNull().default('none'),
    verificationValue: integer().notNull().default(0),
    flairRequired: boolean().notNull().default(false),
    starThreshold: integer().notNull().default(5),
    rulesRequireAgreement: boolean().notNull().default(false),
    publicModLog: boolean().notNull().default(false),
    requireImageAlt: boolean().notNull().default(false),
    createdById: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    gameId: varchar({ length: 64 }),
    delistedAt: timestamp({ precision: 3 }),
    delistedReason: varchar({ length: 300 }),
    delistedById: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_pkey', columns: [t.id] }),
    uniqueIndex('community_slug_key').on(t.slug),
    index('community_memberCount_idx').on(t.memberCount.desc().nullsFirst()),
    index('community_gameId_idx').on(t.gameId),
    index('community_createdById_idx').on(t.createdById),
    foreignKey({ name: 'community_createdById_fkey', columns: [t.createdById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityInvite = pgTable(
  'community_invite',
  {
    id: bigserial({ mode: 'bigint' }),
    communityId: text().notNull(),
    createdById: text().notNull(),
    code: varchar({ length: 64 }).notNull(),
    maxUses: integer(),
    uses: integer().notNull().default(0),
    expiresAt: timestamp({ precision: 3 }),
    revokedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_invite_pkey', columns: [t.id] }),
    uniqueIndex('community_invite_code_key').on(t.code),
    index('community_invite_communityId_idx').on(t.communityId),
    index('community_invite_createdById_idx').on(t.createdById),
    foreignKey({ name: 'community_invite_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_invite_createdById_fkey', columns: [t.createdById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityJoinRequest = pgTable(
  'community_join_request',
  {
    id: bigserial({ mode: 'bigint' }),
    communityId: text().notNull(),
    userId: text().notNull(),
    message: varchar({ length: 280 }),
    status: communityJoinRequestStatusEnum().notNull().default('PENDING'),
    decidedById: text(),
    decidedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_join_request_pkey', columns: [t.id] }),
    index('community_join_request_communityId_status_id_idx').on(t.communityId, t.status, t.id),
    index('community_join_request_userId_idx').on(t.userId),
    uniqueIndex('community_join_request_communityId_userId_key').on(t.communityId, t.userId),
    foreignKey({
      name: 'community_join_request_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_join_request_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityAnnouncement = pgTable(
  'community_announcement',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    authorId: text().notNull(),
    body: varchar({ length: 2000 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_announcement_pkey', columns: [t.id] }),
    index('community_announcement_communityId_createdAt_idx').on(t.communityId, t.createdAt.desc().nullsFirst()),
    foreignKey({
      name: 'community_announcement_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_announcement_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityPinnedPost = pgTable(
  'community_pinned_post',
  {
    communityId: text().notNull(),
    postId: text().notNull(),
    position: integer().notNull(),
    pinnedById: text().notNull(),
    pinnedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_pinned_post_pkey', columns: [t.communityId, t.postId] }),
    index('community_pinned_post_communityId_position_idx').on(t.communityId, t.position),
    index('community_pinned_post_postId_idx').on(t.postId),
    index('community_pinned_post_pinnedById_idx').on(t.pinnedById),
    foreignKey({
      name: 'community_pinned_post_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_pinned_post_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_pinned_post_pinnedById_fkey', columns: [t.pinnedById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityMember = pgTable(
  'community_member',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    userId: text().notNull(),
    role: communityRoleEnum().notNull().default('MEMBER'),
    joinedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    followedFlairIds: text().array().default([]),
    roleTags: text().array().default([]),
    rulesAcceptedAt: timestamp({ precision: 3 }),
    postAlerts: varchar({ length: 4 }).notNull().default('off'),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_member_pkey', columns: [t.id] }),
    index('community_member_userId_idx').on(t.userId),
    index('community_member_communityId_postAlerts_idx').on(t.communityId, t.postAlerts),
    uniqueIndex('community_member_communityId_userId_key').on(t.communityId, t.userId),
    foreignKey({ name: 'community_member_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityPostAlertRun = pgTable(
  'community_post_alert_run',
  {
    postId: text().notNull(),
    claimedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'community_post_alert_run_pkey', columns: [t.postId] })],
);

export const communityPage = pgTable(
  'community_page',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    slug: varchar({ length: 60 }).notNull(),
    title: varchar({ length: 120 }).notNull(),
    body: text().notNull(),
    editPolicy: varchar({ length: 10 }).notNull().default('mods'),
    pinned: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_page_pkey', columns: [t.id] }),
    index('community_page_communityId_pinned_idx').on(t.communityId, t.pinned),
    uniqueIndex('community_page_communityId_slug_key').on(t.communityId, t.slug),
    foreignKey({ name: 'community_page_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityPageRevision = pgTable(
  'community_page_revision',
  {
    id: bigserial({ mode: 'bigint' }),
    pageId: text().notNull(),
    editorId: text().notNull(),
    body: text().notNull(),
    summary: varchar({ length: 200 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_page_revision_pkey', columns: [t.id] }),
    index('community_page_revision_pageId_createdAt_idx').on(t.pageId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'community_page_revision_pageId_fkey', columns: [t.pageId], foreignColumns: [communityPage.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_page_revision_editorId_fkey', columns: [t.editorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityFlair = pgTable(
  'community_flair',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    name: varchar({ length: 24 }).notNull(),
    color: varchar({ length: 12 }).notNull().default('accent'),
    position: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_flair_pkey', columns: [t.id] }),
    index('community_flair_communityId_position_idx').on(t.communityId, t.position),
    uniqueIndex('community_flair_communityId_name_key').on(t.communityId, t.name),
    foreignKey({ name: 'community_flair_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityPostFlair = pgTable(
  'community_post_flair',
  {
    postId: text().notNull(),
    flairId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_post_flair_pkey', columns: [t.postId] }),
    index('community_post_flair_flairId_idx').on(t.flairId),
    foreignKey({ name: 'community_post_flair_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_post_flair_flairId_fkey', columns: [t.flairId], foreignColumns: [communityFlair.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityStarPost = pgTable(
  'community_star_post',
  {
    postId: text().notNull(),
    communityId: text().notNull(),
    starCount: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_star_post_pkey', columns: [t.postId] }),
    index('community_star_post_communityId_starCount_idx').on(t.communityId, t.starCount.desc().nullsFirst()),
    foreignKey({ name: 'community_star_post_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'community_star_post_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityOnboardingQuestion = pgTable(
  'community_onboarding_question',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    position: integer().notNull().default(0),
    prompt: varchar({ length: 140 }).notNull(),
    options: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_onboarding_question_pkey', columns: [t.id] }),
    index('community_onboarding_question_communityId_position_idx').on(t.communityId, t.position),
    foreignKey({
      name: 'community_onboarding_question_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityOnboardingAnswer = pgTable(
  'community_onboarding_answer',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    questionId: text().notNull(),
    userId: text().notNull(),
    optionId: varchar({ length: 40 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_onboarding_answer_pkey', columns: [t.id] }),
    index('community_onboarding_answer_communityId_userId_idx').on(t.communityId, t.userId),
    uniqueIndex('community_onboarding_answer_questionId_userId_key').on(t.questionId, t.userId),
    foreignKey({
      name: 'community_onboarding_answer_questionId_fkey',
      columns: [t.questionId],
      foreignColumns: [communityOnboardingQuestion.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_onboarding_answer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityAutomodRule = pgTable(
  'community_automod_rule',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    name: varchar({ length: 60 }).notNull(),
    enabled: boolean().notNull().default(true),
    appliesTo: varchar({ length: 8 }).notNull().default('both'),
    action: varchar({ length: 8 }).notNull(),
    conditions: jsonb().$type<JsonValue>().notNull(),
    position: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_automod_rule_pkey', columns: [t.id] }),
    index('community_automod_rule_communityId_position_idx').on(t.communityId, t.position),
    foreignKey({
      name: 'community_automod_rule_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityModItem = pgTable(
  'community_mod_item',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    entityType: varchar({ length: 8 }).notNull(),
    entityId: varchar({ length: 64 }),
    postId: varchar({ length: 64 }),
    authorId: text().notNull(),
    action: varchar({ length: 8 }).notNull(),
    ruleName: varchar({ length: 60 }).notNull(),
    snapshot: varchar({ length: 300 }).notNull(),
    payload: jsonb().$type<JsonValue>(),
    status: varchar({ length: 10 }).notNull().default('PENDING'),
    resolvedById: text(),
    resolvedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_mod_item_pkey', columns: [t.id] }),
    index('community_mod_item_communityId_status_createdAt_idx').on(
      t.communityId,
      t.status,
      t.createdAt.desc().nullsFirst(),
    ),
    index('community_mod_item_authorId_idx').on(t.authorId),
    foreignKey({
      name: 'community_mod_item_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_mod_item_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityChallenge = pgTable(
  'community_challenge',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    title: varchar({ length: 80 }).notNull(),
    prompt: varchar({ length: 1000 }).notNull(),
    submitEndsAt: timestamp({ precision: 3 }).notNull(),
    voteEndsAt: timestamp({ precision: 3 }).notNull(),
    createdById: text().notNull(),
    winnerEntryId: text(),
    finalizedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_challenge_pkey', columns: [t.id] }),
    index('community_challenge_communityId_createdAt_idx').on(t.communityId, t.createdAt.desc().nullsFirst()),
    index('community_challenge_finalizedAt_voteEndsAt_idx').on(t.finalizedAt, t.voteEndsAt),
    foreignKey({
      name: 'community_challenge_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityChallengeEntry = pgTable(
  'community_challenge_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    challengeId: text().notNull(),
    postId: text().notNull(),
    userId: text().notNull(),
    voteCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_challenge_entry_pkey', columns: [t.id] }),
    index('community_challenge_entry_challengeId_voteCount_idx').on(t.challengeId, t.voteCount.desc().nullsFirst()),
    uniqueIndex('community_challenge_entry_challengeId_userId_key').on(t.challengeId, t.userId),
    uniqueIndex('community_challenge_entry_postId_key').on(t.postId),
    foreignKey({
      name: 'community_challenge_entry_challengeId_fkey',
      columns: [t.challengeId],
      foreignColumns: [communityChallenge.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_challenge_entry_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_challenge_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityChallengeVote = pgTable(
  'community_challenge_vote',
  {
    id: text().notNull().$defaultFn(cuid),
    challengeId: text().notNull(),
    entryId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_challenge_vote_pkey', columns: [t.id] }),
    index('community_challenge_vote_entryId_idx').on(t.entryId),
    uniqueIndex('community_challenge_vote_challengeId_userId_key').on(t.challengeId, t.userId),
    foreignKey({
      name: 'community_challenge_vote_entryId_fkey',
      columns: [t.entryId],
      foreignColumns: [communityChallengeEntry.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_challenge_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityCensus = pgTable(
  'community_census',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    title: varchar({ length: 100 }).notNull(),
    description: varchar({ length: 500 }),
    questions: jsonb().$type<JsonValue>().notNull(),
    closesAt: timestamp({ precision: 3 }),
    closedAt: timestamp({ precision: 3 }),
    responseCount: integer().notNull().default(0),
    createdById: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_census_pkey', columns: [t.id] }),
    index('community_census_communityId_createdAt_idx').on(t.communityId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'community_census_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityCensusParticipant = pgTable(
  'community_census_participant',
  {
    censusId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_census_participant_pkey', columns: [t.censusId, t.userId] }),
    index('community_census_participant_userId_idx').on(t.userId),
    foreignKey({ name: 'community_census_participant_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityCensusTally = pgTable(
  'community_census_tally',
  {
    censusId: text().notNull(),
    questionId: varchar({ length: 24 }).notNull(),
    optionId: varchar({ length: 24 }).notNull(),
    count: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_census_tally_pkey', columns: [t.censusId, t.questionId, t.optionId] }),
  ],
);

export const communityContributorScore = pgTable(
  'community_contributor_score',
  {
    communityId: text().notNull(),
    userId: text().notNull(),
    starPosts: integer().notNull().default(0),
    challengeWins: integer().notNull().default(0),
    score: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_contributor_score_pkey', columns: [t.communityId, t.userId] }),
    index('community_contributor_score_communityId_score_idx').on(t.communityId, t.score.desc().nullsFirst()),
    index('community_contributor_score_userId_idx').on(t.userId),
    foreignKey({
      name: 'community_contributor_score_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_contributor_score_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communitySister = pgTable(
  'community_sister',
  {
    communityId: text().notNull(),
    relatedCommunityId: text().notNull(),
    position: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_sister_pkey', columns: [t.communityId, t.relatedCommunityId] }),
    index('community_sister_relatedCommunityId_idx').on(t.relatedCommunityId),
    foreignKey({ name: 'community_sister_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'community_sister_relatedCommunityId_fkey',
      columns: [t.relatedCommunityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const qotdPrompt = pgTable(
  'qotd_prompt',
  {
    id: text().notNull().$defaultFn(cuid),
    text: varchar({ length: 280 }).notNull(),
    dayKey: varchar({ length: 10 }),
    createdById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'qotd_prompt_pkey', columns: [t.id] }),
    uniqueIndex('qotd_prompt_dayKey_key').on(t.dayKey),
    index('qotd_prompt_dayKey_createdAt_idx').on(t.dayKey, t.createdAt),
    foreignKey({ name: 'qotd_prompt_createdById_fkey', columns: [t.createdById], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const qotdAnswer = pgTable(
  'qotd_answer',
  {
    postId: text().notNull(),
    userId: text().notNull(),
    dayKey: varchar({ length: 10 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'qotd_answer_pkey', columns: [t.postId] }),
    index('qotd_answer_dayKey_createdAt_idx').on(t.dayKey, t.createdAt.desc().nullsFirst()),
    index('qotd_answer_userId_dayKey_idx').on(t.userId, t.dayKey),
    foreignKey({ name: 'qotd_answer_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'qotd_answer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const qotdThread = pgTable(
  'qotd_thread',
  {
    dayKey: varchar({ length: 10 }).notNull(),
    postId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'qotd_thread_pkey', columns: [t.dayKey] }),
    uniqueIndex('qotd_thread_postId_key').on(t.postId),
    foreignKey({ name: 'qotd_thread_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityRule = pgTable(
  'community_rule',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    position: integer().notNull(),
    title: varchar({ length: 60 }).notNull(),
    description: varchar({ length: 500 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_rule_pkey', columns: [t.id] }),
    index('community_rule_communityId_position_idx').on(t.communityId, t.position),
    foreignKey({ name: 'community_rule_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityModAction = pgTable(
  'community_mod_action',
  {
    id: bigserial({ mode: 'bigint' }),
    communityId: text().notNull(),
    actorId: text(),
    action: varchar({ length: 32 }).notNull(),
    targetUserId: text(),
    targetType: varchar({ length: 16 }),
    targetId: varchar({ length: 64 }),
    ruleId: text(),
    ruleTitle: varchar({ length: 60 }),
    reason: varchar({ length: 300 }),
    detail: jsonb().$type<JsonValue>(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_mod_action_pkey', columns: [t.id] }),
    index('community_mod_action_communityId_createdAt_idx').on(t.communityId, t.createdAt.desc().nullsFirst()),
    index('community_mod_action_communityId_actorId_createdAt_idx').on(t.communityId, t.actorId, t.createdAt),
    foreignKey({
      name: 'community_mod_action_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityMemberEvent = pgTable(
  'community_member_event',
  {
    id: bigserial({ mode: 'bigint' }),
    communityId: text().notNull(),
    userId: text(),
    kind: varchar({ length: 8 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_member_event_pkey', columns: [t.id] }),
    index('community_member_event_communityId_createdAt_idx').on(t.communityId, t.createdAt),
    foreignKey({
      name: 'community_member_event_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityHandover = pgTable(
  'community_handover',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    fromId: text().notNull(),
    toId: text().notNull(),
    status: varchar({ length: 10 }).notNull().default('pending'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    decidedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_handover_pkey', columns: [t.id] }),
    index('community_handover_communityId_status_idx').on(t.communityId, t.status),
    index('community_handover_toId_status_idx').on(t.toId, t.status),
    foreignKey({
      name: 'community_handover_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_handover_fromId_fkey', columns: [t.fromId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_handover_toId_fkey', columns: [t.toId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityBan = pgTable(
  'community_ban',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    userId: text().notNull(),
    kind: varchar({ length: 8 }).notNull(),
    endsAt: timestamp({ precision: 3 }),
    ruleId: text(),
    reason: varchar({ length: 300 }),
    createdById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    liftedAt: timestamp({ precision: 3 }),
    liftedById: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_ban_pkey', columns: [t.id] }),
    index('community_ban_communityId_userId_liftedAt_idx').on(t.communityId, t.userId, t.liftedAt),
    index('community_ban_communityId_createdAt_idx').on(t.communityId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'community_ban_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_ban_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityMemberNote = pgTable(
  'community_member_note',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    subjectId: text().notNull(),
    authorId: text(),
    body: varchar({ length: 500 }).notNull(),
    banId: text(),
    modItemId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    editedAt: timestamp({ precision: 3 }),
    deletedAt: timestamp({ precision: 3 }),
    deletedById: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_member_note_pkey', columns: [t.id] }),
    index('community_member_note_communityId_subjectId_createdAt_idx').on(
      t.communityId,
      t.subjectId,
      t.createdAt.desc().nullsFirst(),
    ),
    foreignKey({
      name: 'community_member_note_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityRecurringThread = pgTable(
  'community_recurring_thread',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    createdById: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    body: varchar({ length: 2000 }).notNull(),
    flairId: varchar({ length: 64 }),
    cadence: varchar({ length: 8 }).notNull(),
    weekday: integer(),
    dayOfMonth: integer(),
    minuteOfDay: integer().notNull(),
    timeZone: varchar({ length: 64 }).notNull(),
    nextAt: timestamp({ precision: 3 }).notNull(),
    active: boolean().notNull().default(true),
    pausedReason: varchar({ length: 32 }),
    lastPostId: text(),
    lastPostedAt: timestamp({ precision: 3 }),
    failures: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_recurring_thread_pkey', columns: [t.id] }),
    index('community_recurring_thread_active_nextAt_idx').on(t.active, t.nextAt),
    index('community_recurring_thread_communityId_idx').on(t.communityId),
    foreignKey({
      name: 'community_recurring_thread_communityId_fkey',
      columns: [t.communityId],
      foreignColumns: [community.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'community_recurring_thread_createdById_fkey',
      columns: [t.createdById],
      foreignColumns: [user.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const readAlong = pgTable(
  'read_along',
  {
    id: text().notNull().$defaultFn(cuid),
    communityId: text().notNull(),
    createdById: text().notNull(),
    docSlug: varchar({ length: 200 }).notNull(),
    bookTitle: varchar({ length: 200 }).notNull(),
    weekday: integer().notNull(),
    minuteOfDay: integer().notNull(),
    timeZone: varchar({ length: 64 }).notNull(),
    status: varchar({ length: 12 }).notNull(),
    pausedReason: varchar({ length: 32 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'read_along_pkey', columns: [t.id] }),
    index('read_along_communityId_status_idx').on(t.communityId, t.status),
    foreignKey({ name: 'read_along_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'read_along_createdById_fkey', columns: [t.createdById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const readAlongPart = pgTable(
  'read_along_part',
  {
    id: text().notNull().$defaultFn(cuid),
    readAlongId: text().notNull(),
    position: integer().notNull(),
    label: varchar({ length: 80 }).notNull(),
    startPage: integer().notNull(),
    endPage: integer().notNull(),
    opensAt: timestamp({ precision: 3 }).notNull(),
    postId: text(),
    postedAt: timestamp({ precision: 3 }),
    notifiedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'read_along_part_pkey', columns: [t.id] }),
    index('read_along_part_postedAt_opensAt_idx').on(t.postedAt, t.opensAt),
    uniqueIndex('read_along_part_readAlongId_position_key').on(t.readAlongId, t.position),
    foreignKey({ name: 'read_along_part_readAlongId_fkey', columns: [t.readAlongId], foreignColumns: [readAlong.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const readAlongReader = pgTable(
  'read_along_reader',
  {
    readAlongId: text().notNull(),
    userId: text().notNull(),
    notify: boolean().notNull().default(true),
    lastPartDone: integer().notNull().default(0),
    joinedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'read_along_reader_pkey', columns: [t.readAlongId, t.userId] }),
    index('read_along_reader_userId_idx').on(t.userId),
    foreignKey({ name: 'read_along_reader_readAlongId_fkey', columns: [t.readAlongId], foreignColumns: [readAlong.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'read_along_reader_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHark = pgTable(
  'rmheet',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    content: text().notNull(),
    gifUrl: text(),
    gifAlt: varchar({ length: 1000 }),
    imageUrls: text().array().notNull().default([]),
    imageAlts: text().array().notNull().default([]),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    likeCount: integer().notNull().default(0),
    commentCount: integer().notNull().default(0),
    repostCount: integer().notNull().default(0),
    viewCount: integer().notNull().default(0),
    unlockPrice: integer(),
    communityId: text(),
    originalId: text(),
    deletedAt: timestamp({ precision: 3 }),
    deletedBy: varchar({ length: 12 }),
    deletedByAdmin: boolean().notNull().default(false),
    audience: rMHarkAudienceEnum().notNull().default('PUBLIC'),
    isSensitive: boolean().notNull().default(false),
    contentWarning: varchar({ length: 80 }),
    replyControl: rMHarkReplyControlEnum().notNull().default('EVERYONE'),
    pinnedAt: timestamp({ precision: 3 }),
    pinnedCommentId: varchar({ length: 64 }),
    editedAt: timestamp({ precision: 3 }),
    threadRootId: text(),
    kind: varchar({ length: 16 }).notNull().default('standard'),
    threadReplyCount: integer().notNull().default(0),
    isTake: boolean().notNull().default(false),
    takeAgreeCount: integer().notNull().default(0),
    takeDisagreeCount: integer().notNull().default(0),
    expiresAt: timestamp({ precision: 3 }),
    seriesId: text(),
    hasNote: boolean().notNull().default(false),
    hasEmbed: boolean().notNull().default(false),
    hasVibe: boolean().notNull().default(false),
    hasTrade: boolean().notNull().default(false),
    contentTsv: tsvector('content_tsv').generatedAlwaysAs(
      sql`to_tsvector('simple'::regconfig, COALESCE(content, ''::text))`,
    ),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_pkey', columns: [t.id] }),
    index('rmheet_createdAt_id_idx').on(t.createdAt.desc().nullsFirst(), t.id.desc().nullsFirst()),
    index('rmheet_userId_createdAt_id_idx').on(t.userId, t.createdAt.desc().nullsFirst(), t.id.desc().nullsFirst()),
    index('rmheet_userId_pinnedAt_idx').on(t.userId, t.pinnedAt),
    index('rmheet_threadRootId_idx').on(t.threadRootId),
    index('rmheet_communityId_createdAt_id_idx').on(
      t.communityId,
      t.createdAt.desc().nullsFirst(),
      t.id.desc().nullsFirst(),
    ),
    index('rmheet_originalId_idx').on(t.originalId),
    index('rmheet_content_tsv_idx').using('gin', t.contentTsv),
    index('rmheet_content_trgm_idx').using('gin', sql`lower(content) gin_trgm_ops`),
    index('rmheet_feed_scan_idx')
      .on(t.createdAt.desc().nullsFirst(), t.id.desc().nullsFirst())
      .where(sql`(("deletedAt" IS NULL) AND ("communityId" IS NULL) AND ("threadRootId" IS NULL))`),
    index('rmheet_content_norm_trgm_idx').using('gin', sql`rmh_search_norm(content) gin_trgm_ops`),
    foreignKey({ name: 'rmheet_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_originalId_fkey', columns: [t.originalId], foreignColumns: [rMHark.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const rMHarkReaction = pgTable(
  'rmheet_reaction',
  {
    id: text().notNull().$defaultFn(cuid),
    rmheetId: text().notNull(),
    userId: text().notNull(),
    emoji: varchar({ length: 32 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_reaction_pkey', columns: [t.id] }),
    uniqueIndex('rmheet_reaction_rmheetId_userId_emoji_key').on(t.rmheetId, t.userId, t.emoji),
    foreignKey({ name: 'rmheet_reaction_rmheetId_fkey', columns: [t.rmheetId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_reaction_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkLike = pgTable(
  'rmheet_like',
  {
    id: text().notNull().$defaultFn(cuid),
    rmheetId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_like_pkey', columns: [t.id] }),
    index('rmheet_like_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('rmheet_like_rmheetId_createdAt_idx').on(t.rmheetId, t.createdAt.desc().nullsFirst()),
    uniqueIndex('rmheet_like_rmheetId_userId_key').on(t.rmheetId, t.userId),
    foreignKey({ name: 'rmheet_like_rmheetId_fkey', columns: [t.rmheetId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_like_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkComment = pgTable(
  'rmheet_comment',
  {
    id: text().notNull().$defaultFn(cuid),
    rmheetId: text().notNull(),
    userId: text().notNull(),
    content: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    likeCount: integer().notNull().default(0),
    replyCount: integer().notNull().default(0),
    parentId: text(),
    deletedAt: timestamp({ precision: 3 }),
    deletedBy: varchar({ length: 12 }),
    deletedByAdmin: boolean().notNull().default(false),
    hiddenAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_comment_pkey', columns: [t.id] }),
    index('rmheet_comment_rmheetId_createdAt_idx').on(t.rmheetId, t.createdAt.desc().nullsFirst()),
    index('rmheet_comment_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('rmheet_comment_parentId_idx').on(t.parentId),
    index('rmheet_comment_created_live_idx')
      .on(t.createdAt.desc().nullsFirst())
      .where(sql`("deletedAt" IS NULL)`),
    foreignKey({ name: 'rmheet_comment_rmheetId_fkey', columns: [t.rmheetId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_comment_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_comment_parentId_fkey', columns: [t.parentId], foreignColumns: [rMHarkComment.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const rMHarkCommentReaction = pgTable(
  'rmheet_comment_reaction',
  {
    id: text().notNull().$defaultFn(cuid),
    commentId: text().notNull(),
    userId: text().notNull(),
    emoji: varchar({ length: 32 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_comment_reaction_pkey', columns: [t.id] }),
    uniqueIndex('rmheet_comment_reaction_commentId_userId_emoji_key').on(t.commentId, t.userId, t.emoji),
    foreignKey({
      name: 'rmheet_comment_reaction_commentId_fkey',
      columns: [t.commentId],
      foreignColumns: [rMHarkComment.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_comment_reaction_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkCommentLike = pgTable(
  'rmheet_comment_like',
  {
    id: text().notNull().$defaultFn(cuid),
    commentId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_comment_like_pkey', columns: [t.id] }),
    uniqueIndex('rmheet_comment_like_commentId_userId_key').on(t.commentId, t.userId),
    foreignKey({
      name: 'rmheet_comment_like_commentId_fkey',
      columns: [t.commentId],
      foreignColumns: [rMHarkComment.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_comment_like_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkCommentRepost = pgTable(
  'rmheet_comment_repost',
  {
    id: text().notNull().$defaultFn(cuid),
    commentId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_comment_repost_pkey', columns: [t.id] }),
    uniqueIndex('rmheet_comment_repost_commentId_userId_key').on(t.commentId, t.userId),
    foreignKey({
      name: 'rmheet_comment_repost_commentId_fkey',
      columns: [t.commentId],
      foreignColumns: [rMHarkComment.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_comment_repost_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkCommentView = pgTable(
  'rmheet_comment_view',
  {
    id: text().notNull().$defaultFn(cuid),
    commentId: text().notNull(),
    userId: text(),
    ipHash: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_comment_view_pkey', columns: [t.id] }),
    uniqueIndex('rmheet_comment_view_commentId_userId_key').on(t.commentId, t.userId),
    uniqueIndex('rmheet_comment_view_commentId_ipHash_key').on(t.commentId, t.ipHash),
    foreignKey({
      name: 'rmheet_comment_view_commentId_fkey',
      columns: [t.commentId],
      foreignColumns: [rMHarkComment.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_comment_view_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkRepost = pgTable(
  'rmheet_repost',
  {
    id: text().notNull().$defaultFn(cuid),
    rmheetId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_repost_pkey', columns: [t.id] }),
    index('rmheet_repost_createdAt_id_idx').on(t.createdAt.desc().nullsFirst(), t.id.desc().nullsFirst()),
    index('rmheet_repost_userId_createdAt_id_idx').on(
      t.userId,
      t.createdAt.desc().nullsFirst(),
      t.id.desc().nullsFirst(),
    ),
    uniqueIndex('rmheet_repost_rmheetId_userId_key').on(t.rmheetId, t.userId),
    foreignKey({ name: 'rmheet_repost_rmheetId_fkey', columns: [t.rmheetId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_repost_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkPoll = pgTable(
  'rmheet_poll',
  {
    id: text().notNull().$defaultFn(cuid),
    rmheetId: text().notNull(),
    question: varchar({ length: 200 }).notNull(),
    multiSelect: boolean().notNull().default(false),
    ranked: boolean().notNull().default(false),
    closesAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    closedAt: timestamp({ precision: 3 }),
    extendedAt: timestamp({ precision: 3 }),
    endNotifiedAt: timestamp({ precision: 3 }),
    resultJson: jsonb().$type<JsonValue>(),
    correctOptionId: varchar({ length: 30 }),
    explanation: varchar({ length: 280 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_poll_pkey', columns: [t.id] }),
    uniqueIndex('rmheet_poll_rmheetId_key').on(t.rmheetId),
    index('rmheet_poll_endNotifiedAt_closesAt_idx').on(t.endNotifiedAt, t.closesAt),
    index('rmheet_poll_endNotifiedAt_closedAt_idx').on(t.endNotifiedAt, t.closedAt),
    foreignKey({ name: 'rmheet_poll_rmheetId_fkey', columns: [t.rmheetId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkPollOption = pgTable(
  'rmheet_poll_option',
  {
    id: text().notNull().$defaultFn(cuid),
    pollId: text().notNull(),
    text: varchar({ length: 80 }).notNull(),
    position: integer().notNull(),
    voteCount: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_poll_option_pkey', columns: [t.id] }),
    index('rmheet_poll_option_pollId_idx').on(t.pollId),
    foreignKey({ name: 'rmheet_poll_option_pollId_fkey', columns: [t.pollId], foreignColumns: [rMHarkPoll.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkPollVote = pgTable(
  'rmheet_poll_vote',
  {
    id: text().notNull().$defaultFn(cuid),
    optionId: text().notNull(),
    userId: text().notNull(),
    rank: integer(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_poll_vote_pkey', columns: [t.id] }),
    index('rmheet_poll_vote_userId_rank_idx').on(t.userId, t.rank),
    uniqueIndex('rmheet_poll_vote_optionId_userId_key').on(t.optionId, t.userId),
    foreignKey({ name: 'rmheet_poll_vote_optionId_fkey', columns: [t.optionId], foreignColumns: [rMHarkPollOption.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_poll_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const follow = pgTable(
  'follow',
  {
    id: text().notNull().$defaultFn(cuid),
    followerId: text().notNull(),
    followingId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'follow_pkey', columns: [t.id] }),
    index('follow_followingId_createdAt_idx').on(t.followingId, t.createdAt.desc().nullsFirst()),
    index('follow_followerId_createdAt_idx').on(t.followerId, t.createdAt.desc().nullsFirst()),
    uniqueIndex('follow_followerId_followingId_key').on(t.followerId, t.followingId),
    foreignKey({ name: 'follow_followerId_fkey', columns: [t.followerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'follow_followingId_fkey', columns: [t.followingId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const followEvent = pgTable(
  'follow_event',
  {
    id: bigserial({ mode: 'bigint' }),
    followerId: text().notNull(),
    followingId: text().notNull(),
    kind: varchar({ length: 8 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'follow_event_pkey', columns: [t.id] }),
    index('follow_event_followingId_createdAt_idx').on(t.followingId, t.createdAt),
    index('follow_event_followerId_idx').on(t.followerId),
  ],
);

export const hashtag = pgTable(
  'hashtag',
  {
    id: text().notNull().$defaultFn(cuid),
    tag: text().notNull(),
    postCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'hashtag_pkey', columns: [t.id] }),
    uniqueIndex('hashtag_tag_key').on(t.tag),
    index('hashtag_postCount_idx').on(t.postCount.desc().nullsFirst()),
  ],
);

export const postHashtag = pgTable(
  'post_hashtag',
  {
    id: text().notNull().$defaultFn(cuid),
    hashtagId: text().notNull(),
    rmheetId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'post_hashtag_pkey', columns: [t.id] }),
    index('post_hashtag_hashtagId_createdAt_rmheetId_idx').on(
      t.hashtagId,
      t.createdAt.desc().nullsFirst(),
      t.rmheetId.desc().nullsFirst(),
    ),
    index('post_hashtag_rmheetId_idx').on(t.rmheetId),
    uniqueIndex('post_hashtag_hashtagId_rmheetId_key').on(t.hashtagId, t.rmheetId),
    foreignKey({ name: 'post_hashtag_hashtagId_fkey', columns: [t.hashtagId], foreignColumns: [hashtag.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'post_hashtag_rmheetId_fkey', columns: [t.rmheetId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const feedAnnouncement = pgTable(
  'feed_announcement',
  {
    id: text().notNull().$defaultFn(cuid),
    title: varchar({ length: 120 }).notNull(),
    body: varchar({ length: 1000 }).notNull(),
    linkUrl: varchar({ length: 500 }),
    linkLabel: varchar({ length: 60 }),
    variant: varchar({ length: 16 }).notNull().default('info'),
    active: boolean().notNull().default(true),
    pinned: boolean().notNull().default(true),
    createdById: text().notNull(),
    expiresAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    imageUrls: text().array().default([]),
    gifUrl: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'feed_announcement_pkey', columns: [t.id] }),
    index('feed_announcement_active_createdAt_idx').on(t.active, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'feed_announcement_createdById_fkey', columns: [t.createdById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const feedAnnouncementPoll = pgTable(
  'feed_announcement_poll',
  {
    id: text().notNull().$defaultFn(cuid),
    announcementId: text().notNull(),
    question: varchar({ length: 200 }).notNull(),
    multiSelect: boolean().notNull().default(false),
    closesAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'feed_announcement_poll_pkey', columns: [t.id] }),
    uniqueIndex('feed_announcement_poll_announcementId_key').on(t.announcementId),
    foreignKey({
      name: 'feed_announcement_poll_announcementId_fkey',
      columns: [t.announcementId],
      foreignColumns: [feedAnnouncement.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const feedAnnouncementPollOption = pgTable(
  'feed_announcement_poll_option',
  {
    id: text().notNull().$defaultFn(cuid),
    pollId: text().notNull(),
    text: varchar({ length: 80 }).notNull(),
    position: integer().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'feed_announcement_poll_option_pkey', columns: [t.id] }),
    index('feed_announcement_poll_option_pollId_idx').on(t.pollId),
    foreignKey({
      name: 'feed_announcement_poll_option_pollId_fkey',
      columns: [t.pollId],
      foreignColumns: [feedAnnouncementPoll.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const feedAnnouncementPollVote = pgTable(
  'feed_announcement_poll_vote',
  {
    id: text().notNull().$defaultFn(cuid),
    optionId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'feed_announcement_poll_vote_pkey', columns: [t.id] }),
    uniqueIndex('feed_announcement_poll_vote_optionId_userId_key').on(t.optionId, t.userId),
    foreignKey({
      name: 'feed_announcement_poll_vote_optionId_fkey',
      columns: [t.optionId],
      foreignColumns: [feedAnnouncementPollOption.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'feed_announcement_poll_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkEdit = pgTable(
  'rmheet_edit',
  {
    id: text().notNull().$defaultFn(cuid),
    rmheetId: text().notNull(),
    content: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_edit_pkey', columns: [t.id] }),
    index('rmheet_edit_rmheetId_createdAt_idx').on(t.rmheetId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'rmheet_edit_rmheetId_fkey', columns: [t.rmheetId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const postUnlock = pgTable(
  'post_unlock',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    rmheetId: text().notNull(),
    pricePaid: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'post_unlock_pkey', columns: [t.id] }),
    index('post_unlock_rmheetId_idx').on(t.rmheetId),
    uniqueIndex('post_unlock_userId_rmheetId_key').on(t.userId, t.rmheetId),
    foreignKey({ name: 'post_unlock_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'post_unlock_rmheetId_fkey', columns: [t.rmheetId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const scheduledPost = pgTable(
  'scheduled_post',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    content: text().notNull(),
    gifUrl: text(),
    gifAlt: varchar({ length: 1000 }),
    imageUrls: text().array().default([]),
    imageAlts: text().array().notNull().default([]),
    audience: rMHarkAudienceEnum().notNull().default('PUBLIC'),
    isSensitive: boolean().notNull().default(false),
    contentWarning: varchar({ length: 80 }),
    replyControl: rMHarkReplyControlEnum().notNull().default('EVERYONE'),
    unlockPrice: integer(),
    communityId: text(),
    poll: jsonb().$type<JsonValue>(),
    scheduledAt: timestamp({ precision: 3 }),
    publishedId: text(),
    isCapsule: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'scheduled_post_pkey', columns: [t.id] }),
    index('scheduled_post_userId_idx').on(t.userId),
    index('scheduled_post_scheduledAt_idx').on(t.scheduledAt),
    foreignKey({ name: 'scheduled_post_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const sharedMoment = pgTable(
  'shared_moment',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    kind: varchar({ length: 24 }).notNull(),
    payload: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'shared_moment_pkey', columns: [t.id] }),
    index('shared_moment_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'shared_moment_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const feedSignal = pgTable(
  'feed_signal',
  {
    userId: text().notNull(),
    kind: varchar({ length: 16 }).notNull(),
    targetId: varchar({ length: 64 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'feed_signal_pkey', columns: [t.userId, t.kind, t.targetId] }),
    foreignKey({ name: 'feed_signal_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const activity = pgTable(
  'activity',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    verb: activityVerbEnum().notNull(),
    kind: varchar({ length: 24 }).notNull(),
    entityId: text().notNull(),
    meta: jsonb().$type<JsonValue>().notNull().default({}),
    at: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'activity_pkey', columns: [t.id] }),
    index('activity_userId_at_idx').on(t.userId, t.at.desc().nullsFirst()),
    index('activity_userId_verb_at_idx').on(t.userId, t.verb, t.at.desc().nullsFirst()),
    index('activity_kind_entityId_at_idx').on(t.kind, t.entityId, t.at.desc().nullsFirst()),
    foreignKey({ name: 'activity_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const remixEdge = pgTable(
  'remix_edge',
  {
    id: bigserial({ mode: 'bigint' }),
    kind: varchar({ length: 16 }).notNull(),
    sourceId: text().notNull(),
    derivedId: text().notNull(),
    authorId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'remix_edge_pkey', columns: [t.id] }),
    index('remix_edge_kind_sourceId_idx').on(t.kind, t.sourceId),
    uniqueIndex('remix_edge_kind_derivedId_key').on(t.kind, t.derivedId),
    foreignKey({ name: 'remix_edge_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHarkTakeVote = pgTable(
  'rmheet_take_vote',
  {
    id: text().notNull().$defaultFn(cuid),
    rmheetId: text().notNull(),
    userId: text().notNull(),
    agree: boolean().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmheet_take_vote_pkey', columns: [t.id] }),
    index('rmheet_take_vote_userId_idx').on(t.userId),
    uniqueIndex('rmheet_take_vote_rmheetId_userId_key').on(t.rmheetId, t.userId),
    foreignKey({ name: 'rmheet_take_vote_rmheetId_fkey', columns: [t.rmheetId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmheet_take_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const postSeries = pgTable(
  'post_series',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    title: varchar({ length: 80 }).notNull(),
    description: varchar({ length: 280 }),
    postCount: integer().notNull().default(0),
    followCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'post_series_pkey', columns: [t.id] }),
    index('post_series_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    foreignKey({ name: 'post_series_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const postSeriesItem = pgTable(
  'post_series_item',
  {
    postId: text().notNull(),
    seriesId: text().notNull(),
    position: integer().notNull(),
    addedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'post_series_item_pkey', columns: [t.postId] }),
    index('post_series_item_seriesId_position_idx').on(t.seriesId, t.position),
    foreignKey({ name: 'post_series_item_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'post_series_item_seriesId_fkey', columns: [t.seriesId], foreignColumns: [postSeries.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const postSeriesFollow = pgTable(
  'post_series_follow',
  {
    seriesId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'post_series_follow_pkey', columns: [t.seriesId, t.userId] }),
    index('post_series_follow_userId_idx').on(t.userId),
    index('post_series_follow_seriesId_createdAt_idx').on(t.seriesId, t.createdAt),
    foreignKey({ name: 'post_series_follow_seriesId_fkey', columns: [t.seriesId], foreignColumns: [postSeries.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'post_series_follow_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const postLifecycle = pgTable(
  'post_lifecycle',
  {
    postId: text().notNull(),
    userId: text().notNull(),
    expiresAt: timestamp({ precision: 3 }),
    keepForever: boolean().notNull().default(false),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'post_lifecycle_pkey', columns: [t.postId] }),
    index('post_lifecycle_expiresAt_idx').on(t.expiresAt),
    foreignKey({ name: 'post_lifecycle_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const postAutoDelete = pgTable(
  'post_auto_delete',
  {
    userId: text().notNull(),
    months: integer().notNull(),
    lastRunAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'post_auto_delete_pkey', columns: [t.userId] }),
    index('post_auto_delete_lastRunAt_idx').on(t.lastRunAt),
    foreignKey({ name: 'post_auto_delete_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const dailyDigestSnapshot = pgTable(
  'daily_digest_snapshot',
  {
    day: varchar({ length: 10 }).notNull(),
    payload: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'daily_digest_snapshot_pkey', columns: [t.day] })],
);

export const customFeed = pgTable(
  'custom_feed',
  {
    id: text().notNull().$defaultFn(cuid),
    ownerId: text().notNull(),
    kind: varchar({ length: 12 }).notNull().default('feed'),
    name: varchar({ length: 60 }).notNull(),
    description: varchar({ length: 200 }),
    tags: text().array(),
    keywords: text().array(),
    isPublic: boolean().notNull().default(false),
    visibility: listVisibilityEnum().notNull().default('PRIVATE'),
    pinned: boolean().notNull().default(false),
    query: varchar({ length: 200 }),
    types: text().array().default([]),
    notify: boolean().notNull().default(false),
    anchor: varchar({ length: 64 }),
    lastRunAt: timestamp({ precision: 3 }),
    subscriberCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'custom_feed_pkey', columns: [t.id] }),
    index('custom_feed_ownerId_kind_idx').on(t.ownerId, t.kind),
    index('custom_feed_anchor_idx').on(t.anchor),
    index('custom_feed_isPublic_subscriberCount_idx').on(t.isPublic, t.subscriberCount.desc().nullsFirst()),
    foreignKey({ name: 'custom_feed_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const customFeedSubscription = pgTable(
  'custom_feed_subscription',
  {
    feedId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'custom_feed_subscription_pkey', columns: [t.feedId, t.userId] }),
    index('custom_feed_subscription_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'custom_feed_subscription_feedId_fkey', columns: [t.feedId], foreignColumns: [customFeed.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'custom_feed_subscription_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const customFeedMember = pgTable(
  'custom_feed_member',
  {
    feedId: text().notNull(),
    userId: text().notNull(),
    addedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'custom_feed_member_pkey', columns: [t.feedId, t.userId] }),
    index('custom_feed_member_userId_idx').on(t.userId),
    foreignKey({ name: 'custom_feed_member_feedId_fkey', columns: [t.feedId], foreignColumns: [customFeed.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'custom_feed_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const listLeave = pgTable(
  'custom_feed_leave',
  {
    feedId: text().notNull(),
    userId: text().notNull(),
    at: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'custom_feed_leave_pkey', columns: [t.feedId, t.userId] }),
    index('custom_feed_leave_userId_idx').on(t.userId),
    foreignKey({ name: 'custom_feed_leave_feedId_fkey', columns: [t.feedId], foreignColumns: [customFeed.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'custom_feed_leave_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const memoriesOptIn = pgTable(
  'memories_opt_in',
  {
    userId: text().notNull(),
    lastDay: varchar({ length: 10 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'memories_opt_in_pkey', columns: [t.userId] }),
    foreignKey({ name: 'memories_opt_in_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const keywordAlertHit = pgTable(
  'keyword_alert_hit',
  {
    userId: text().notNull(),
    rmheetId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'keyword_alert_hit_pkey', columns: [t.userId, t.rmheetId] }),
    index('keyword_alert_hit_createdAt_idx').on(t.createdAt),
    foreignKey({ name: 'keyword_alert_hit_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const watch = pgTable(
  'watch',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    kind: varchar({ length: 16 }).notNull(),
    targetId: varchar({ length: 200 }).notNull(),
    level: varchar({ length: 12 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'watch_pkey', columns: [t.id] }),
    index('watch_kind_targetId_idx').on(t.kind, t.targetId),
    uniqueIndex('watch_userId_kind_targetId_key').on(t.userId, t.kind, t.targetId),
    foreignKey({ name: 'watch_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const marathonList = pgTable(
  'marathon_list',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    items: jsonb().$type<JsonValue>().notNull(),
    deadline: varchar({ length: 10 }).notNull(),
    shareId: varchar({ length: 24 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'marathon_list_pkey', columns: [t.id] }),
    uniqueIndex('marathon_list_shareId_key').on(t.shareId),
    index('marathon_list_userId_updatedAt_idx').on(t.userId, t.updatedAt),
    foreignKey({ name: 'marathon_list_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const repostMute = pgTable(
  'repost_mute',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    targetId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'repost_mute_pkey', columns: [t.id] }),
    index('repost_mute_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('repost_mute_targetId_idx').on(t.targetId),
    uniqueIndex('repost_mute_userId_targetId_key').on(t.userId, t.targetId),
    foreignKey({ name: 'repost_mute_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'repost_mute_targetId_fkey', columns: [t.targetId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
