/** Who calls the harbours API, and how it refuses. */
import type { HarbourErrorCode } from '@/lib/harbours/harbours.contract';
import { tagRefusal } from '@/lib/perf/refusals.server';
import { worldsCaller } from '@/lib/worlds/auth.server';

const REFUSALS: Record<HarbourErrorCode, { status: number; error: string }> = {
  sign_in: { status: 401, error: 'Sign in with RMH Studios first.' },
  not_found: { status: 404, error: 'That harbour belongs to another account.' },
  not_host: { status: 409, error: 'Somebody else hosts this world now.' },
  no_harbour: { status: 404, error: 'There is no harbour with that code.' },
  no_friend: { status: 409, error: 'No ships go there any more.' },
  moved_on: { status: 409, error: 'The offer has changed meanwhile.' },
  at_sea: { status: 409, error: 'The ship is still at sea.' },
  full: { status: 409, error: 'There is no room for more ships.' },
  bad_input: { status: 400, error: 'That cannot be right.' },
};

/** Thrown by the domain, answered by `answered`. */
export class HarbourRefusal extends Error {
  constructor(
    readonly code: HarbourErrorCode,
    readonly text?: string,
  ) {
    super(code);
  }
}

function refuse(code: HarbourErrorCode, text?: string): Response {
  const { status, error } = REFUSALS[code];
  return tagRefusal(Response.json({ error: text ?? error, code }, { status }), 'harbours', code);
}

/** A game with its token, scope `worlds`. */
export const harbourCaller = {
  ...worldsCaller,
  invalid: () => refuse('bad_input'),
} as const;

/** Runs a call for somebody who is signed in, and turns a refusal of the domain into its answer. */
export async function answered<T>(userId: string | null, run: (userId: string) => Promise<T>): Promise<T | Response> {
  if (!userId) return refuse('sign_in');
  try {
    return await run(userId);
  } catch (error) {
    if (error instanceof HarbourRefusal) return refuse(error.code, error.text);
    throw error;
  }
}
