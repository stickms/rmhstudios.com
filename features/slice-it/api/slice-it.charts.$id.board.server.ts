import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { CACHE_POLICY } from '@/lib/api/cache-policies';
import { refusalBody } from '@/lib/errors/codes';
import { leaderboardHiddenUserIds } from '@/lib/game/leaderboard-privacy.server';
import { getChartBoardApi } from '@features/slice-it/engine/chart-board.contract';
import { chartBoard } from '@features/slice-it/engine/chart-board.server';

/**
 * GET — the top 50 on one chart (sprint 17 03): the best run per player on the chart's current revision.
 *
 * The answer is the same for every viewer and is cached publicly, so it never reads the session: what depends on the
 * viewer is `/api/slice-it/charts/$id/board/me`. Members hidden from the boards, bans included, are left out before the
 * cut (`leaderboardHiddenUserIds()`), and each row carries its `handle` so the client can drop the ones the viewer
 * blocked. A draft or an unknown chart is a 404.
 */
export const route = apiRoute('/api/slice-it/charts/$id/board', {
  GET: implement(
    getChartBoardApi,
    { auth: 'none', rateLimit: 'read', cache: CACHE_POLICY.liveList },
    async ({ params }) => {
      const board = await chartBoard(params.id, await leaderboardHiddenUserIds());
      if (!board) return Response.json(refusalBody('NOT_FOUND'), { status: 404 });
      return Response.json(board);
    },
  ),
});
