/**
 * One stored Slice It replay, for the viewer (`R4`).
 *
 * Thin on purpose: it returns the payload and who set it, and nothing about the
 * song. The viewer already has to read `/api/slice-it/songs/$id` for the chart
 * and the audio — that read is cached, shared with the game itself, and is the
 * only place that knows how to resolve a stream URL — so duplicating any of it
 * here would be a second definition of what a song is.
 *
 * `versionMatch` is the field a player-facing screen must branch on. A replay
 * recorded under an older `SLICE_IT_VERSION` is not playable as itself: the
 * logic that would render it has changed, which is precisely what bumping the
 * version means. Better a "recorded on an older version" notice than a
 * confidently wrong playback.
 *
 * The replay's own visibility rule applies here as on `/api/replays/$id` (`canViewReplay`): an unlisted replay is
 * its owner's alone, and a public one is a 404 to a viewer who blocked its author or was blocked by them. The chart
 * board (sprint 17 03) and the song board link to replays through this read.
 */

import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { canViewReplay, getReplay } from '@/lib/replays.server';

export const route = apiRoute('/api/slice-it/replay/$id', {
  GET: defineHandler({ auth: 'optional', rateLimit: 'read' }, async ({ userId, params }) => {
    const id = typeof params.id === 'string' ? params.id : '';
    if (!id) return Response.json({ error: 'Not found' }, { status: 404 });

    const replay = await getReplay(id);
    if (!replay || replay.game !== 'slice-it' || !(await canViewReplay(replay, userId))) {
      return Response.json({ error: 'Not found' }, { status: 404 });
    }

    return Response.json({
      id: replay.id,
      version: replay.version,
      versionMatch: replay.versionMatch,
      durationMs: replay.durationMs,
      createdAt: replay.createdAt,
      author: replay.author,
      data: replay.data,
    });
  }),
});
