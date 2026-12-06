/** Contract for the member game night's lobby code (client-safe; types only). */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { lobbyBody } from '@/lib/events/game-night-schema';

/** The host or an accepted co-host posts (or clears, with `code: null`) the lobby code of the game that is on. */
export const patchLobbyApi = endpoint<{
  body: z.infer<typeof lobbyBody>;
  res: { gameId: string; code: string | null };
}>()({ method: 'PATCH', path: '/api/events/$id/lobby' });
