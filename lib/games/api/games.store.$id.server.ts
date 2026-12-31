import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getCuratedBuild } from '@/lib/builds/curated';
import { getStoreTitleApi } from '@/lib/games/store.contract';
import { getStoreTitlePage } from '@/lib/games/store-page.server';

/** GET /api/games/store/:id — one title's Store page (app/routes/games/store_.$gameId.tsx), for the Rust page. */
export const route = apiRoute('/api/games/store/$id', {
  GET: implement(getStoreTitleApi, { auth: 'optional', rateLimit: 'read' }, async ({ userId, params }) => {
    // As the library's title page: a downloaded game is left to React, which has its download buttons.
    const found = getCuratedBuild(params.id)?.downloads ? null : await getStoreTitlePage(params.id, userId);
    if (!found) return Response.json({ error: 'Not found' }, { status: 404 });
    const { meta, scripts } = found.head;
    const title = meta.find((m) => 'title' in m) as { title: string } | undefined;
    const description = meta.find((m) => 'name' in m && m.name === 'description') as { content: string } | undefined;
    return Response.json(
      {
        page: found.page,
        head: {
          title: title?.title ?? '',
          description: description?.content ?? '',
          jsonLd: scripts[0]?.children ?? '',
        },
      },
      { headers: { 'Cache-Control': 'private, no-store' } },
    );
  }),
});
