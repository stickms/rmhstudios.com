/**
 * Contract for bingo sets saved to an account. Client-safe: types only.
 *
 * A set belongs to the member who made it. They may invite people to edit it or to view it, and choose who else can open
 * it (`BingoVisibility`, private to begin with). Whoever may not open a set gets the answer a missing one gives.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { BingoFace, BingoSetup } from '@/lib/toolbox/bingo';
import type { ResolvedUser } from '@/lib/user-display';

export const BINGO_VISIBILITIES = ['PRIVATE', 'INVITED', 'UNLISTED', 'PUBLIC'] as const;
export type BingoVisibility = (typeof BINGO_VISIBILITIES)[number];
export type BingoRole = 'owner' | 'editor' | 'viewer';

/** People one set may be shared with. */
export const BINGO_PEOPLE_MAX = 30;

export interface BingoSetRow {
  id: string;
  title: string;
  visibility: BingoVisibility;
  role: BingoRole;
  updatedAt: string;
  /** Its first card, to draw it by. */
  face: BingoFace;
  /** Null for the member's own. */
  owner: ResolvedUser | null;
}

export interface BingoSetView {
  setup: BingoSetup;
  visibility: BingoVisibility;
  role: BingoRole;
  /** Names what a save was made from. */
  version: string;
  /** Changes with anything here, for `since`. */
  tag: string;
  /** Null for a set opened by its link alone, and for one kept on this device. */
  owner: ResolvedUser | null;
  /** The visitor was invited, and can leave. */
  member: boolean;
  /** Someone else may be changing it. */
  shared: boolean;
  /** Removed after a report. */
  hidden: boolean;
}

export interface BingoPerson {
  user: ResolvedUser;
  editor: boolean;
}

/** The member's own sets and those shared with them, last changed first. */
export const bingoSetsApi = endpoint<{ res: { sets: BingoSetRow[] } }>()({
  method: 'GET',
  path: '/api/toolbox/bingo-sets',
});

/** A new set, private. 409 when the account holds as many as it may. */
export const createBingoSetApi = endpoint<{ body: { setup: BingoSetup }; res: { id: string } }>()({
  method: 'POST',
  path: '/api/toolbox/bingo-sets',
});

/** Public sets, last changed first. */
export const publicBingoSetsApi = endpoint<{
  query: { cursor?: string };
  res: { sets: BingoSetRow[]; next: string | null };
}>()({ method: 'GET', path: '/api/toolbox/bingo-sets/public' });

/** Open a set. With `since`, a `tag`, `set` is null when nothing has changed. 404 when it is not the visitor's to open. */
export const bingoSetApi = endpoint<{ query: { since?: string }; res: { set: BingoSetView | null } }>()({
  method: 'GET',
  path: '/api/toolbox/bingo-sets/$id',
});

/** Save as its owner or an editor. 409 when the set has changed since `base`: read it, merge, and save again. */
export const updateBingoSetApi = endpoint<{ body: { setup: BingoSetup; base: string }; res: { version: string } }>()({
  method: 'PUT',
  path: '/api/toolbox/bingo-sets/$id',
});

export const setBingoVisibilityApi = endpoint<{
  body: { visibility: BingoVisibility };
  res: { version: string };
}>()({ method: 'PATCH', path: '/api/toolbox/bingo-sets/$id' });

export const deleteBingoSetApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/toolbox/bingo-sets/$id',
});

/** Who a set is shared with. For its owner and its editors. */
export const bingoPeopleApi = endpoint<{ res: { people: BingoPerson[] } }>()({
  method: 'GET',
  path: '/api/toolbox/bingo-sets/$id/people',
});

/** Invite someone, or change what they may do. For the owner. 403 when they cannot be invited, 409 when the list is full. */
export const inviteToBingoSetApi = endpoint<{
  body: { userId: string; editor: boolean };
  res: { people: BingoPerson[] };
}>()({ method: 'POST', path: '/api/toolbox/bingo-sets/$id/people' });

/** Take someone off a set: the owner anyone, everyone else themselves. */
export const leaveBingoSetApi = endpoint<{ body: { userId: string }; res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/toolbox/bingo-sets/$id/people',
});
