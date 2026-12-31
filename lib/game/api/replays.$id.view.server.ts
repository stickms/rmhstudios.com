import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { replayViewApi } from '@/lib/game/replay-library.contract';
import { replayGameTitle } from '@/lib/game/replay-library';
import { lightsOutInitialGrid } from '@/lib/game/replay';
import { replayForViewer, type ReplayView } from '@/lib/replays.server';
import { ogCardPath } from '@/lib/seo';

/** Building a board tries many of them; a seed's is kept (the newest few hundred). */
const boards = new Map<number, ReturnType<typeof lightsOutInitialGrid>>();

function boardOf(replay: ReplayView | null) {
  if (!replay?.versionMatch || replay.game !== 'lights-out') return null;
  const seed = Number((replay.data as { seed?: unknown }).seed);
  if (!Number.isInteger(seed) || seed < 0) return null;
  let board = boards.get(seed);
  if (!board) {
    board = lightsOutInitialGrid(seed);
    if (boards.size >= 500) boards.delete(boards.keys().next().value!);
    boards.set(seed, board);
  }
  return board;
}

/**
 * GET /api/replays/{id}/view — what the replay viewer and embed are drawn from: the same rule as the React pages'
 * loader (`replayForViewer`), so a caller who may not open the replay is told nothing of it.
 */
export const route = apiRoute('/api/replays/$id/view', {
  GET: implement(
    replayViewApi,
    {
      auth: 'optional',
      rateLimit: { limit: 120, windowMs: 60_000, prefix: 'replay-view' },
    },
    async ({ userId, params }) => {
      const { replay, mine } = await replayForViewer(params.id, userId);
      return Response.json({
        replay,
        mine,
        name: replay ? replayGameTitle(replay.game) : '',
        card: ogCardPath('replay', params.id),
        board: boardOf(replay),
      });
    },
  ),
});
