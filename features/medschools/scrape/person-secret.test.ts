import { describe, expect, it } from 'vitest';
import { personSecretOf } from './person-secret';

const DEDUPE = 'dedupe-secret-0123456789abcdef';
const OWN = 'own-person-secret-0123456789ab';

describe('personSecretOf', () => {
  it('uses an explicit person secret of 16 or more characters', () => {
    expect(personSecretOf({ MEDSCHOOLS_PERSON_SECRET: OWN, MEDSCHOOLS_DEDUPE_SECRET: DEDUPE })).toBe(OWN);
  });

  it('otherwise derives one from the dedupe secret: stable, long enough, and a different value', () => {
    const a = personSecretOf({ MEDSCHOOLS_DEDUPE_SECRET: DEDUPE });
    expect(a).toBeDefined();
    expect(a!.length).toBeGreaterThanOrEqual(16);
    expect(a).not.toBe(DEDUPE);
    expect(personSecretOf({ MEDSCHOOLS_DEDUPE_SECRET: DEDUPE })).toBe(a);
  });

  it('a short explicit secret is ignored in favour of the derived one', () => {
    expect(personSecretOf({ MEDSCHOOLS_PERSON_SECRET: 'short', MEDSCHOOLS_DEDUPE_SECRET: DEDUPE })).toBe(
      personSecretOf({ MEDSCHOOLS_DEDUPE_SECRET: DEDUPE }),
    );
  });

  it('depends on the dedupe secret', () => {
    expect(personSecretOf({ MEDSCHOOLS_DEDUPE_SECRET: DEDUPE })).not.toBe(
      personSecretOf({ MEDSCHOOLS_DEDUPE_SECRET: 'another-dedupe-secret-0123456789' }),
    );
  });

  it('is undefined with neither secret, so nothing is written', () => {
    expect(personSecretOf({})).toBeUndefined();
    expect(personSecretOf({ MEDSCHOOLS_DEDUPE_SECRET: 'short' })).toBeUndefined();
  });
});
