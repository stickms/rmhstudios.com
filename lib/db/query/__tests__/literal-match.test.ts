import { sql } from 'drizzle-orm';
import { PgDialect } from 'drizzle-orm/pg-core';
import { describe, expect, it } from 'vitest';
import { compare } from '../sql';

const sent = (filter: unknown) => new PgDialect().sqlToQuery(compare(sql`"handle"`, (v) => v, filter)!).params;

describe('a whole value compared without regard to case', () => {
  it('stands for itself, signs of a pattern included', () => {
    expect(sent({ equals: '%', mode: 'insensitive' })).toEqual(['\\%']);
    expect(sent({ equals: 'a_b\\c', mode: 'insensitive' })).toEqual(['a\\_b\\\\c']);
    expect(sent({ not: 'a_b', mode: 'insensitive' })).toEqual(['a\\_b']);
    expect(sent({ in: ['a_b', '%'], mode: 'insensitive' })).toEqual([['a\\_b', '\\%']]);
    expect(sent({ notIn: ['a_b'], mode: 'insensitive' })).toEqual([['a\\_b']]);
  });

  it('is sent as it is where case counts', () => {
    expect(sent({ equals: 'a_b' })).toEqual(['a_b']);
    expect(sent({ in: ['a_b'] })).toEqual([['a_b']]);
  });
});
