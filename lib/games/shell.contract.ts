/** Contract for what the games frame says about the viewer. Client-safe: types only. */
import { endpoint } from '@/lib/contract/endpoint';

/** Trade offers waiting for the caller; 0 signed out. */
export const getGamesShellApi = endpoint<{
  res: { pendingTrades: number };
}>()({
  method: 'GET',
  path: '/api/games/shell',
});
