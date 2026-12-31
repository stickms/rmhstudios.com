/**
 * `GET /api/slice-it/hub`: what the loader of `/games/slice-it` gives its page, for the Rust one. Public rows only
 * (`sliceItHub` takes no viewer), so it asks for no session.
 */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getSliceItHubApi } from '@features/slice-it/engine/slice-it.contract';
import { sliceItHub } from '@features/slice-it/engine/hub.server';

export const route = apiRoute('/api/slice-it/hub', {
  GET: implement(getSliceItHubApi, { auth: 'none', rateLimit: 'read' }, async () => {
    const hub = await sliceItHub();
    return Response.json({
      ...hub,
      // The cover's endpoint, never a storage key: the same address `toSliceSong` gives.
      topCharts: hub.topCharts.map((chart) => ({
        ...chart,
        coverUrl: chart.coverUrl ? `/api/slice-it/songs/${chart.id}/cover` : null,
      })),
    });
  }),
});
