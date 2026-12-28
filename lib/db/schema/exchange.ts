import { sql } from 'drizzle-orm';
import {
  bigint,
  bigserial,
  boolean,
  bytea,
  date,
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
import { rMHark } from './social';

export const exchangeSeason = pgTable(
  'exchange_season',
  {
    id: bigserial({ mode: 'bigint' }),
    seed: bigint({ mode: 'bigint' }).notNull(),
    startsAt: timestamp('starts_at', { precision: 3, withTimezone: true }).notNull(),
    endsAt: timestamp('ends_at', { precision: 3, withTimezone: true }).notNull(),
    status: varchar({ length: 16 }).notNull().default('active'),
    createdAt: timestamp('created_at', { precision: 3, withTimezone: true })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_season_pkey', columns: [t.id] }),
    index('exchange_season_status_idx').on(t.status),
  ],
);

export const exchangeAccount = pgTable(
  'exchange_account',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text('user_id'),
    isBot: boolean('is_bot').notNull().default(false),
    firmId: varchar('firm_id', { length: 32 }),
    seasonId: bigint('season_id', { mode: 'bigint' }).notNull(),
    cash: bigint({ mode: 'bigint' }).notNull(),
    reserved: bigint({ mode: 'bigint' }).notNull().default(0n),
    createdAt: timestamp('created_at', { precision: 3, withTimezone: true })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp('updated_at', { precision: 3, withTimezone: true })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_account_pkey', columns: [t.id] }),
    index('exchange_account_user_id_idx').on(t.userId),
    uniqueIndex('exchange_account_season_id_user_id_key').on(t.seasonId, t.userId),
    foreignKey({ name: 'exchange_account_season_id_fkey', columns: [t.seasonId], foreignColumns: [exchangeSeason.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const exchangePosition = pgTable(
  'exchange_position',
  {
    accountId: bigint('account_id', { mode: 'bigint' }).notNull(),
    symbol: varchar({ length: 8 }).notNull(),
    qty: bigint({ mode: 'bigint' }).notNull(),
    reserved: bigint({ mode: 'bigint' }).notNull().default(0n),
    avgPx: bigint('avg_px', { mode: 'bigint' }).notNull().default(0n),
    updatedAt: timestamp('updated_at', { precision: 3, withTimezone: true })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_position_pkey', columns: [t.accountId, t.symbol] }),
    foreignKey({
      name: 'exchange_position_account_id_fkey',
      columns: [t.accountId],
      foreignColumns: [exchangeAccount.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const exchangeOrder = pgTable(
  'exchange_order',
  {
    id: bigint({ mode: 'bigint' }).notNull(),
    accountId: bigint('account_id', { mode: 'bigint' }).notNull(),
    symbol: varchar({ length: 8 }).notNull(),
    side: varchar({ length: 4 }).notNull(),
    type: varchar({ length: 8 }).notNull(),
    price: bigint({ mode: 'bigint' }),
    qty: bigint({ mode: 'bigint' }).notNull(),
    filledQty: bigint('filled_qty', { mode: 'bigint' }).notNull().default(0n),
    tif: varchar({ length: 4 }).notNull(),
    postOnly: boolean('post_only').notNull().default(false),
    clientOrderId: varchar('client_order_id', { length: 64 }),
    status: varchar({ length: 16 }).notNull(),
    rejectReason: varchar('reject_reason', { length: 32 }),
    createdAt: timestamp('created_at', { precision: 3, withTimezone: true }).notNull(),
    updatedAt: timestamp('updated_at', { precision: 3, withTimezone: true }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_order_pkey', columns: [t.id] }),
    index('exchange_order_account_id_status_idx').on(t.accountId, t.status),
    index('exchange_order_account_id_created_at_idx').on(t.accountId, t.createdAt),
  ],
);

export const exchangeFill = pgTable(
  'exchange_fill',
  {
    id: bigint({ mode: 'bigint' }).notNull(),
    orderId: bigint('order_id', { mode: 'bigint' }).notNull(),
    accountId: bigint('account_id', { mode: 'bigint' }).notNull(),
    tradeId: bigint('trade_id', { mode: 'bigint' }).notNull(),
    symbol: varchar({ length: 8 }).notNull(),
    side: varchar({ length: 4 }).notNull(),
    price: bigint({ mode: 'bigint' }).notNull(),
    qty: bigint({ mode: 'bigint' }).notNull(),
    fee: bigint({ mode: 'bigint' }).notNull(),
    liquidity: varchar({ length: 5 }).notNull(),
    ts: timestamp({ precision: 3, withTimezone: true }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_fill_pkey', columns: [t.id] }),
    index('exchange_fill_account_id_ts_idx').on(t.accountId, t.ts),
    index('exchange_fill_account_id_symbol_ts_idx').on(t.accountId, t.symbol, t.ts),
  ],
);

export const exchangeTrade = pgTable(
  'exchange_trade',
  {
    id: bigint({ mode: 'bigint' }).notNull(),
    seq: bigint({ mode: 'bigint' }).notNull(),
    symbol: varchar({ length: 8 }).notNull(),
    price: bigint({ mode: 'bigint' }).notNull(),
    qty: bigint({ mode: 'bigint' }).notNull(),
    aggressor: varchar({ length: 4 }).notNull(),
    makerOrderId: bigint('maker_order_id', { mode: 'bigint' }).notNull(),
    takerOrderId: bigint('taker_order_id', { mode: 'bigint' }).notNull(),
    ts: timestamp({ precision: 3, withTimezone: true }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_trade_pkey', columns: [t.id] }),
    index('exchange_trade_symbol_id_idx').on(t.symbol, t.id),
    index('exchange_trade_ts_idx').on(t.ts),
  ],
);

export const exchangeCandle = pgTable(
  'exchange_candle',
  {
    symbol: varchar({ length: 8 }).notNull(),
    interval: varchar({ length: 3 }).notNull(),
    t: timestamp({ precision: 3, withTimezone: true }).notNull(),
    o: bigint({ mode: 'bigint' }).notNull(),
    h: bigint({ mode: 'bigint' }).notNull(),
    l: bigint({ mode: 'bigint' }).notNull(),
    c: bigint({ mode: 'bigint' }).notNull(),
    v: bigint({ mode: 'bigint' }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_candle_pkey', columns: [t.symbol, t.interval, t.t] }),
  ],
);

export const exchangeNews = pgTable(
  'exchange_news',
  {
    id: bigserial({ mode: 'bigint' }),
    ts: timestamp({ precision: 3, withTimezone: true }).notNull(),
    symbols: text().array(),
    headline: varchar({ length: 280 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_news_pkey', columns: [t.id] }),
    index('exchange_news_ts_idx').on(t.ts),
  ],
);

export const exchangeJournal = pgTable(
  'exchange_journal',
  {
    seq: bigint({ mode: 'bigint' }).notNull(),
    ts: timestamp({ precision: 3, withTimezone: true }).notNull(),
    event: jsonb().$type<JsonValue>().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_journal_pkey', columns: [t.seq] }),
    index('exchange_journal_ts_idx').on(t.ts),
  ],
);

export const exchangeSnapshot = pgTable(
  'exchange_snapshot',
  {
    id: bigserial({ mode: 'bigint' }),
    seq: bigint({ mode: 'bigint' }).notNull(),
    state: bytea().notNull(),
    createdAt: timestamp('created_at', { precision: 3, withTimezone: true })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_snapshot_pkey', columns: [t.id] }),
    index('exchange_snapshot_seq_idx').on(t.seq),
  ],
);

export const exchangeVolumeDaily = pgTable(
  'exchange_volume_daily',
  {
    userId: text('user_id').notNull(),
    day: date({ mode: 'date' }).notNull(),
    notional: bigint({ mode: 'bigint' }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'exchange_volume_daily_pkey', columns: [t.userId, t.day] })],
);

export const exchangeFirmStats = pgTable(
  'exchange_firm_stats',
  {
    id: bigserial({ mode: 'bigint' }),
    firmId: varchar('firm_id', { length: 32 }).notNull(),
    ts: timestamp({ precision: 3, withTimezone: true }).notNull(),
    equity: bigint({ mode: 'bigint' }).notNull(),
    pnlDay: bigint('pnl_day', { mode: 'bigint' }).notNull(),
    pnlSeason: bigint('pnl_season', { mode: 'bigint' }).notNull(),
    volume: bigint({ mode: 'bigint' }).notNull(),
    marketShare: bigint('market_share', { mode: 'bigint' }).notNull(),
    avgSpreadBp: doublePrecision('avg_spread_bp').notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_firm_stats_pkey', columns: [t.id] }),
    index('exchange_firm_stats_firm_id_ts_idx').on(t.firmId, t.ts),
  ],
);

export const exchangeArchive = pgTable(
  'exchange_archive',
  {
    dataset: varchar({ length: 16 }).notNull(),
    day: date({ mode: 'date' }).notNull(),
    key: varchar({ length: 128 }).notNull(),
    bytes: bigint({ mode: 'bigint' }).notNull(),
    md5: varchar({ length: 32 }).notNull(),
    rows: bigint({ mode: 'bigint' }).notNull(),
    verifiedAt: timestamp('verified_at', { precision: 3, withTimezone: true })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'exchange_archive_pkey', columns: [t.dataset, t.day] })],
);

export const exchangeTradeShare = pgTable(
  'exchange_trade_share',
  {
    id: text().notNull().$defaultFn(cuid),
    postId: text('post_id').notNull(),
    userId: text('user_id').notNull(),
    seasonId: bigint('season_id', { mode: 'bigint' }).notNull(),
    symbol: varchar({ length: 8 }).notNull(),
    status: varchar({ length: 8 }).notNull(),
    qty: bigint({ mode: 'bigint' }).notNull(),
    qtyDecimals: integer('qty_decimals').notNull(),
    entryPx: bigint('entry_px', { mode: 'bigint' }).notNull(),
    exitPx: bigint('exit_px', { mode: 'bigint' }).notNull(),
    entryAt: timestamp('entry_at', { precision: 3, withTimezone: true }).notNull(),
    exitAt: timestamp('exit_at', { precision: 3, withTimezone: true }).notNull(),
    pnl: bigint({ mode: 'bigint' }).notNull(),
    pnlBp: integer('pnl_bp').notNull(),
    showAmount: boolean('show_amount').notNull(),
    chartInterval: varchar('chart_interval', { length: 3 }).notNull(),
    chart: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp('created_at', { precision: 3, withTimezone: true })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_trade_share_pkey', columns: [t.id] }),
    uniqueIndex('exchange_trade_share_post_id_key').on(t.postId),
    index('exchange_trade_share_user_id_created_at_idx').on(t.userId, t.createdAt),
    foreignKey({ name: 'exchange_trade_share_post_id_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
