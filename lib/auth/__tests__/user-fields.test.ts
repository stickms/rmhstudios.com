/**
 * The site's user columns are not writable from a request body (`lib/auth/user-fields.ts`). Better Auth copies any
 * additional field without `input: false` from `/sign-up/email` and `/update-user` into the row, which let anyone set
 * their own handle past every rule in `changeHandle()`: a reserved name, a name released a minute ago, another
 * member's id. These run Better Auth's own parser over the object `lib/auth.ts` passes it.
 */
import type { BetterAuthOptions } from 'better-auth';
import { parseAdditionalUserInputFromProviderProfile, parseUserInput } from 'better-auth/db';
import { describe, expect, it } from 'vitest';

import { USER_ADDITIONAL_FIELDS, refuseAdapterHandleWrite } from '@/lib/auth/user-fields';

const options = { user: { additionalFields: USER_ADDITIONAL_FIELDS } } as unknown as BetterAuthOptions;

describe('user additional fields', () => {
  it('marks every field as not writable from a request', () => {
    for (const [key, field] of Object.entries(USER_ADDITIONAL_FIELDS)) {
      expect({ key, input: field.input }).toEqual({ key, input: false });
    }
  });

  it.each([
    ['handle', 'rmhstudios'],
    ['username', 'admin'],
    ['isAdmin', true],
    ['isVerified', true],
  ])('refuses %s in an /update-user body', (key, value) => {
    expect(() => parseUserInput(options, { [key]: value }, 'update')).toThrow(/not allowed/);
  });

  it.each([
    ['handle', 'rmhstudios'],
    ['handle', 'clxv0000000000000000victim'],
    ['username', 'support'],
  ])('refuses %s=%s in a /sign-up/email body', (key, value) => {
    expect(() => parseUserInput(options, { [key]: value }, 'create')).toThrow(/not allowed/);
  });

  it('gives a new account the defaults whatever the sign-up body claims', () => {
    expect(parseUserInput(options, { isAdmin: true, isVerified: true }, 'create')).toEqual({
      isAdmin: false,
      isVerified: false,
    });
  });

  it('accepts an ordinary sign-up and name-only update', () => {
    expect(parseUserInput(options, {}, 'create')).toEqual({ isAdmin: false, isVerified: false });
    expect(parseUserInput(options, {}, 'update')).toEqual({});
  });

  it('drops a handle or username in an OAuth profile instead of failing the sign-in', () => {
    const parsed = parseAdditionalUserInputFromProviderProfile(
      options,
      { username: 'rmhstudios', handle: 'admin', isAdmin: true },
      'create',
    );
    expect(parsed).not.toHaveProperty('handle');
    expect(parsed).not.toHaveProperty('username');
    expect(parsed).toMatchObject({ isAdmin: false });
  });
});

describe('refuseAdapterHandleWrite', () => {
  it.each(['handle', 'username'])('refuses an adapter update that sets %s', (key) => {
    expect(() => refuseAdapterHandleWrite({ [key]: 'alice' })).toThrow(/not allowed/);
    expect(() => refuseAdapterHandleWrite({ name: 'Alice', [key]: null })).toThrow(/not allowed/);
  });

  it('lets every other update through', () => {
    expect(() => refuseAdapterHandleWrite({ name: 'Alice', image: null })).not.toThrow();
    expect(() => refuseAdapterHandleWrite({ emailVerified: true, handle: undefined })).not.toThrow();
  });
});
