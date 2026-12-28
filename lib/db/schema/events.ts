import { sql } from 'drizzle-orm';
import {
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
import { community, eventVenueKindEnum } from './social';

export const eventOwnerEnum = pgEnum('EventOwner', ['COMMUNITY', 'USER', 'PLATFORM']);

export type EventOwner = (typeof eventOwnerEnum.enumValues)[number];

export const eventVisibilityEnum = pgEnum('EventVisibility', ['PUBLIC', 'PRIVATE', 'DRAFT']);

export type EventVisibility = (typeof eventVisibilityEnum.enumValues)[number];

export const event = pgTable(
  'event',
  {
    id: text().notNull().$defaultFn(cuid),
    owner: eventOwnerEnum().notNull(),
    hostId: text(),
    communityId: text(),
    kind: varchar({ length: 24 }).notNull().default('event'),
    title: varchar({ length: 120 }).notNull(),
    description: varchar({ length: 2000 }).notNull().default(''),
    startsAt: timestamp({ precision: 3 }).notNull(),
    endsAt: timestamp({ precision: 3 }),
    venueKind: eventVenueKindEnum(),
    venueRef: varchar({ length: 191 }),
    href: varchar({ length: 200 }),
    capacity: integer(),
    visibility: eventVisibilityEnum().notNull().default('PUBLIC'),
    canceledAt: timestamp({ precision: 3 }),
    recurrence: varchar({ length: 4 }),
    recurUntil: timestamp({ precision: 3 }),
    recurTz: varchar({ length: 64 }),
    rotatingHostIds: text().array().default([]),
    meta: jsonb().$type<JsonValue>().notNull().default({}),
    pollId: varchar({ length: 40 }),
    slotKey: varchar({ length: 96 }),
    createdById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'event_pkey', columns: [t.id] }),
    uniqueIndex('event_pollId_key').on(t.pollId),
    uniqueIndex('event_slotKey_key').on(t.slotKey),
    index('event_communityId_startsAt_idx').on(t.communityId, t.startsAt),
    index('event_hostId_startsAt_idx').on(t.hostId, t.startsAt),
    index('event_startsAt_idx').on(t.startsAt),
    index('event_owner_visibility_startsAt_idx').on(t.owner, t.visibility, t.startsAt),
    foreignKey({ name: 'event_hostId_fkey', columns: [t.hostId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'event_communityId_fkey', columns: [t.communityId], foreignColumns: [community.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rsvp = pgTable(
  'rsvp',
  {
    id: text().notNull().$defaultFn(cuid),
    eventId: text().notNull(),
    userId: text().notNull(),
    status: varchar({ length: 8 }).notNull(),
    occurrenceAt: timestamp({ precision: 3 }).notNull(),
    everyTime: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    waitlistedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rsvp_pkey', columns: [t.id] }),
    index('rsvp_eventId_occurrenceAt_status_waitlistedAt_idx').on(t.eventId, t.occurrenceAt, t.status, t.waitlistedAt),
    index('rsvp_userId_occurrenceAt_idx').on(t.userId, t.occurrenceAt),
    index('rsvp_userId_createdAt_idx').on(t.userId, t.createdAt),
    uniqueIndex('rsvp_eventId_userId_occurrenceAt_key').on(t.eventId, t.userId, t.occurrenceAt),
    foreignKey({ name: 'rsvp_eventId_fkey', columns: [t.eventId], foreignColumns: [event.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rsvp_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const eventCohost = pgTable(
  'event_cohost',
  {
    eventId: text().notNull(),
    userId: text().notNull(),
    status: varchar({ length: 9 }).notNull().default('invited'),
    invitedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    respondedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'event_cohost_pkey', columns: [t.eventId, t.userId] }),
    index('event_cohost_userId_status_idx').on(t.userId, t.status),
    foreignKey({ name: 'event_cohost_eventId_fkey', columns: [t.eventId], foreignColumns: [event.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'event_cohost_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const eventOccurrenceOverride = pgTable(
  'event_occurrence_override',
  {
    id: text().notNull().$defaultFn(cuid),
    eventId: text().notNull(),
    occurrenceAt: timestamp({ precision: 3 }).notNull(),
    kind: varchar({ length: 4 }).notNull(),
    startsAt: timestamp({ precision: 3 }),
    endsAt: timestamp({ precision: 3 }),
    note: varchar({ length: 200 }),
    createdById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'event_occurrence_override_pkey', columns: [t.id] }),
    uniqueIndex('event_occurrence_override_eventId_occurrenceAt_key').on(t.eventId, t.occurrenceAt),
    foreignKey({ name: 'event_occurrence_override_eventId_fkey', columns: [t.eventId], foreignColumns: [event.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const eventUpdate = pgTable(
  'event_update',
  {
    id: text().notNull().$defaultFn(cuid),
    eventId: text().notNull(),
    occurrenceAt: timestamp({ precision: 3 }),
    authorId: text(),
    body: varchar({ length: 500 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    notifiedAt: timestamp({ precision: 3 }),
    deletedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'event_update_pkey', columns: [t.id] }),
    index('event_update_eventId_createdAt_idx').on(t.eventId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'event_update_eventId_fkey', columns: [t.eventId], foreignColumns: [event.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
