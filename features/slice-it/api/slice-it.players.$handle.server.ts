/**
 * `GET /api/slice-it/players/$handle`: what the loader of `/slice-it/player/$handle` gives its page, for the Rust one.
 * The same function with the same viewer, and no sign-in needed, as there.
 */
import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getSlicePlayerApi } from '@features/slice-it/engine/slice-it.contract';
import { playerProfile } from '@features/slice-it/engine/player.server';
import { MAX_PARAM_LENGTH } from '@/lib/route/server-fn-input';

const ParamsZ = z.object({ handle: z.string().min(1).max(MAX_PARAM_LENGTH) });

export const route = apiRoute('/api/slice-it/players/$handle', {
  GET: implement(
    getSlicePlayerApi,
    { auth: 'optional', rateLimit: 'read', microCache: false },
    async ({ userId, params }) => {
      const parsed = ParamsZ.safeParse(params);
      const profile = parsed.success ? await playerProfile(parsed.data.handle, userId) : null;
      if (!profile) return Response.json({ error: 'Unknown player.' }, { status: 404 });
      return Response.json(profile, {
        headers: { 'Cache-Control': 'private, no-store' },
      });
    },
  ),
});
