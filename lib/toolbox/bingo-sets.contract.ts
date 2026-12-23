/**
 * Contract for bingo sets saved to an account. Client-safe: types only.
 *
 * A set belongs to the member who saved it. It is private until they make it public, and then anyone with its link can
 * open it; public sets are not listed anywhere.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { BingoSetup } from '@/lib/toolbox/bingo';

export interface BingoSetRow {
  id: string;
  title: string;
  public: boolean;
}

interface SetBody {
  setup: BingoSetup;
  public: boolean;
}

/** The member's own sets, last changed first. */
export const bingoSetsApi = endpoint<{ res: { sets: BingoSetRow[] } }>()({
  method: 'GET',
  path: '/api/toolbox/bingo-sets',
});

/** Save a new set. 409 when the account holds as many as it may. */
export const createBingoSetApi = endpoint<{ body: SetBody; res: { id: string } }>()({
  method: 'POST',
  path: '/api/toolbox/bingo-sets',
});

/** Open a set: a public one, or the member's own. 404 otherwise. */
export const bingoSetApi = endpoint<{ res: SetBody & { own: boolean } }>()({
  method: 'GET',
  path: '/api/toolbox/bingo-sets/$id',
});

/** Save over the member's own set. */
export const updateBingoSetApi = endpoint<{ body: SetBody; res: { ok: true } }>()({
  method: 'PUT',
  path: '/api/toolbox/bingo-sets/$id',
});

export const deleteBingoSetApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/toolbox/bingo-sets/$id',
});
