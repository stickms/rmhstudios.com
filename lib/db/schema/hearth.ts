import { sql } from 'drizzle-orm';
import {
  boolean,
  doublePrecision,
  foreignKey,
  index,
  integer,
  pgEnum,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  text,
  timestamp,
  uniqueIndex,
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid } from './columns';
import { user } from './auth';

export const homeListingTypeEnum = pgEnum('HomeListingType', ['RENT', 'SALE']);

export type HomeListingType = (typeof homeListingTypeEnum.enumValues)[number];

export const homePropertyTypeEnum = pgEnum('HomePropertyType', [
  'APARTMENT',
  'HOUSE',
  'CONDO',
  'TOWNHOUSE',
  'ROOM',
  'OTHER',
]);

export type HomePropertyType = (typeof homePropertyTypeEnum.enumValues)[number];

export const homeListingStatusEnum = pgEnum('HomeListingStatus', ['ACTIVE', 'RENTED', 'SOLD', 'REMOVED']);

export type HomeListingStatus = (typeof homeListingStatusEnum.enumValues)[number];

export const homeListing = pgTable(
  'home_listing',
  {
    id: text().notNull().$defaultFn(cuid),
    authorId: text(),
    status: homeListingStatusEnum().notNull().default('ACTIVE'),
    listingType: homeListingTypeEnum().notNull(),
    propertyType: homePropertyTypeEnum().notNull(),
    title: varchar({ length: 120 }).notNull(),
    description: varchar({ length: 4000 }).notNull(),
    priceCents: integer().notNull(),
    beds: integer().notNull(),
    baths: doublePrecision().notNull(),
    sqft: integer(),
    address: varchar({ length: 300 }),
    city: varchar({ length: 120 }).notNull(),
    state: varchar({ length: 64 }).notNull(),
    postalCode: varchar({ length: 16 }),
    lat: doublePrecision().notNull(),
    lng: doublePrecision().notNull(),
    amenities: text().array().default([]),
    petsAllowed: boolean().notNull().default(false),
    availableFrom: timestamp({ precision: 3 }),
    images: text().array().default([]),
    aiImages: text().array().default([]),
    imageAlts: text().array().default([]),
    viewsCount: integer().notNull().default(0),
    priceDroppedAt: timestamp({ precision: 3 }),
    moderatedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'home_listing_pkey', columns: [t.id] }),
    index('home_listing_status_listingType_createdAt_idx').on(t.status, t.listingType, t.createdAt),
    index('home_listing_city_state_idx').on(t.city, t.state),
    index('home_listing_authorId_status_idx').on(t.authorId, t.status),
    foreignKey({ name: 'home_listing_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const homeFavorite = pgTable(
  'home_favorite',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    listingId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    priceAlerts: boolean().notNull().default(true),
    priceNoticeAt: timestamp({ precision: 3 }),
    note: varchar({ length: 1000 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'home_favorite_pkey', columns: [t.id] }),
    index('home_favorite_userId_createdAt_idx').on(t.userId, t.createdAt),
    uniqueIndex('home_favorite_userId_listingId_key').on(t.userId, t.listingId),
    index('home_favorite_listingId_idx').on(t.listingId),
    foreignKey({ name: 'home_favorite_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'home_favorite_listingId_fkey', columns: [t.listingId], foreignColumns: [homeListing.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const homeListingPriceChange = pgTable(
  'home_listing_price_change',
  {
    id: text().notNull().$defaultFn(cuid),
    listingId: text().notNull(),
    oldCents: integer().notNull(),
    newCents: integer().notNull(),
    source: varchar({ length: 8 }).notNull(),
    changedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'home_listing_price_change_pkey', columns: [t.id] }),
    index('home_listing_price_change_listingId_changedAt_idx').on(t.listingId, t.changedAt),
    foreignKey({
      name: 'home_listing_price_change_listingId_fkey',
      columns: [t.listingId],
      foreignColumns: [homeListing.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const homeWatch = pgTable(
  'home_watch',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    label: varchar({ length: 120 }).notNull(),
    listingType: homeListingTypeEnum(),
    propertyTypes: homePropertyTypeEnum().array().default([]),
    locationLabel: varchar({ length: 200 }),
    lat: doublePrecision(),
    lng: doublePrecision(),
    radiusKm: integer(),
    minPriceCents: integer(),
    maxPriceCents: integer(),
    minBeds: integer(),
    minBaths: doublePrecision(),
    petsRequired: boolean().notNull().default(false),
    active: boolean().notNull().default(true),
    lastNotifiedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'home_watch_pkey', columns: [t.id] }),
    index('home_watch_userId_createdAt_idx').on(t.userId, t.createdAt),
    index('home_watch_active_idx').on(t.active),
    foreignKey({ name: 'home_watch_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const homeRoommateProfile = pgTable(
  'home_roommate_profile',
  {
    userId: text().notNull(),
    sleep: integer().notNull(),
    guests: integer().notNull(),
    cleanliness: integer().notNull(),
    noise: integer().notNull(),
    pets: varchar({ length: 5 }).notNull(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'home_roommate_profile_pkey', columns: [t.userId] }),
    foreignKey({ name: 'home_roommate_profile_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const hunt = pgTable(
  'hunt',
  {
    id: text().notNull().$defaultFn(cuid),
    title: varchar({ length: 120 }).notNull(),
    active: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'hunt_pkey', columns: [t.id] }),
    index('hunt_active_idx').on(t.active),
  ],
);

export const huntClue = pgTable(
  'hunt_clue',
  {
    id: text().notNull().$defaultFn(cuid),
    huntId: text().notNull(),
    position: integer().notNull(),
    clueText: varchar({ length: 500 }).notNull(),
    hint: varchar({ length: 300 }).notNull().default(''),
    answer: varchar({ length: 120 }).notNull(),
    hiddenPath: varchar({ length: 200 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'hunt_clue_pkey', columns: [t.id] }),
    uniqueIndex('hunt_clue_huntId_position_key').on(t.huntId, t.position),
    foreignKey({ name: 'hunt_clue_huntId_fkey', columns: [t.huntId], foreignColumns: [hunt.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const huntProgress = pgTable(
  'hunt_progress',
  {
    id: text().notNull().$defaultFn(cuid),
    huntId: text().notNull(),
    userId: text().notNull(),
    solved: integer().notNull().default(0),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    finishedAt: timestamp({ precision: 3 }),
    durationMs: integer(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'hunt_progress_pkey', columns: [t.id] }),
    index('hunt_progress_huntId_durationMs_idx').on(t.huntId, t.durationMs),
    index('hunt_progress_userId_idx').on(t.userId),
    uniqueIndex('hunt_progress_huntId_userId_key').on(t.huntId, t.userId),
    foreignKey({ name: 'hunt_progress_huntId_fkey', columns: [t.huntId], foreignColumns: [hunt.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'hunt_progress_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
