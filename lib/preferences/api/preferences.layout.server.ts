import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { invalidateCached } from '@/lib/cached.server';
import { prisma } from '@/lib/prisma.server';
import { parseLayoutPref } from '@/lib/home-widgets';
import { layoutPrefsSchema } from '@/lib/home-widgets-schema';
import { layoutSeedKey } from '@/lib/preferences/layout-seed.server';
import { getLayoutPrefsApi } from '@/lib/preferences/preferences.contract';
import { setLayoutPrefsApi } from '@/lib/preferences/preferences.contract';
import { parseToolPins } from '@/lib/toolbox/pins';

/** A stored row as the client applies it: unknown ids dropped, pins only for tools that exist. */
function applied(row: { sidebar?: unknown; homeStack?: unknown; toolPins?: unknown } | null) {
  const pref = parseLayoutPref(row);
  return { ...pref, toolPins: parseToolPins(pref.toolPins) };
}

/**
 * GET  /api/preferences/layout — the caller's sidebar arrangement, home widget stack and pinned Toolbox tools,
 *      normalized (unknown ids dropped) so the client can apply them directly.
 * PUT  /api/preferences/layout — save them (partial upsert, §2.3).
 *
 * Cross-device source of truth for layout; the client also keeps a localStorage mirror, and the root loader sends the
 * sidebar and the pins with the page (lib/preferences/layout-seed.server.ts) so a reload draws them at once. A field
 * left out is unchanged.
 */
export const route = apiRoute('/api/preferences/layout', {
  GET: implement(getLayoutPrefsApi, {}, async ({ session }) => {
    const row = await prisma.layoutPreference.findUnique({
      where: { userId: session.user.id },
      select: { sidebar: true, homeStack: true, toolPins: true },
    });
    return Response.json(applied(row));
  }),
  PUT: implement(
    setLayoutPrefsApi,
    { rateLimit: { limit: 30, windowMs: 60_000, prefix: 'layout' }, body: layoutPrefsSchema },
    async ({ session, body }) => {
      const data = {
        ...(body.sidebar !== undefined ? { sidebar: body.sidebar } : {}),
        ...(body.homeStack !== undefined ? { homeStack: body.homeStack } : {}),
        ...(body.toolPins !== undefined ? { toolPins: parseToolPins(body.toolPins) } : {}),
      };
      const row = await prisma.layoutPreference.upsert({
        where: { userId: session.user.id },
        create: { userId: session.user.id, ...data },
        update: data,
      });
      // The next page load sends the new arrangement, not the one cached for the root loader.
      await invalidateCached(layoutSeedKey(session.user.id));
      return Response.json(applied(row));
    },
  ),
});
