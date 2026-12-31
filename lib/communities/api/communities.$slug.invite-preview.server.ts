import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { invitePreviewApi } from '@/lib/communities/invite-preview.contract';
import { getInvitePreview } from '@/lib/communities/invite-preview.server';

/**
 * GET /api/communities/$slug/invite-preview?code= — the invite page's data. A code that cannot be used says only
 * that, and the lookup counts against the address (`getInvitePreview`).
 */
export const route = apiRoute('/api/communities/$slug/invite-preview', {
  GET: implement(
    invitePreviewApi,
    { auth: 'optional', rateLimit: 'read', query: z.object({ code: z.string().max(64) }) },
    async ({ request, params, query, userId }) => getInvitePreview(request, params.slug, query.code, userId),
  ),
});
