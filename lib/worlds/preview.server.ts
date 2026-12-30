/** What the invite page shows of a world before anybody has signed in. */
import { withRateLimitAsync } from '@/lib/rate-limit.server';
import { WorldRefusal } from '@/lib/worlds/auth.server';
import { worldByCode } from '@/lib/worlds/worlds.server';
import type { World } from '@/lib/worlds/worlds.contract';

/** Counts lookups of codes, here and at `/api/worlds/code/$code`, in one place. */
export const CODE_LOOKUPS = { policy: 'read', prefix: 'world-code', limit: 20 } as const;

export interface WorldPreview {
  world: World | null;
  why?: 'not_found' | 'too_many';
}

export async function previewWorldForRequest(
  request: Request,
  code: string,
  userId: string | null,
): Promise<WorldPreview> {
  const { policy, ...limit } = CODE_LOOKUPS;
  if (await withRateLimitAsync(request, policy, limit)) return { world: null, why: 'too_many' };
  try {
    return { world: await worldByCode(userId, code) };
  } catch (error) {
    if (error instanceof WorldRefusal) return { world: null, why: 'not_found' };
    throw error;
  }
}
