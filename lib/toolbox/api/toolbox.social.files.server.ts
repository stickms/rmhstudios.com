/**
 * POST /api/toolbox/social/files — signed addresses for the files of an Instagram post that the visitor opened in their
 * own browser, for when Instagram turns this server away. Signs for Instagram's file servers and nowhere else.
 */
import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { signInstagramFiles } from '@/lib/toolbox/social/resolve.server';
import { socialFilesApi } from '@/lib/toolbox/social/social.contract';

// A carousel is up to 20 items, each a small picture and a few sizes.
const body = z.object({ urls: z.array(z.string().max(4000)).min(1).max(150) });

export const route = apiRoute('/api/toolbox/social/files', {
  POST: implement(
    socialFilesApi,
    { auth: 'none', rateLimit: { limit: 15, windowMs: 60_000, prefix: 'toolbox-social-files' }, body },
    async ({ body: { urls } }) => {
      const signed = signInstagramFiles(urls);
      return signed ? { urls: signed } : Response.json({ error: 'Those are not Instagram files' }, { status: 400 });
    },
  ),
});
