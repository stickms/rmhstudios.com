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

export const rideClassEnum = pgEnum('RideClass', [
  'RMH_X',
  'RMH_XL',
  'RMH_COMFORT',
  'RMH_GREEN',
  'RMH_BLACK',
  'RMH_BIKE',
  'RMH_HELI',
]);

export type RideClass = (typeof rideClassEnum.enumValues)[number];

export const driverApplicationStatusEnum = pgEnum('DriverApplicationStatus', ['PENDING', 'APPROVED', 'REJECTED']);

export type DriverApplicationStatus = (typeof driverApplicationStatusEnum.enumValues)[number];

export const rideStatusEnum = pgEnum('RideStatus', [
  'SCHEDULED',
  'REQUESTED',
  'ACCEPTED',
  'IN_PROGRESS',
  'COMPLETED',
  'CANCELLED',
]);

export type RideStatus = (typeof rideStatusEnum.enumValues)[number];

export const rideshareDriver = pgTable(
  'rideshare_driver',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    status: driverApplicationStatusEnum().notNull().default('PENDING'),
    vehicleMake: varchar({ length: 60 }).notNull(),
    vehicleModel: varchar({ length: 60 }).notNull(),
    vehicleYear: integer().notNull(),
    vehicleColor: varchar({ length: 30 }).notNull(),
    licensePlate: varchar({ length: 16 }).notNull(),
    vehicleClass: rideClassEnum().notNull().default('RMH_X'),
    seats: integer().notNull().default(4),
    isOnline: boolean().notNull().default(false),
    lastLat: doublePrecision(),
    lastLng: doublePrecision(),
    locationUpdatedAt: timestamp({ precision: 3 }),
    ratingCount: integer().notNull().default(0),
    ratingTotal: integer().notNull().default(0),
    licenseNumber: varchar({ length: 40 }),
    reviewedById: text(),
    reviewedAt: timestamp({ precision: 3 }),
    rejectionReason: varchar({ length: 500 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rideshare_driver_pkey', columns: [t.id] }),
    uniqueIndex('rideshare_driver_userId_key').on(t.userId),
    index('rideshare_driver_status_idx').on(t.status),
    foreignKey({ name: 'rideshare_driver_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rideshare_driver_reviewedById_fkey', columns: [t.reviewedById], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const ride = pgTable(
  'ride',
  {
    id: text().notNull().$defaultFn(cuid),
    riderId: text().notNull(),
    driverId: text(),
    rideClass: rideClassEnum().notNull().default('RMH_X'),
    status: rideStatusEnum().notNull().default('REQUESTED'),
    pickupLabel: varchar({ length: 300 }).notNull(),
    pickupLat: doublePrecision().notNull(),
    pickupLng: doublePrecision().notNull(),
    dropoffLabel: varchar({ length: 300 }).notNull(),
    dropoffLat: doublePrecision().notNull(),
    dropoffLng: doublePrecision().notNull(),
    distanceMeters: integer(),
    durationSeconds: integer(),
    estimatedFareCents: integer().notNull().default(0),
    tipCents: integer().notNull().default(0),
    scheduledFor: timestamp({ precision: 3 }),
    notes: varchar({ length: 500 }),
    ratingByRider: integer(),
    ratingByDriver: integer(),
    requestedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    acceptedAt: timestamp({ precision: 3 }),
    completedAt: timestamp({ precision: 3 }),
    cancelledAt: timestamp({ precision: 3 }),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ride_pkey', columns: [t.id] }),
    index('ride_status_rideClass_requestedAt_idx').on(t.status, t.rideClass, t.requestedAt),
    index('ride_riderId_idx').on(t.riderId),
    index('ride_driverId_idx').on(t.driverId),
    foreignKey({ name: 'ride_riderId_fkey', columns: [t.riderId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ride_driverId_fkey', columns: [t.driverId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const rideMessage = pgTable(
  'ride_message',
  {
    id: text().notNull().$defaultFn(cuid),
    rideId: text().notNull(),
    senderId: text().notNull(),
    content: varchar({ length: 500 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ride_message_pkey', columns: [t.id] }),
    index('ride_message_rideId_createdAt_idx').on(t.rideId, t.createdAt),
    index('ride_message_senderId_idx').on(t.senderId),
    foreignKey({ name: 'ride_message_rideId_fkey', columns: [t.rideId], foreignColumns: [ride.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ride_message_senderId_fkey', columns: [t.senderId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rideSavedPlace = pgTable(
  'ride_saved_place',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    label: varchar({ length: 40 }).notNull(),
    address: varchar({ length: 300 }).notNull(),
    lat: doublePrecision().notNull(),
    lng: doublePrecision().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ride_saved_place_pkey', columns: [t.id] }),
    index('ride_saved_place_userId_idx').on(t.userId),
    foreignKey({ name: 'ride_saved_place_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
