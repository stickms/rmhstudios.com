import { describe, expect, it } from 'vitest';
import { dedupeHash } from '../../../engine/dedupe';
import { admitMemberKey, admitPersonKey } from './member-key';

const SECRET = 'person-secret-0123456789abcdef';
const OTHER = 'other-secret-0123456789abcdef';
const ID = 'user-hostile-9931';

describe('admitPersonKey', () => {
  it('is stable for one member and differs between members', () => {
    expect(admitPersonKey(SECRET, ID)).toBe(admitPersonKey(SECRET, ID));
    expect(admitPersonKey(SECRET, ID)).not.toBe(admitPersonKey(SECRET, 'user-2'));
  });

  it('is a different input from the event key and the member-progress hash', () => {
    const person = admitPersonKey(SECRET, ID);
    expect(person).not.toBe(admitMemberKey(SECRET, ID, 's1', 2026, 'INTERVIEW'));
    expect(person).not.toBe(dedupeHash(SECRET, 'ADMIT', `member:${ID}`));
  });

  it('depends on the secret and never contains the id', () => {
    expect(admitPersonKey(SECRET, ID)).not.toBe(admitPersonKey(OTHER, ID));
    expect(admitPersonKey(SECRET, ID)).not.toContain(ID);
  });
});
