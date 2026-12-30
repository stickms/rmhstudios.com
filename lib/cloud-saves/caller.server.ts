/** Who calls the cloud-save API, and how it refuses. */
import type { CloudSave, CloudSaveErrorCode } from '@/lib/cloud-saves/cloud-saves.contract';
import { MAX_CLOUD_SAVES } from '@/lib/cloud-saves/schema';
import { worldsCaller } from '@/lib/worlds/auth.server';

const REFUSALS: Record<CloudSaveErrorCode, { status: number; error: string }> = {
  sign_in: { status: 401, error: 'Sign in with RMH Studios first.' },
  not_found: { status: 404, error: 'That save is not on your account.' },
  conflict: { status: 409, error: 'This world was played on another computer meanwhile.' },
  newer_save: { status: 409, error: 'This world was last played in a newer version. Update the game.' },
  full: { status: 409, error: `Your account keeps ${MAX_CLOUD_SAVES} worlds, and all places are taken.` },
  damaged: { status: 422, error: 'The save was damaged on its way.' },
  bad_input: { status: 400, error: 'That cannot be right.' },
};

/** Thrown by the domain, answered by `answered`. `save`: what is on the account instead. */
export class CloudSaveRefusal extends Error {
  constructor(
    readonly code: CloudSaveErrorCode,
    readonly save?: CloudSave,
  ) {
    super(code);
  }
}

function refuse(code: CloudSaveErrorCode, save?: CloudSave): Response {
  const { status, error } = REFUSALS[code];
  return Response.json({ error, code, ...(save ? { save } : {}) }, { status });
}

/** A game with its token, scope `worlds`, or a page of the site with its session. */
export const cloudSaveCaller = { ...worldsCaller, invalid: () => refuse('bad_input') } as const;

/** Runs a call for somebody who is signed in, and turns a refusal of the domain into its answer. */
export async function answered<T>(userId: string | null, run: (userId: string) => Promise<T>): Promise<T | Response> {
  if (!userId) return refuse('sign_in');
  try {
    return await run(userId);
  } catch (error) {
    if (error instanceof CloudSaveRefusal) return refuse(error.code, error.save);
    throw error;
  }
}
