import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { sendGamePlay } from '@/lib/game-reports/game-reports.contract';
import { tooMany } from '@/lib/game-reports/limit.server';
import { recordGamePlay } from '@/lib/game-reports/play.server';
import { gamePlayBody, MAX_REPORT_BYTES } from '@/lib/game-reports/schema';

/** POST /api/game/play — anonymous statistics of one session of Industrial Messiah (docs/game-reports.md). */
export const route = apiRoute('/api/game/play', {
  POST: implement(
    sendGamePlay,
    { auth: 'none', maxBodyBytes: MAX_REPORT_BYTES, body: gamePlayBody },
    async ({ request, body }) => {
      const limited = tooMany(request, 'game-play', 30);
      if (limited) return limited;
      await recordGamePlay(body);
      return new Response(null, { status: 204 });
    },
  ),
});
