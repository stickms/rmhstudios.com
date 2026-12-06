import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { lobbyBody } from '@/lib/events/game-night-schema';
import { patchLobbyApi } from '@/lib/events/game-night-lobby.contract';
import { postLobbyCode } from '@/lib/events/game-night-lobby.server';
import { refusalBody } from '@/lib/errors/codes';
import { restrictionResponse } from '@/lib/moderation/restrictions.server';

/**
 * PATCH /api/events/$id/lobby — the host or an accepted co-host posts (or clears, with `code: null`) the lobby code of
 * the game that is on. A code can be posted only during that game's slot; it stops showing when the night ends.
 */
export const route = apiRoute('/api/events/$id/lobby', {
  PATCH: implement(patchLobbyApi, { rateLimit: 'write', body: lobbyBody }, async ({ params, userId, body }) => {
    const restricted = await restrictionResponse(userId, 'comment');
    if (restricted) return restricted;
    const result = await postLobbyCode({ eventId: params.id, actorId: userId, gameId: body.gameId, code: body.code });
    return result.ok ? result.value : Response.json(refusalBody(result.code), { status: result.status });
  }),
});
