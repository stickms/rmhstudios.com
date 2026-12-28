/**
 * The site's own columns on Better Auth's `user` table, and who may write them.
 *
 * Better Auth copies every additional field whose `input` is not `false` straight from the request body of
 * `/sign-up/email` and `/update-user` into the row. None of these may be set that way:
 *
 * - `handle` and `username` change only through `changeHandle()` (lib/handles/history.server.ts), which applies the
 *   format and reserved-word rules, the cooldown and the reclaim block, writes the history row, and writes with the database,
 *   not Better Auth's adapter. A handle set from the body would skip all of that, could take a reserved or a just-released
 *   name, or could equal another member's id, which every profile lookup tries as a handle first.
 * - `isAdmin` and `isVerified` are the site's to grant, and `bannedUntil` is set only by moderation.
 *
 * With `input: false`, Better Auth answers 400 FIELD_NOT_ALLOWED to a body that sets one, and skips the field in an
 * OAuth provider's profile. `lib/auth/__tests__/user-fields.test.ts` runs Better Auth's own parser over this object.
 */
import { APIError } from 'better-auth/api';

export const USER_ADDITIONAL_FIELDS = {
  username: {
    type: 'string',
    required: false,
    input: false,
  },
  handle: {
    type: 'string',
    required: false,
    input: false,
  },
  isAdmin: {
    type: 'boolean',
    required: false,
    defaultValue: false,
    input: false,
  },
  isVerified: {
    type: 'boolean',
    required: false,
    defaultValue: false,
    input: false,
  },
  // Read-only here: set by the admin ban route and the strike auto-ban. Declared so the session carries it and
  // `defineHandler` can refuse a banned account's writes without another query. A ban does not stop signing in
  // again: the account standing page and the strike appeal stay reachable.
  bannedUntil: {
    type: 'date',
    required: false,
    input: false,
  },
} as const;

/** Columns Better Auth's adapter has no reason to write: the handle paths write them with the database. */
const HANDLE_COLUMNS = ['handle', 'username'] as const;

/**
 * `databaseHooks.user.update.before`: refuses any write through Better Auth's adapter that sets a handle or username.
 * A second wall behind `input: false`, for an endpoint or plugin that passes body fields to the adapter some other way.
 */
export function refuseAdapterHandleWrite(data: Record<string, unknown>): void {
  for (const column of HANDLE_COLUMNS) {
    if (Object.hasOwn(data, column) && data[column] !== undefined) {
      throw new APIError('BAD_REQUEST', { message: `${column} is not allowed to be set` });
    }
  }
}
