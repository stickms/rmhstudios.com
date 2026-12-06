import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { leaderboardHiddenUserIds } from '@/lib/game/leaderboard-privacy.server';
import { getMyChartBoardApi } from '@features/slice-it/engine/chart-board.contract';
import { myChartRow } from '@features/slice-it/engine/chart-board.server';

/**
 * GET — the signed-in viewer's own row and place on one chart, and the public rows they must not see (sprint 17 03).
 *
 * Per viewer, so it is its own route, declared private and never stored, and the public board stays cacheable. Signed
 * out, the answer is empty. The viewer's place is counted on the server over the board's own exclusions (members
 * hidden from the boards and blocks either way), so it agrees with the list the client shows after dropping
 * `hiddenHandles` and `hiddenUserIds` and renumbering.
 */
export const route = apiRoute('/api/slice-it/charts/$id/board/me', {
  GET: implement(
    getMyChartBoardApi,
    { auth: 'optional', rateLimit: 'read', cache: { visibility: 'private', maxAge: 0 } },
    async ({ userId, params }) => {
      if (!userId) return Response.json({ chartId: params.id, me: null, hiddenHandles: [], hiddenUserIds: [] });
      const mine = await myChartRow(params.id, userId, await leaderboardHiddenUserIds());
      if (!mine) return Response.json(refusalBody('NOT_FOUND'), { status: 404 });
      return Response.json(mine);
    },
  ),
});
