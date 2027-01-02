import { sql } from 'drizzle-orm';
import {
  bigint,
  bigserial,
  boolean,
  check,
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

export const predictionStatusEnum = pgEnum('PredictionStatus', [
  'PENDING',
  'OPEN',
  'RESOLVED_YES',
  'RESOLVED_NO',
  'DENIED',
]);

export type PredictionStatus = (typeof predictionStatusEnum.enumValues)[number];

export const buyOrderStatusEnum = pgEnum('BuyOrderStatus', ['OPEN', 'FILLED', 'CANCELED']);

export type BuyOrderStatus = (typeof buyOrderStatusEnum.enumValues)[number];

export const cardTradeStatusEnum = pgEnum('CardTradeStatus', ['PENDING', 'ACCEPTED', 'DECLINED', 'CANCELED']);

export type CardTradeStatus = (typeof cardTradeStatusEnum.enumValues)[number];

export const shopItemKindEnum = pgEnum('ShopItemKind', [
  'THEME',
  'PET',
  'NAME_COLOR',
  'BADGE',
  'BANNER',
  'POST_FLAIR',
  'AVATAR_FRAME',
  'SITE_THEME',
]);

export type ShopItemKind = (typeof shopItemKindEnum.enumValues)[number];

export const coinTxnTypeEnum = pgEnum('CoinTxnType', [
  'TIP',
  'GIFT',
  'PURCHASE',
  'REWARD',
  'ADMIN',
  'MEMBERSHIP',
  'MARKET',
  'WAGER',
]);

export type CoinTxnType = (typeof coinTxnTypeEnum.enumValues)[number];

export const redemptionKindEnum = pgEnum('RedemptionKind', ['SUB_CREDIT', 'MERCH', 'PAYOUT']);

export type RedemptionKind = (typeof redemptionKindEnum.enumValues)[number];

export const redemptionStatusEnum = pgEnum('RedemptionStatus', ['PENDING', 'APPROVED', 'FULFILLED', 'REJECTED']);

export type RedemptionStatus = (typeof redemptionStatusEnum.enumValues)[number];

export const listingStatusEnum = pgEnum('ListingStatus', ['ACTIVE', 'SOLD', 'CANCELED', 'HELD']);

export type ListingStatus = (typeof listingStatusEnum.enumValues)[number];

export const listingKindEnum = pgEnum('ListingKind', ['COSMETIC', 'CARD', 'PRODUCT']);

export type ListingKind = (typeof listingKindEnum.enumValues)[number];

export const prediction = pgTable(
  'prediction',
  {
    id: text().notNull().$defaultFn(cuid),
    title: varchar({ length: 160 }).notNull(),
    description: varchar({ length: 1000 }),
    creatorId: text(),
    status: predictionStatusEnum().notNull().default('PENDING'),
    isAiGenerated: boolean().notNull().default(false),
    b: doublePrecision().notNull().default(120),
    qYes: doublePrecision().notNull().default(0),
    qNo: doublePrecision().notNull().default(0),
    volume: integer().notNull().default(0),
    closesAt: timestamp({ precision: 3 }),
    resolvedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    resolverKey: varchar({ length: 120 }),
    resolverParams: jsonb().$type<JsonValue>(),
    subjectUrl: varchar({ length: 200 }),
    autoResolveAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'prediction_pkey', columns: [t.id] }),
    index('prediction_status_createdAt_idx').on(t.status, t.createdAt.desc().nullsFirst()),
    index('prediction_resolverKey_status_idx').on(t.resolverKey, t.status),
    index('prediction_creatorId_status_idx').on(t.creatorId, t.status),
    foreignKey({ name: 'prediction_creatorId_fkey', columns: [t.creatorId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const predictionPosition = pgTable(
  'prediction_position',
  {
    id: text().notNull().$defaultFn(cuid),
    predictionId: text().notNull(),
    userId: text().notNull(),
    yesShares: doublePrecision().notNull().default(0),
    noShares: doublePrecision().notNull().default(0),
    spent: integer().notNull().default(0),
    received: integer().notNull().default(0),
    settled: boolean().notNull().default(false),
    lastP: doublePrecision(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'prediction_position_pkey', columns: [t.id] }),
    index('prediction_position_userId_idx').on(t.userId),
    uniqueIndex('prediction_position_predictionId_userId_key').on(t.predictionId, t.userId),
    foreignKey({
      name: 'prediction_position_predictionId_fkey',
      columns: [t.predictionId],
      foreignColumns: [prediction.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'prediction_position_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const creatorMembership = pgTable(
  'creator_membership',
  {
    id: text().notNull().$defaultFn(cuid),
    creatorId: text().notNull(),
    supporterId: text().notNull(),
    priceCoins: integer().notNull(),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    tierId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'creator_membership_pkey', columns: [t.id] }),
    index('creator_membership_supporterId_idx').on(t.supporterId),
    index('creator_membership_expiresAt_idx').on(t.expiresAt),
    index('creator_membership_tierId_idx').on(t.tierId),
    uniqueIndex('creator_membership_creatorId_supporterId_key').on(t.creatorId, t.supporterId),
    foreignKey({ name: 'creator_membership_creatorId_fkey', columns: [t.creatorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'creator_membership_supporterId_fkey', columns: [t.supporterId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'creator_membership_tierId_fkey', columns: [t.tierId], foreignColumns: [creatorTier.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const promoClaim = pgTable(
  'promo_claim',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    promo: varchar({ length: 64 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'promo_claim_pkey', columns: [t.id] }),
    uniqueIndex('promo_claim_userId_promo_key').on(t.userId, t.promo),
    foreignKey({ name: 'promo_claim_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const giftMembership = pgTable(
  'gift_membership',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    gifterId: text(),
    tier: varchar({ length: 16 }).notNull(),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'gift_membership_pkey', columns: [t.id] }),
    index('gift_membership_userId_expiresAt_idx').on(t.userId, t.expiresAt),
    foreignKey({ name: 'gift_membership_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'gift_membership_gifterId_fkey', columns: [t.gifterId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const subscription = pgTable(
  'Subscription',
  {
    id: text().notNull().$defaultFn(cuid),
    plan: text().notNull(),
    referenceId: text().notNull(),
    stripeCustomerId: text(),
    stripeSubscriptionId: text(),
    status: text(),
    periodStart: timestamp({ precision: 3 }),
    periodEnd: timestamp({ precision: 3 }),
    cancelAtPeriodEnd: boolean(),
    seats: integer(),
    trialStart: timestamp({ precision: 3 }),
    trialEnd: timestamp({ precision: 3 }),
    cancelAt: timestamp({ precision: 3 }),
    canceledAt: timestamp({ precision: 3 }),
    endedAt: timestamp({ precision: 3 }),
    billingInterval: text(),
    stripeScheduleId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'Subscription_pkey', columns: [t.id] }),
    index('Subscription_referenceId_idx').on(t.referenceId),
    index('Subscription_stripeCustomerId_idx').on(t.stripeCustomerId),
  ],
);

export const userAchievement = pgTable(
  'user_achievement',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    achievementId: varchar({ length: 64 }).notNull(),
    progress: integer().notNull().default(0),
    unlockedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_achievement_pkey', columns: [t.id] }),
    index('user_achievement_userId_unlockedAt_idx').on(t.userId, t.unlockedAt),
    uniqueIndex('user_achievement_userId_achievementId_key').on(t.userId, t.achievementId),
    foreignKey({ name: 'user_achievement_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const achievementTrack = pgTable(
  'achievement_track',
  {
    userId: text().notNull(),
    achievementId: varchar({ length: 64 }).notNull(),
    notifiedPct: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'achievement_track_pkey', columns: [t.userId, t.achievementId] }),
    foreignKey({ name: 'achievement_track_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const cardDrop = pgTable(
  'card_drop',
  {
    userId: text().notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    dropIndex: smallint().notNull(),
    cardIndex: smallint().notNull(),
    foil: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'card_drop_pkey', columns: [t.userId, t.gameId, t.dropIndex] }),
    foreignKey({ name: 'card_drop_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const userGems = pgTable(
  'user_gems',
  {
    userId: text().notNull(),
    gems: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_gems_pkey', columns: [t.userId] }),
    check('user_gems_nonnegative', sql`(gems >= 0)`),
    foreignKey({ name: 'user_gems_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gemEntry = pgTable(
  'gem_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    delta: integer().notNull(),
    reason: varchar({ length: 16 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'gem_entry_pkey', columns: [t.id] }),
    index('gem_entry_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'gem_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const cardBuyOrder = pgTable(
  'card_buy_order',
  {
    id: text().notNull().$defaultFn(cuid),
    buyerId: text().notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    cardIndex: smallint().notNull(),
    foil: boolean().notNull().default(false),
    priceCoins: integer().notNull(),
    status: buyOrderStatusEnum().notNull().default('OPEN'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    closedAt: timestamp({ precision: 3 }),
    filledListingId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'card_buy_order_pkey', columns: [t.id] }),
    index('card_buy_order_gameId_cardIndex_foil_status_priceCoins_idx').on(
      t.gameId,
      t.cardIndex,
      t.foil,
      t.status,
      t.priceCoins.desc().nullsFirst(),
    ),
    index('card_buy_order_buyerId_status_idx').on(t.buyerId, t.status),
    uniqueIndex('card_buy_order_one_open_per_card')
      .on(t.buyerId, t.gameId, t.cardIndex, t.foil)
      .where(sql`(status = 'OPEN'::"BuyOrderStatus")`),
    check('card_buy_order_price_positive', sql`("priceCoins" > 0)`),
    foreignKey({ name: 'card_buy_order_buyerId_fkey', columns: [t.buyerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const cardTrade = pgTable(
  'card_trade',
  {
    id: text().notNull().$defaultFn(cuid),
    fromId: text().notNull(),
    toId: text().notNull(),
    status: cardTradeStatusEnum().notNull().default('PENDING'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    closedAt: timestamp({ precision: 3 }),
    expiresAt: timestamp({ precision: 3 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'card_trade_pkey', columns: [t.id] }),
    index('card_trade_toId_status_idx').on(t.toId, t.status),
    index('card_trade_fromId_status_idx').on(t.fromId, t.status),
    check('card_trade_not_self', sql`("fromId" <> "toId")`),
    foreignKey({ name: 'card_trade_fromId_fkey', columns: [t.fromId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'card_trade_toId_fkey', columns: [t.toId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const cardTradeItem = pgTable(
  'card_trade_item',
  {
    tradeId: text().notNull(),
    fromGives: boolean().notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    cardIndex: smallint().notNull(),
    foil: boolean().notNull().default(false),
    qty: smallint().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'card_trade_item_pkey', columns: [t.tradeId, t.fromGives, t.gameId, t.cardIndex, t.foil] }),
    check('card_trade_item_qty_positive', sql`(qty > 0)`),
    foreignKey({ name: 'card_trade_item_tradeId_fkey', columns: [t.tradeId], foreignColumns: [cardTrade.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const streak = pgTable(
  'streak',
  {
    userId: text().notNull(),
    kind: varchar({ length: 16 }).notNull(),
    current: integer().notNull().default(0),
    longest: integer().notNull().default(0),
    lastDay: varchar({ length: 10 }),
    lastCheckIn: timestamp({ precision: 3 }),
    totalDays: integer().notNull().default(0),
    freezeTokens: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'streak_pkey', columns: [t.userId, t.kind] }),
    index('streak_kind_lastCheckIn_idx').on(t.kind, t.lastCheckIn),
    foreignKey({ name: 'streak_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const userInventory = pgTable(
  'user_inventory',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    itemId: varchar({ length: 64 }).notNull(),
    kind: shopItemKindEnum().notNull(),
    equipped: boolean().notNull().default(false),
    acquiredAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_inventory_pkey', columns: [t.id] }),
    index('user_inventory_userId_kind_idx').on(t.userId, t.kind),
    index('user_inventory_userId_equipped_idx').on(t.userId, t.equipped),
    uniqueIndex('user_inventory_userId_itemId_key').on(t.userId, t.itemId),
    foreignKey({ name: 'user_inventory_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const coinTransaction = pgTable(
  'coin_transaction',
  {
    id: text().notNull().$defaultFn(cuid),
    senderId: text(),
    recipientId: text(),
    amount: bigint({ mode: 'bigint' }).notNull(),
    type: coinTxnTypeEnum().notNull(),
    note: varchar({ length: 280 }),
    entityType: varchar({ length: 32 }),
    entityId: varchar({ length: 64 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    idempotencyKey: varchar({ length: 128 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'coin_transaction_pkey', columns: [t.id] }),
    uniqueIndex('coin_transaction_idempotencyKey_key').on(t.idempotencyKey),
    index('coin_transaction_recipientId_createdAt_idx').on(t.recipientId, t.createdAt.desc().nullsFirst()),
    index('coin_transaction_senderId_createdAt_idx').on(t.senderId, t.createdAt.desc().nullsFirst()),
    index('coin_transaction_createdAt_type_idx').on(t.createdAt.desc().nullsFirst(), t.type),
    check('coin_transaction_has_party', sql`(("senderId" IS NOT NULL) OR ("recipientId" IS NOT NULL))`),
    check('coin_transaction_amount_positive', sql`(amount > 0)`),
    foreignKey({ name: 'coin_transaction_senderId_fkey', columns: [t.senderId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'coin_transaction_recipientId_fkey', columns: [t.recipientId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const coinAdjustment = pgTable(
  'coin_adjustment',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    adminId: text(),
    delta: integer().notNull(),
    reason: varchar({ length: 24 }).notNull(),
    note: varchar({ length: 280 }),
    transactionId: text().notNull(),
    reversesId: text(),
    reversedById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'coin_adjustment_pkey', columns: [t.id] }),
    uniqueIndex('coin_adjustment_transactionId_key').on(t.transactionId),
    uniqueIndex('coin_adjustment_reversesId_key').on(t.reversesId),
    uniqueIndex('coin_adjustment_reversedById_key').on(t.reversedById),
    index('coin_adjustment_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'coin_adjustment_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'coin_adjustment_adminId_fkey', columns: [t.adminId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const userQuest = pgTable(
  'user_quest',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    questId: varchar({ length: 64 }).notNull(),
    periodKey: varchar({ length: 16 }).notNull(),
    progress: integer().notNull().default(0),
    completed: boolean().notNull().default(false),
    claimed: boolean().notNull().default(false),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_quest_pkey', columns: [t.id] }),
    index('user_quest_userId_periodKey_idx').on(t.userId, t.periodKey),
    uniqueIndex('user_quest_userId_questId_periodKey_key').on(t.userId, t.questId, t.periodKey),
    foreignKey({ name: 'user_quest_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const userSeasonProgress = pgTable(
  'user_season_progress',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    seasonId: varchar({ length: 32 }).notNull(),
    seasonXp: integer().notNull().default(0),
    premium: boolean().notNull().default(false),
    claimedFree: jsonb().$type<JsonValue>().notNull().default([]),
    claimedPaid: jsonb().$type<JsonValue>().notNull().default([]),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_season_progress_pkey', columns: [t.id] }),
    uniqueIndex('user_season_progress_userId_seasonId_key').on(t.userId, t.seasonId),
    foreignKey({ name: 'user_season_progress_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const dailyWheelSpin = pgTable(
  'daily_wheel_spin',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    dateKey: varchar({ length: 16 }).notNull(),
    reward: integer().notNull(),
    segment: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'daily_wheel_spin_pkey', columns: [t.id] }),
    uniqueIndex('daily_wheel_spin_userId_dateKey_key').on(t.userId, t.dateKey),
    foreignKey({ name: 'daily_wheel_spin_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const coinStake = pgTable(
  'coin_stake',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    principal: bigint({ mode: 'bigint' }).notNull().default(0n),
    accrued: bigint({ mode: 'bigint' }).notNull().default(0n),
    autoReinvest: boolean().notNull().default(false),
    lastAccrued: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'coin_stake_pkey', columns: [t.id] }),
    uniqueIndex('coin_stake_userId_key').on(t.userId),
    foreignKey({ name: 'coin_stake_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const imageGenBudget = pgTable(
  'image_gen_budget',
  {
    day: text().notNull(),
    count: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'image_gen_budget_pkey', columns: [t.day] })],
);

export const redemptionRequest = pgTable(
  'redemption_request',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    kind: redemptionKindEnum().notNull(),
    amountCoins: integer().notNull(),
    tierGranted: varchar({ length: 16 }),
    monthsGranted: integer(),
    fiatValueCents: integer(),
    note: varchar({ length: 500 }),
    status: redemptionStatusEnum().notNull().default('PENDING'),
    reviewedById: text(),
    reviewNote: varchar({ length: 500 }),
    externalRef: varchar({ length: 120 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    reviewedAt: timestamp({ precision: 3 }),
    fulfilledAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'redemption_request_pkey', columns: [t.id] }),
    index('redemption_request_status_createdAt_idx').on(t.status, t.createdAt.desc().nullsFirst()),
    index('redemption_request_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'redemption_request_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'redemption_request_reviewedById_fkey', columns: [t.reviewedById], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const creatorTier = pgTable(
  'creator_tier',
  {
    id: text().notNull().$defaultFn(cuid),
    creatorId: text().notNull(),
    name: varchar({ length: 40 }).notNull(),
    priceCoins: integer().notNull(),
    perks: jsonb().$type<JsonValue>().notNull().default([]),
    sortOrder: integer().notNull().default(0),
    active: boolean().notNull().default(true),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'creator_tier_pkey', columns: [t.id] }),
    index('creator_tier_creatorId_active_idx').on(t.creatorId, t.active),
    foreignKey({ name: 'creator_tier_creatorId_fkey', columns: [t.creatorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const listing = pgTable(
  'listing',
  {
    id: text().notNull().$defaultFn(cuid),
    kind: listingKindEnum().notNull(),
    sellerId: text().notNull(),
    priceCoins: integer().notNull(),
    status: listingStatusEnum().notNull().default('ACTIVE'),
    buyerId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    closedAt: timestamp({ precision: 3 }),
    reviewedAt: timestamp({ precision: 3 }),
    inventoryId: text(),
    itemId: varchar({ length: 64 }),
    gameId: varchar({ length: 64 }),
    cardIndex: smallint(),
    foil: boolean().notNull().default(false),
    title: varchar({ length: 80 }),
    description: varchar({ length: 500 }),
    deliverable: text(),
    salesCount: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'listing_pkey', columns: [t.id] }),
    uniqueIndex('listing_inventoryId_key').on(t.inventoryId),
    index('listing_kind_status_itemId_priceCoins_idx').on(t.kind, t.status, t.itemId, t.priceCoins),
    index('listing_kind_status_gameId_cardIndex_foil_priceCoins_idx').on(
      t.kind,
      t.status,
      t.gameId,
      t.cardIndex,
      t.foil,
      t.priceCoins,
    ),
    index('listing_sellerId_kind_status_idx').on(t.sellerId, t.kind, t.status),
    index('listing_buyerId_idx').on(t.buyerId),
    check(
      'listing_kind_fields',
      sql`(((kind <> 'COSMETIC'::"ListingKind") OR (("inventoryId" IS NOT NULL) AND ("itemId" IS NOT NULL))) AND ((kind <> 'CARD'::"ListingKind") OR (("gameId" IS NOT NULL) AND ("cardIndex" IS NOT NULL))) AND ((kind <> 'PRODUCT'::"ListingKind") OR (title IS NOT NULL)))`,
    ),
    foreignKey({ name: 'listing_sellerId_fkey', columns: [t.sellerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'listing_buyerId_fkey', columns: [t.buyerId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const listingPurchase = pgTable(
  'listing_purchase',
  {
    id: text().notNull().$defaultFn(cuid),
    listingId: text().notNull(),
    buyerId: text().notNull(),
    pricePaid: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'listing_purchase_pkey', columns: [t.id] }),
    index('listing_purchase_buyerId_idx').on(t.buyerId),
    uniqueIndex('listing_purchase_listingId_buyerId_key').on(t.listingId, t.buyerId),
    foreignKey({ name: 'listing_purchase_listingId_fkey', columns: [t.listingId], foreignColumns: [listing.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'listing_purchase_buyerId_fkey', columns: [t.buyerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const contentAward = pgTable(
  'content_award',
  {
    id: text().notNull().$defaultFn(cuid),
    awardId: varchar({ length: 32 }).notNull(),
    giverId: text().notNull(),
    anonymous: boolean().notNull().default(false),
    hidden: boolean().notNull().default(false),
    entityType: varchar({ length: 24 }).notNull(),
    entityId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'content_award_pkey', columns: [t.id] }),
    index('content_award_entityType_entityId_idx').on(t.entityType, t.entityId),
    index('content_award_giverId_createdAt_idx').on(t.giverId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'content_award_giverId_fkey', columns: [t.giverId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const wishlistEntry = pgTable(
  'wishlist_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    entityType: varchar({ length: 24 }).notNull(),
    entityId: text().notNull(),
    targetPrice: integer(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastSeenPrice: integer(),
    lastAlertKey: varchar({ length: 40 }),
    lastAlertAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'wishlist_entry_pkey', columns: [t.id] }),
    index('wishlist_entry_entityType_entityId_idx').on(t.entityType, t.entityId),
    uniqueIndex('wishlist_entry_userId_entityType_entityId_key').on(t.userId, t.entityType, t.entityId),
    foreignKey({ name: 'wishlist_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const aiUsage = pgTable(
  'ai_usage',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text(),
    task: varchar({ length: 40 }).notNull(),
    provider: varchar({ length: 20 }).notNull(),
    model: varchar({ length: 60 }).notNull(),
    promptId: varchar({ length: 60 }),
    promptVer: integer(),
    inTokens: integer().notNull().default(0),
    outTokens: integer().notNull().default(0),
    cacheHitTokens: integer().notNull().default(0),
    costMicros: integer().notNull().default(0),
    ok: boolean().notNull().default(true),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ai_usage_pkey', columns: [t.id] }),
    index('ai_usage_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('ai_usage_createdAt_idx').on(t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'ai_usage_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const achievementRarity = pgTable(
  'achievement_rarity',
  {
    achievementId: varchar({ length: 80 }).notNull(),
    holders: integer().notNull().default(0),
    pct: doublePrecision().notNull().default(0),
    computedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'achievement_rarity_pkey', columns: [t.achievementId] }),
    index('achievement_rarity_pct_idx').on(t.pct),
  ],
);

export const pool = pgTable(
  'pool',
  {
    id: text().notNull().$defaultFn(cuid),
    creatorId: text().notNull(),
    purpose: varchar({ length: 24 }).notNull(),
    targetId: text(),
    goalCoins: integer().notNull(),
    raised: integer().notNull().default(0),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    settledAt: timestamp({ precision: 3 }),
    refundedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'pool_pkey', columns: [t.id] }),
    index('pool_expiresAt_settledAt_refundedAt_idx').on(t.expiresAt, t.settledAt, t.refundedAt),
    index('pool_creatorId_idx').on(t.creatorId),
    foreignKey({ name: 'pool_creatorId_fkey', columns: [t.creatorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const poolContribution = pgTable(
  'pool_contribution',
  {
    id: bigserial({ mode: 'bigint' }),
    poolId: text().notNull(),
    userId: text().notNull(),
    coins: integer().notNull(),
    refundedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'pool_contribution_pkey', columns: [t.id] }),
    index('pool_contribution_poolId_idx').on(t.poolId),
    index('pool_contribution_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'pool_contribution_poolId_fkey', columns: [t.poolId], foreignColumns: [pool.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'pool_contribution_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const kaikaiDebtEntry = pgTable(
  'kaikai_debt_entry',
  {
    id: text().notNull().$defaultFn(uuidv7),
    source: varchar({ length: 8 }).notNull().default('member'),
    item: varchar({ length: 80 }).notNull(),
    note: varchar({ length: 180 }).notNull(),
    category: varchar({ length: 16 }).notNull(),
    amountCents: integer().notNull(),
    claim: varchar({ length: 500 }),
    addedById: text(),
    creditorId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'kaikai_debt_entry_pkey', columns: [t.id] }),
    index('kaikai_debt_entry_createdAt_id_idx').on(t.createdAt.desc().nullsFirst(), t.id.desc().nullsFirst()),
    index('kaikai_debt_entry_addedById_createdAt_idx').on(t.addedById, t.createdAt.desc().nullsFirst()),
    index('kaikai_debt_entry_source_createdAt_idx').on(t.source, t.createdAt),
    index('kaikai_debt_entry_creditorId_createdAt_idx').on(t.creditorId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'kaikai_debt_entry_addedById_fkey', columns: [t.addedById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'kaikai_debt_entry_creditorId_fkey', columns: [t.creditorId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const savingsGoal = pgTable(
  'savings_goal',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    kind: varchar({ length: 16 }).notNull(),
    itemId: varchar({ length: 64 }),
    title: varchar({ length: 80 }).notNull(),
    targetCoins: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    reachedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'savings_goal_pkey', columns: [t.id] }),
    index('savings_goal_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'savings_goal_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const communityGoal = pgTable(
  'community_goal',
  {
    id: text().notNull().$defaultFn(cuid),
    title: varchar({ length: 120 }).notNull(),
    description: varchar({ length: 600 }).notNull().default(''),
    unlock: varchar({ length: 160 }).notNull(),
    targetCoins: integer().notNull(),
    raisedCoins: integer().notNull().default(0),
    deadline: timestamp({ precision: 3 }).notNull(),
    status: varchar({ length: 12 }).notNull().default('OPEN'),
    createdById: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    fundedAt: timestamp({ precision: 3 }),
    fulfilledAt: timestamp({ precision: 3 }),
    refundedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_goal_pkey', columns: [t.id] }),
    index('community_goal_status_deadline_idx').on(t.status, t.deadline),
    index('community_goal_createdAt_idx').on(t.createdAt.desc().nullsFirst()),
  ],
);

export const communityGoalPledge = pgTable(
  'community_goal_pledge',
  {
    id: bigserial({ mode: 'bigint' }),
    goalId: text().notNull(),
    userId: text().notNull(),
    coins: integer().notNull(),
    refundedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'community_goal_pledge_pkey', columns: [t.id] }),
    index('community_goal_pledge_goalId_refundedAt_idx').on(t.goalId, t.refundedAt),
    index('community_goal_pledge_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'community_goal_pledge_goalId_fkey', columns: [t.goalId], foreignColumns: [communityGoal.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'community_goal_pledge_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const scheduledGift = pgTable(
  'scheduled_gift',
  {
    id: text().notNull().$defaultFn(cuid),
    senderId: text().notNull(),
    recipientId: text(),
    itemId: varchar({ length: 64 }).notNull(),
    price: integer().notNull(),
    message: varchar({ length: 200 }),
    deliverAt: timestamp({ precision: 3 }).notNull(),
    status: varchar({ length: 12 }).notNull().default('SCHEDULED'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    deliveredAt: timestamp({ precision: 3 }),
    unwrappedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'scheduled_gift_pkey', columns: [t.id] }),
    index('scheduled_gift_status_deliverAt_idx').on(t.status, t.deliverAt),
    index('scheduled_gift_recipientId_status_deliverAt_idx').on(t.recipientId, t.status, t.deliverAt),
    index('scheduled_gift_senderId_createdAt_idx').on(t.senderId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'scheduled_gift_senderId_fkey', columns: [t.senderId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'scheduled_gift_recipientId_fkey', columns: [t.recipientId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const giftExchange = pgTable(
  'gift_exchange',
  {
    id: text().notNull().$defaultFn(cuid),
    organizerId: text().notNull(),
    kind: varchar({ length: 8 }).notNull().default('GIFT'),
    title: varchar({ length: 80 }).notNull(),
    theme: varchar({ length: 80 }),
    budget: integer(),
    drawAt: timestamp({ precision: 3 }).notNull(),
    revealAt: timestamp({ precision: 3 }).notNull(),
    status: varchar({ length: 10 }).notNull().default('OPEN'),
    seed: integer(),
    singleCycle: boolean(),
    drawnAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'gift_exchange_pkey', columns: [t.id] }),
    index('gift_exchange_organizerId_idx').on(t.organizerId),
    index('gift_exchange_status_drawAt_idx').on(t.status, t.drawAt),
    foreignKey({ name: 'gift_exchange_organizerId_fkey', columns: [t.organizerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const giftExchangeMember = pgTable(
  'gift_exchange_member',
  {
    id: text().notNull().$defaultFn(cuid),
    exchangeId: text().notNull(),
    userId: text().notNull(),
    recipientId: text(),
    excludeIds: text().array(),
    tracks: jsonb().$type<JsonValue>(),
    giftedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'gift_exchange_member_pkey', columns: [t.id] }),
    index('gift_exchange_member_userId_idx').on(t.userId),
    index('gift_exchange_member_recipientId_idx').on(t.recipientId),
    uniqueIndex('gift_exchange_member_exchangeId_userId_key').on(t.exchangeId, t.userId),
    foreignKey({
      name: 'gift_exchange_member_exchangeId_fkey',
      columns: [t.exchangeId],
      foreignColumns: [giftExchange.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'gift_exchange_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'gift_exchange_member_recipientId_fkey', columns: [t.recipientId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const kudos = pgTable(
  'kudos',
  {
    id: text().notNull().$defaultFn(cuid),
    fromId: text().notNull(),
    toId: text().notNull(),
    reason: varchar({ length: 200 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'kudos_pkey', columns: [t.id] }),
    index('kudos_toId_createdAt_idx').on(t.toId, t.createdAt.desc().nullsFirst()),
    index('kudos_fromId_createdAt_idx').on(t.fromId, t.createdAt),
    foreignKey({ name: 'kudos_fromId_fkey', columns: [t.fromId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'kudos_toId_fkey', columns: [t.toId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const achievementTip = pgTable(
  'achievement_tip',
  {
    id: text().notNull().$defaultFn(cuid),
    achievementId: varchar({ length: 64 }).notNull(),
    userId: text().notNull(),
    body: varchar({ length: 500 }).notNull(),
    votes: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    moderatedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'achievement_tip_pkey', columns: [t.id] }),
    index('achievement_tip_achievementId_votes_idx').on(t.achievementId, t.votes.desc().nullsFirst()),
    index('achievement_tip_userId_idx').on(t.userId),
    foreignKey({ name: 'achievement_tip_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const achievementTipVote = pgTable(
  'achievement_tip_vote',
  {
    tipId: text().notNull(),
    userId: text().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'achievement_tip_vote_pkey', columns: [t.tipId, t.userId] }),
    index('achievement_tip_vote_userId_idx').on(t.userId),
    foreignKey({ name: 'achievement_tip_vote_tipId_fkey', columns: [t.tipId], foreignColumns: [achievementTip.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'achievement_tip_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const predictionSeason = pgTable(
  'prediction_season',
  {
    id: text().notNull().$defaultFn(cuid),
    title: varchar({ length: 80 }).notNull(),
    startsAt: timestamp({ precision: 3 }).notNull(),
    endsAt: timestamp({ precision: 3 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'prediction_season_pkey', columns: [t.id] }),
    index('prediction_season_endsAt_idx').on(t.endsAt),
  ],
);

export const predictionSeasonMarket = pgTable(
  'prediction_season_market',
  {
    seasonId: text().notNull(),
    predictionId: text().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'prediction_season_market_pkey', columns: [t.seasonId, t.predictionId] }),
    index('prediction_season_market_predictionId_idx').on(t.predictionId),
    foreignKey({
      name: 'prediction_season_market_seasonId_fkey',
      columns: [t.seasonId],
      foreignColumns: [predictionSeason.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'prediction_season_market_predictionId_fkey',
      columns: [t.predictionId],
      foreignColumns: [prediction.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const predictionComment = pgTable(
  'prediction_comment',
  {
    id: text().notNull().$defaultFn(cuid),
    predictionId: text().notNull(),
    userId: text().notNull(),
    body: varchar({ length: 500 }).notNull(),
    side: varchar({ length: 3 }),
    shares: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'prediction_comment_pkey', columns: [t.id] }),
    index('prediction_comment_predictionId_createdAt_idx').on(t.predictionId, t.createdAt.desc().nullsFirst()),
    index('prediction_comment_userId_idx').on(t.userId),
    foreignKey({
      name: 'prediction_comment_predictionId_fkey',
      columns: [t.predictionId],
      foreignColumns: [prediction.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'prediction_comment_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
