/**
 * POST /api/toolbox/social — what a public X, Instagram or TikTok post holds, for the media downloader. Open to
 * visitors, like the tools; limited per address because each new link is a request to the platform.
 */
import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { parseSocialLink } from '@/lib/toolbox/social/links';
import { SocialError, type SocialFailure } from '@/lib/toolbox/social/post';
import { UPSTREAM_REFUSED, resolvePost } from '@/lib/toolbox/social/resolve.server';
import { socialPostApi } from '@/lib/toolbox/social/social.contract';

const body = z.object({ url: z.string().trim().min(8).max(600) });

const FAILURES: Record<SocialFailure, { status: number; error: string }> = {
  'not-found': { status: 404, error: 'That post does not exist, or is not public' },
  private: { status: 403, error: 'That post is private' },
  'no-media': { status: 422, error: 'That post has no pictures or video' },
  refused: { status: UPSTREAM_REFUSED, error: 'The platform did not answer' },
  unsupported: { status: 400, error: 'That is not a link to a post' },
};

function failure(reason: SocialFailure): Response {
  const { status, error } = FAILURES[reason];
  return Response.json({ error, reason }, { status });
}

export const route = apiRoute('/api/toolbox/social', {
  POST: implement(
    socialPostApi,
    { auth: 'none', rateLimit: { limit: 15, windowMs: 60_000, prefix: 'toolbox-social' }, body },
    async ({ body: { url } }) => {
      const link = parseSocialLink(url);
      if (!link) return failure('unsupported');
      try {
        return await resolvePost(link);
      } catch (err) {
        if (err instanceof SocialError) return failure(err.reason);
        throw err;
      }
    },
  ),
});
