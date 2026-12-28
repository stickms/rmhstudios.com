import { sql } from 'drizzle-orm';
import {
  bigserial,
  boolean,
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

export const emailCampaign = pgTable(
  'email_campaign',
  {
    id: text().notNull().$defaultFn(cuid),
    authorId: text().notNull(),
    subject: varchar({ length: 200 }).notNull(),
    body: text().notNull(),
    imageUrls: text().array().default([]),
    design: jsonb().$type<JsonValue>(),
    category: varchar({ length: 16 }).notNull(),
    audience: jsonb().$type<JsonValue>().notNull(),
    status: varchar({ length: 12 }).notNull().default('sending'),
    total: integer().notNull().default(0),
    sent: integer().notNull().default(0),
    failed: integer().notNull().default(0),
    skipped: integer().notNull().default(0),
    duplicates: integer().notNull().default(0),
    throttled: integer().notNull().default(0),
    ignoreFrequencyCap: boolean().notNull().default(false),
    contentHash: varchar({ length: 64 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastBatchAt: timestamp({ precision: 3 }),
    finishedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'email_campaign_pkey', columns: [t.id] }),
    index('email_campaign_createdAt_idx').on(t.createdAt.desc().nullsFirst()),
    index('email_campaign_contentHash_createdAt_idx').on(t.contentHash, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'email_campaign_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const emailCampaignRecipient = pgTable(
  'email_campaign_recipient',
  {
    campaignId: text().notNull(),
    userId: text().notNull(),
    status: varchar({ length: 8 }).notNull().default('pending'),
    sentAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'email_campaign_recipient_pkey', columns: [t.campaignId, t.userId] }),
    index('email_campaign_recipient_campaignId_status_idx').on(t.campaignId, t.status),
    index('email_campaign_recipient_userId_idx').on(t.userId),
    foreignKey({
      name: 'email_campaign_recipient_campaignId_fkey',
      columns: [t.campaignId],
      foreignColumns: [emailCampaign.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'email_campaign_recipient_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const emailDelivery = pgTable(
  'email_delivery',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    kind: varchar({ length: 16 }).notNull(),
    dedupeKey: varchar({ length: 200 }).notNull(),
    campaignId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'email_delivery_pkey', columns: [t.id] }),
    index('email_delivery_userId_kind_createdAt_idx').on(t.userId, t.kind, t.createdAt.desc().nullsFirst()),
    uniqueIndex('email_delivery_userId_dedupeKey_key').on(t.userId, t.dedupeKey),
    foreignKey({ name: 'email_delivery_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
