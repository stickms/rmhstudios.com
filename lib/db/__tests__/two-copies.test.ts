/** The build holds two copies of the database's module, and one client: what one copy makes the other must know. */
import { expect, it, vi } from 'vitest';
import { DbNull, JsonSentinel } from '@/lib/db/json';
import { DbError } from '@/lib/db/query/errors';

it('knows the nulls and the errors of the other copy', async () => {
  vi.resetModules();
  const json = await import('@/lib/db/json');
  const errors = await import('@/lib/db/query/errors');
  expect(json.DbNull).not.toBe(DbNull);
  expect(json.DbNull).toBeInstanceOf(JsonSentinel);
  expect(new errors.DbError('x', { code: 'P2002' })).toBeInstanceOf(DbError);
  expect(new Error('x')).not.toBeInstanceOf(DbError);
  expect({ name: 'DbNull' }).not.toBeInstanceOf(JsonSentinel);
});
