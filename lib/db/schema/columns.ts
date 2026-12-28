/**
 * What the table definitions share: the client-side id defaults, and the column types Drizzle has no builder for.
 */
import { randomBytes, randomUUID } from 'node:crypto';
import { customType } from 'drizzle-orm/pg-core';

export type { JsonValue } from '../json';

/** Postgres full-text vectors. Written by the database (generated columns), read only in raw SQL. */
export const tsvector = customType<{ data: string }>({ dataType: () => 'tsvector' });

const BASE36_4 = 36 ** 4;
let counter = 0;
const pad = (value: number, length: number): string => value.toString(36).padStart(length, '0').slice(-length);
const block = (): string => pad(randomBytes(4).readUInt32BE() % BASE36_4, 4);
const fingerprint = block();

/**
 * A cuid: `c`, the time, a per-process counter, a process fingerprint and 8 random characters, 25 in all. The format
 * every existing row id has (validators check it), and close to insertion order, which keeps the primary-key indexes dense.
 */
export function cuid(): string {
  counter = (counter + 1) % BASE36_4;
  return `c${Date.now().toString(36)}${pad(counter, 4)}${fingerprint}${block()}${block()}`;
}

export const uuidv4 = (): string => randomUUID();

/** A UUID whose first 48 bits are the time in milliseconds (RFC 9562), so ids sort by creation. */
export function uuidv7(): string {
  const bytes = randomBytes(16);
  bytes.writeUIntBE(Date.now(), 0, 6);
  bytes[6] = (bytes[6]! & 0x0f) | 0x70;
  bytes[8] = (bytes[8]! & 0x3f) | 0x80;
  const hex = bytes.toString('hex');
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}
