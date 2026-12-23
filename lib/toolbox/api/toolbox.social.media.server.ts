/**
 * GET /api/toolbox/social/media?t=… — one file of a post, streamed from the platform to the media downloader. The
 * browser cannot read it from there itself: the file servers allow no other site, and TikTok's want a cookie. The token
 * is signed by this server for one file and an hour, so this is not a proxy to anywhere else.
 */
import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { readMediaToken } from '@/lib/toolbox/social/media-token.server';
import { openMedia } from '@/lib/toolbox/social/resolve.server';
import { socialMediaApi } from '@/lib/toolbox/social/social.contract';

const query = z.object({ t: z.string().min(10).max(8000) });

export const route = apiRoute('/api/toolbox/social/media', {
  GET: implement(
    socialMediaApi,
    // A TikTok photo post is up to 35 pictures, each asked for small and then in full.
    { auth: 'none', rateLimit: { limit: 120, windowMs: 60_000, prefix: 'toolbox-social-media' }, query },
    async ({ request, query: { t } }) => {
      const ref = readMediaToken(t);
      if (ref === 'bad') return Response.json({ error: 'Not found' }, { status: 404 });
      if (ref === 'expired') return Response.json({ error: 'That link has expired', reason: 'expired' }, { status: 410 });
      return openMedia(ref, request.signal);
    },
  ),
});
