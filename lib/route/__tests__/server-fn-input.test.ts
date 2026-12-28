/**
 * A page's server function takes its input as JSON the caller wrote, so its validator is the only runtime check the
 * input gets before a database `where` (security audit, 2026-12). These are the checks the route params go through.
 */
import { describe, it, expect } from 'vitest';
import {
  MAX_PARAM_LENGTH,
  ServerFnInputError,
  objectInput,
  optionalStringParam,
  stringParam,
  stringParams,
} from '@/lib/route/server-fn-input';

const OPERATORS: unknown[] = [{ not: '' }, { in: ['a', 'b'] }, { gte: 'a', lt: 'z' }, { startsWith: 'a' }];
const NOT_STRINGS: unknown[] = [...OPERATORS, ['a'], 1, true, null, undefined, { not: '', length: 20 }];

describe('stringParam', () => {
  it('passes a string through', () => {
    expect(stringParam('clx0abc123')).toBe('clx0abc123');
    expect(stringParam('')).toBe('');
    expect(stringParam('x'.repeat(MAX_PARAM_LENGTH))).toHaveLength(MAX_PARAM_LENGTH);
  });

  it.each(NOT_STRINGS.map((v) => [JSON.stringify(v) ?? String(v), v]))('refuses %s', (_label, value) => {
    expect(() => stringParam(value as string)).toThrow(ServerFnInputError);
  });

  it('refuses a string past the length cap', () => {
    expect(() => stringParam('x'.repeat(MAX_PARAM_LENGTH + 1))).toThrow(ServerFnInputError);
  });

  it('echoes nothing the caller sent', () => {
    expect(() => stringParam({ secret: 'payload' } as unknown as string)).toThrow('Invalid server function input');
  });
});

describe('optionalStringParam', () => {
  it('keeps undefined and strings, refuses the rest', () => {
    expect(optionalStringParam(undefined)).toBeUndefined();
    expect(optionalStringParam('q')).toBe('q');
    for (const v of OPERATORS) expect(() => optionalStringParam(v as string)).toThrow(ServerFnInputError);
  });
});

describe('objectInput', () => {
  it('accepts a plain object and refuses anything else', () => {
    expect(objectInput({ a: 1 })).toEqual({ a: 1 });
    for (const v of [null, undefined, 'x', 1, ['a']]) expect(() => objectInput(v)).toThrow(ServerFnInputError);
  });
});

describe('stringParams', () => {
  const validate = stringParams('slug', 'code');

  it('returns exactly the named string fields', () => {
    const extra = { slug: 's', code: 'c', admin: true } as unknown as { slug: string; code: string };
    expect(validate(extra)).toEqual({ slug: 's', code: 'c' });
  });

  it.each(NOT_STRINGS.map((v) => [JSON.stringify(v) ?? String(v), v]))('refuses a field of %s', (_label, value) => {
    expect(() => validate({ slug: 's', code: value } as { slug: string; code: string })).toThrow(ServerFnInputError);
    expect(() => validate({ slug: value, code: 'c' } as { slug: string; code: string })).toThrow(ServerFnInputError);
  });

  it('refuses a missing field and input that is not an object', () => {
    expect(() => validate({ slug: 's' } as { slug: string; code: string })).toThrow(ServerFnInputError);
    for (const v of [null, 'x', ['s', 'c']]) {
      expect(() => validate(v as unknown as { slug: string; code: string })).toThrow(ServerFnInputError);
    }
  });
});
