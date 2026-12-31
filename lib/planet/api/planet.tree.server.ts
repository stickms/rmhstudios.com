import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { isLocale } from '@/lib/i18n/config';
import { parseLocaleCookie, resolveLocale } from '@/lib/i18n/resolve';
import { getGreatTreeApi } from '@/lib/planet/great/tree.contract';
import { greatTree } from '@/lib/planet/great/tree.server';

/** GET /api/planet/tree — what lies under each place on the globe that fills the window, for this reader. */
export const route = apiRoute('/api/planet/tree', {
  GET: implement(
    getGreatTreeApi,
    {
      auth: 'optional',
      rateLimit: 'read',
      query: z.object({ lang: z.string().max(12).optional() }),
    },
    async ({ request, query, user, userId, isAdmin }) => {
      const locale = isLocale(query.lang)
        ? query.lang
        : resolveLocale({
            cookie: parseLocaleCookie(request.headers.get('cookie')),
            acceptLanguage: request.headers.get('accept-language'),
          });
      const handle = (user as { handle?: string | null } | null)?.handle;
      return Response.json(await greatTree(locale, userId ? { id: userId, handle, isAdmin } : null), {
        headers: { 'Cache-Control': 'private, no-store' },
      });
    },
  ),
});
