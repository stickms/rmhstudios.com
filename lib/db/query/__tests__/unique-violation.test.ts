import { expect, it } from 'vitest';
import { DbError, isUniqueViolation, toDbError } from '../errors';

const pg = (code: string) => Object.assign(new Error('duplicate key value violates unique constraint "x"'), { code });

it('knows a unique violation from a typed query and from a raw one', () => {
  expect(isUniqueViolation(toDbError(pg('23505'), 'user.create'))).toBe(true);
  expect(isUniqueViolation(toDbError(pg('23505'), 'raw.query'))).toBe(true);
  expect(isUniqueViolation({ code: 'P2002' })).toBe(true);
});

it('takes nothing else for one', () => {
  expect(isUniqueViolation(toDbError(pg('23503'), 'raw.query'))).toBe(false);
  expect(isUniqueViolation(new DbError('x', { code: 'P2025' }))).toBe(false);
  expect([null, undefined, 'P2002', new Error('x')].map(isUniqueViolation)).toEqual([false, false, false, false]);
});
