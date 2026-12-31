/**
 * `/api/speedrun/page` — everything the speedrun tab of /compete shows, in one read, so the page is whole when it is
 * drawn. Without `game` and `slug` it is the first open board. The runs and replays are the caller's own and nobody
 * else's; a visitor gets none.
 */

import { apiRoute } from '@/lib/api/route.server';
import { z } from 'zod';
import { implement } from '@/lib/api/implement.server';
import { getSpeedrunPageApi } from '@/lib/speedrun/speedrun.contract';
import {
  getBoard,
  getRunsForUser,
  listCategories,
  listSubmittableReplays,
  SpeedrunError,
} from '@/lib/speedrun/speedrun.server';
import { ALL_VERSIONS } from '@/lib/speedrun/types';

const querySchema = z.object({
  game: z.string().max(32).optional(),
  slug: z.string().max(32).optional(),
  version: z.string().min(1).max(16).default(ALL_VERSIONS),
});

export const route = apiRoute('/api/speedrun/page', {
  GET: implement(
    getSpeedrunPageApi,
    { auth: 'optional', rateLimit: 'read', query: querySchema },
    async ({ userId, query }) => {
      const categories = await listCategories();
      const games = [...new Set(categories.map((c) => c.game))].sort();
      const game = games.find((id) => id === query.game) ?? games[0] ?? null;
      const forGame = categories.filter((c) => c.game === game);
      const slug = (forGame.find((c) => c.slug === query.slug) ?? forGame[0])?.slug ?? null;
      const version = forGame.some((c) => c.slug === slug && c.version === query.version)
        ? query.version
        : ALL_VERSIONS;
      const board = async () => {
        if (!game || !slug) return null;
        try {
          return await getBoard({ game, slug, version, limit: 50 });
        } catch (error) {
          if (error instanceof SpeedrunError && error.code === 'CATEGORY_NOT_FOUND') return null;
          throw error;
        }
      };
      const [shown, runs, replays] = await Promise.all([
        board(),
        userId ? getRunsForUser(userId) : [],
        userId && game ? listSubmittableReplays(userId, game, 20) : [],
      ]);
      return Response.json(
        { categories, game, slug, version, board: shown, runs, replays },
        { headers: { 'Cache-Control': 'private, no-store' } },
      );
    },
  ),
});
