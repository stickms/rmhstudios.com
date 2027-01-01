/** Who calls the worlds API: a game with its token, or a page of the site with its session. And how it refuses. */
import { userOfToken } from '@/lib/auth/oauth-token.server';
import { tagRefusal } from '@/lib/perf/refusals.server';
import type { WorldErrorCode } from '@/lib/worlds/worlds.contract';

const REFUSALS: Record<WorldErrorCode, { status: number; error: string }> = {
  sign_in: { status: 401, error: 'Sign in with RMH Studios first.' },
  not_found: { status: 404, error: 'There is no such world.' },
  password_needed: { status: 403, error: 'This world has a password.' },
  wrong_password: { status: 403, error: 'That is not the password.' },
  full: { status: 409, error: 'This world is full.' },
  banned: { status: 403, error: 'The owner of this world has shut you out.' },
  other_build: { status: 409, error: 'This world runs in another version of the game.' },
  newer_save: { status: 409, error: 'This world was last played in a newer version. Update the game.' },
  not_host: { status: 409, error: 'Somebody else hosts this world now.' },
  too_many: { status: 429, error: 'Too many tries. Wait a little.' },
  bad_input: { status: 400, error: 'That cannot be right.' },
};

/** Thrown by the domain, answered by `answered`. */
export class WorldRefusal extends Error {
  constructor(
    readonly code: WorldErrorCode,
    readonly text?: string,
  ) {
    super(code);
  }
}

export function refuse(code: WorldErrorCode, text?: string): Response {
  const { status, error } = REFUSALS[code];
  return tagRefusal(Response.json({ error: text ?? error, code }, { status }), 'worlds', code);
}

/** Options every endpoint shares. The token counts only here, and only with the scope `worlds`. */
export const worldsCaller = {
  auth: 'optional',
  alternateAuth: async (request: Request) => {
    const userId = await userOfToken(request, 'worlds');
    return userId ? { userId, rateScope: userId } : null;
  },
  invalid: () => refuse('bad_input'),
} as const;

/** Runs a call for somebody who is signed in, and turns a refusal of the domain into its answer. */
export async function answered<T>(userId: string | null, run: (userId: string) => Promise<T>): Promise<T | Response> {
  if (!userId) return refuse('sign_in');
  try {
    return await run(userId);
  } catch (error) {
    if (error instanceof WorldRefusal) return refuse(error.code, error.text);
    throw error;
  }
}
