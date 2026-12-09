/**
 * What Better Auth's own endpoints may write to the `user` row (`lib/auth.ts`).
 *
 * 1. **Custom fields.** `handle` and `username` are `input: false`, so `/sign-up/email` and `/update-user` refuse
 *    them (FIELD_NOT_ALLOWED). A handle changes only through `changeHandle` (`lib/handles/history.server.ts`), which
 *    owns the format, the reserved names, the cooldown, the reclaim block and the history row. `isAdmin` and
 *    `isVerified` were already closed.
 * 2. **`/update-user` and `/sign-up/email` bodies** (`assertAuthUserInput`, from `hooks.before`). `/update-user`
 *    accepts only `name` and `image`; on both, the name keeps to the profile form's limit and the image is either
 *    nothing or one of the site's own `/images/...` paths, never a foreign URL or a `data:` blob that would ride in
 *    every session cookie and user-display payload. The site sends nothing else: the profile dialog syncs `{ name }`,
 *    the login page signs up with the default avatar path.
 * 3. **A sign-in never changes the email** (`keepEmailOnSignIn`, from `databaseHooks.user.update.before`). The
 *    providers keep `overrideUserInfoOnSignIn` for the name and avatar, but Better Auth would also copy the
 *    provider's email onto the account. With `allowDifferentEmails`, that let a provider connected from Settings
 *    move the account to its own inbox without the change-email approval, and a Steam sign-in replace a real
 *    address with the `.placeholder.invalid` one. The separate "the provider confirmed this same address" update
 *    carries no `email`, so it still marks the address verified.
 */
import { z } from 'zod';
import { APIError } from 'better-auth/api';

/** The display-name limit, the same as the profile form (`lib/profile-schema.ts`). */
export const AUTH_NAME_MAX = 50;

/** `user.additionalFields` for `betterAuth()`: defined once, in lib/auth/user-fields.ts. */
export { USER_ADDITIONAL_FIELDS } from '@/lib/auth/user-fields';

/** A site path under `/images/` (the default avatar), with no way out of it. */
const siteImage = z
  .string()
  .max(512)
  .regex(/^\/images\/[A-Za-z0-9._/-]+$/)
  .refine((path) => !path.includes('..') && !path.includes('//'));

const name = z
  .string()
  .refine((value) => value.trim().length <= AUTH_NAME_MAX, `Display name must be at most ${AUTH_NAME_MAX} characters`);

const updateUserBody = z
  .object({
    name: name.refine((value) => value.trim().length > 0, 'Display name cannot be empty').optional(),
    image: siteImage.nullable().optional(),
  })
  .strict();

const signUpProfile = z.object({
  name: name.optional(),
  image: siteImage.nullable().optional(),
});

function refuse(error: z.ZodError): never {
  const issue = error.issues[0];
  if (issue?.code === 'unrecognized_keys') {
    throw new APIError('BAD_REQUEST', { code: 'FIELD_NOT_ALLOWED', message: 'Only your name can be changed here.' });
  }
  if (issue?.path[0] === 'image') {
    throw new APIError('BAD_REQUEST', { code: 'INVALID_IMAGE', message: 'Choose a profile picture from your profile.' });
  }
  throw new APIError('BAD_REQUEST', { code: 'INVALID_NAME', message: issue?.message ?? 'Enter a valid display name.' });
}

/** `hooks.before`: refuse an `/update-user` or `/sign-up/email` body that writes more than the site allows. */
export function assertAuthUserInput(path: string | undefined, body: unknown): void {
  if (path === '/update-user') {
    const parsed = updateUserBody.safeParse(body ?? {});
    if (!parsed.success) refuse(parsed.error);
    return;
  }
  if (path === '/sign-up/email') {
    const parsed = signUpProfile.safeParse(body ?? {});
    if (!parsed.success) refuse(parsed.error);
  }
}

/** Endpoints that sign someone in with a provider, and so may carry the provider's profile onto the user. */
export function isProviderSignIn(path: string | undefined): boolean {
  if (!path) return false;
  return (
    path.startsWith('/callback/') ||
    path.startsWith('/oauth2/callback/') ||
    path === '/steam/callback' ||
    path === '/sign-in/social' ||
    path === '/one-tap/callback'
  );
}

/**
 * `databaseHooks.user.update.before`. On a provider sign-in, drop `email` and `emailVerified` from the update.
 * Better Auth merges the returned `data` over the update and its adapter skips `undefined` fields, so setting them
 * to `undefined` is what removes them (returning the update without them would leave the originals in place).
 */
export function keepEmailOnSignIn(
  data: Record<string, unknown>,
  path: string | undefined,
): { data: { email: undefined; emailVerified: undefined } } | undefined {
  if (!('email' in data) || !isProviderSignIn(path)) return undefined;
  return { data: { email: undefined, emailVerified: undefined } };
}
