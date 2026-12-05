import { describe, expect, it } from 'vitest';
import { PROFILE_FLAG } from './queries';
import { buildProfileQuery, isSensitiveField, parseProfileFields, stripIdentifiers } from './profile-fields';

describe('parseProfileFields', () => {
  it('accepts plain scalar field names, deduped and sorted', () => {
    expect(parseProfileFields('mcat, gpa,gpa')).toEqual(['gpa', 'mcat']);
    expect(parseProfileFields(undefined)).toEqual([]);
    expect(parseProfileFields('')).toEqual([]);
  });

  it('rejects identifying or malformed names', () => {
    for (const bad of [
      'display_name',
      'user_id',
      'avatar_url',
      'profile_image',
      'email',
      'admit_score',
      'handle',
      'Gpa',
      'a-b',
      '9x',
    ])
      expect(parseProfileFields(`gpa,${bad}`), bad).toEqual(['gpa']);
  });

  it('refuses admit_score but not a field that merely has score in its name', () => {
    expect(parseProfileFields('admit_score,mcat_score,gpa_score')).toEqual(['gpa_score', 'mcat_score']);
  });

  it('keeps at most 40 fields', () => {
    const many = Array.from(
      { length: 60 },
      (_, i) => `field${String.fromCharCode(97 + (i % 26))}${Math.floor(i / 26)}`,
    ).join(',');
    expect(parseProfileFields(many)).toHaveLength(40);
  });
});

describe('isSensitiveField', () => {
  it('flags sensitive personal categories by whole word, so language and percentage are not caught', () => {
    for (const f of [
      'race',
      'ethnicity',
      'gender',
      'sex',
      'disability_status',
      'citizenship',
      'first_gen',
      'fee_assistance',
      'income',
      'religion',
      'lgbtq',
      'urm',
    ])
      expect(isSensitiveField(f), f).toBe(true);
    for (const f of [
      'gpa',
      'mcat',
      'major',
      'language',
      'percentage',
      'research_hours',
      'state',
      'gap_years',
      'sexton',
    ])
      expect(isSensitiveField(f), f).toBe(false);
  });
});

describe('buildProfileQuery', () => {
  it('is the unchanged query for no fields', () => {
    expect(buildProfileQuery([])).toEqual(PROFILE_FLAG);
  });

  it('adds the fields after md_phd and never an identifier', () => {
    const q = buildProfileQuery(['gpa', 'mcat']);
    expect(q.operationName).toBe(PROFILE_FLAG.operationName);
    expect(q.query).toContain('md_phd\n    gpa\n    mcat\n    history');
    for (const f of ['user_id', 'display_name', 'avatar']) expect(q.query).not.toContain(f);
  });
});

describe('stripIdentifiers', () => {
  it('removes identifying keys at any depth and keeps their siblings', () => {
    const out = stripIdentifiers({
      gpa: 3.9,
      user_id: 'u1',
      display_name: 'x',
      nested: { avatar: 'a', major: 'bio', deep: { username: 'z', hours: 5 } },
    });
    expect(out).toEqual({ gpa: 3.9, nested: { major: 'bio', deep: { hours: 5 } } });
  });

  it('drops string values that look like a url, an email or a handle but keeps the rest', () => {
    const out = stripIdentifiers({
      a: 'https://x.y/z',
      b: 'mail me a@b.co',
      c: '@jane',
      d: 'research on cats',
      e: ['see www.site.org', 'ok'],
    });
    expect(out).toEqual({ d: 'research on cats', e: ['ok'] });
  });

  it('fails closed: a non-object root, an oversize or too deep value gives null', () => {
    expect(stripIdentifiers([1, 2])).toBeNull();
    expect(stripIdentifiers('x')).toBeNull();
    expect(stripIdentifiers({ big: 'x'.repeat(20_000) })).toBeNull();
    expect(stripIdentifiers({ a: { b: { c: { d: { e: 1 } } } } })).toBeNull();
  });
});
