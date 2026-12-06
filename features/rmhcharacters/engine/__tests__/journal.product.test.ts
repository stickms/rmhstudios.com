/** The party journal's pure rules: ordering, the pin rule, cleaning and validation, and the keyset cursor. */
import { describe, expect, it } from 'vitest';
import {
  cleanBody,
  cleanTitle,
  compareEntries,
  decodeCursor,
  encodeCursor,
  entriesToUnpin,
  isSessionDay,
  JOURNAL_BODY_MAX,
  JOURNAL_TITLE_MAX,
  orderEntries,
} from '../journal';
import { createEntryBody, journalListQuery, updateEntryBody } from '../journal-schema';

const e = (id: string, sessionOn: string | null, createdAt: number, pinned = false) => ({
  id,
  sessionOn,
  createdAt,
  pinned,
});

describe('ordering', () => {
  it('reads newest session first, undated after dated, then newest written, then id', () => {
    const list = [
      e('a', null, 5),
      e('b', '2026-03-01', 1),
      e('c', '2026-04-01', 1),
      e('d', '2026-03-01', 9),
      e('f', '2026-03-01', 9),
      e('g', null, 8),
    ];
    expect(orderEntries(list).map((x) => x.id)).toEqual(['c', 'f', 'd', 'b', 'g', 'a']);
  });

  it('leads with the pinned entry whatever its date', () => {
    const list = [e('new', '2026-12-01', 9), e('old', '2025-01-01', 1, true), e('undated', null, 5)];
    expect(orderEntries(list).map((x) => x.id)).toEqual(['old', 'new', 'undated']);
  });

  it('is a total order: no two different entries compare equal, and it is antisymmetric', () => {
    const keys = [e('a', null, 1), e('b', null, 1), e('c', '2026-01-01', 1), e('d', '2026-01-01', 2)];
    for (const x of keys)
      for (const y of keys) {
        expect(Math.sign(compareEntries(x, y)) + Math.sign(compareEntries(y, x))).toBe(0);
        if (x.id !== y.id) expect(compareEntries(x, y)).not.toBe(0);
      }
  });
});

describe('the pin rule', () => {
  it('names every other pinned entry to clear, and never the target', () => {
    const list = [e('a', null, 1, true), e('b', null, 2), e('c', null, 3, true)];
    expect(entriesToUnpin(list, 'b')).toEqual(['a', 'c']);
    expect(entriesToUnpin(list, 'a')).toEqual(['c']);
    expect(entriesToUnpin([e('x', null, 1)], 'x')).toEqual([]);
  });
});

describe('session days', () => {
  it('accepts a real day and refuses an impossible or out-of-range one', () => {
    expect(isSessionDay('2026-12-06')).toBe(true);
    expect(isSessionDay('2028-02-29')).toBe(true);
    expect(isSessionDay('2027-02-29')).toBe(false);
    expect(isSessionDay('2026-13-01')).toBe(false);
    expect(isSessionDay('2026-1-1')).toBe(false);
    expect(isSessionDay('1999-12-31')).toBe(false);
    expect(isSessionDay('2101-01-01')).toBe(false);
    expect(isSessionDay('')).toBe(false);
  });
});

describe('cleaning', () => {
  it('makes a title one trimmed line', () => {
    expect(cleanTitle('  The \n heist\t\tbegins  ')).toBe('The heist begins');
    expect(cleanTitle('\u0000\u0007')).toBe('');
  });

  it('keeps paragraphs and drops control characters, and never builds markup', () => {
    expect(cleanBody('One\r\nTwo\r\n\r\n\r\n\r\nThree\u0007')).toBe('One\nTwo\n\nThree');
    expect(cleanBody('  a\tb  ')).toBe('a\tb');
    expect(cleanBody('see https://example.com <b>x</b>')).toBe('see https://example.com <b>x</b>');
  });
});

describe('the schemas', () => {
  it('accepts a good entry and cleans it', () => {
    const r = createEntryBody.safeParse({ title: '  Session 1 ', body: 'Hello\r\nthere', sessionOn: '2026-05-05' });
    expect(r.success && r.data).toMatchObject({ title: 'Session 1', body: 'Hello\nthere', sessionOn: '2026-05-05' });
  });

  it('bounds title and body by their cleaned length and refuses empty text', () => {
    const body = (n: number) => 'x'.repeat(n);
    expect(createEntryBody.safeParse({ title: body(JOURNAL_TITLE_MAX), body: body(JOURNAL_BODY_MAX) }).success).toBe(
      true,
    );
    expect(createEntryBody.safeParse({ title: body(JOURNAL_TITLE_MAX + 1), body: 'x' }).success).toBe(false);
    expect(createEntryBody.safeParse({ title: 'x', body: body(JOURNAL_BODY_MAX + 1) }).success).toBe(false);
    expect(createEntryBody.safeParse({ title: ' \n ', body: 'x' }).success).toBe(false);
    expect(createEntryBody.safeParse({ title: 'x', body: '   ' }).success).toBe(false);
    expect(createEntryBody.safeParse({ title: 'x', body: 'y', sessionOn: '2026-02-30' }).success).toBe(false);
    expect(createEntryBody.safeParse({ title: 'x', body: 'y', sessionOn: null }).success).toBe(true);
  });

  it('needs at least one field to edit, and lets null clear the day', () => {
    expect(updateEntryBody.safeParse({}).success).toBe(false);
    expect(updateEntryBody.safeParse({ sessionOn: null }).success).toBe(true);
    expect(updateEntryBody.safeParse({ pinned: true }).success).toBe(true);
    expect(updateEntryBody.safeParse({ title: '' }).success).toBe(false);
  });

  it('drops unknown fields, so an author or a moderation stamp in the body is ignored', () => {
    const r = createEntryBody.safeParse({ title: 'x', body: 'y', authorId: 'someone', moderatedAt: null });
    expect(r.success && Object.keys(r.data).sort()).toEqual(['body', 'title']);
  });

  it('accepts only a well-formed cursor', () => {
    expect(journalListQuery.safeParse({}).success).toBe(true);
    expect(journalListQuery.safeParse({ after: '2026-01-01_1800000000000_abc' }).success).toBe(true);
    expect(journalListQuery.safeParse({ after: '-_1800000000000_abc' }).success).toBe(true);
    expect(journalListQuery.safeParse({ after: 'garbage' }).success).toBe(false);
  });
});

describe('the cursor', () => {
  it('round-trips a dated and an undated position', () => {
    for (const key of [e('abc', '2026-05-05', 1_800_000_000_000), e('abc', null, 1_800_000_000_000)]) {
      const { pinned: _pinned, ...sortKey } = key;
      void _pinned;
      expect(decodeCursor(encodeCursor(sortKey))).toEqual(sortKey);
    }
  });

  it('refuses a cursor that is not one, or names a day that does not exist', () => {
    expect(decodeCursor('nope')).toBeNull();
    expect(decodeCursor('2026-02-30_1800000000000_abc')).toBeNull();
    expect(decodeCursor('2026-01-01_12_abc')).toBeNull();
  });
});
