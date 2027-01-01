/** The worlds API, for the site's pages. A game reads docs/hosted-worlds.md, which says the same in words. */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { WorldGame } from '@/lib/worlds/games';
import type {
  banWorldBody,
  beatWorldBody,
  changeWorldBody,
  createWorldBody,
  enterWorldBody,
  joinWorldBody,
  myWorldsQuery,
  passWorldBody,
  restoreWorldBody,
  restWorldBody,
  worldsQuery,
} from '@/lib/worlds/schema';

export interface World {
  id: string;
  game: WorldGame;
  name: string;
  owner: { id: string; name: string; handle: string | null };
  visibility: 'public' | 'unlisted';
  /** Has a password. */
  locked: boolean;
  running: boolean;
  players: number;
  maxPlayers: number;
  version: string | null;
  playedSeconds: number;
  lastPlayedAt: string | null;
  createdAt: string;
  mine: boolean;
  member: boolean;
  /** Only for the owner and members. */
  code?: string;
}

export interface Crossing {
  host: string;
  port: number;
  token: string;
}

export type Join =
  | { role: 'host'; world: World; epoch: number; hostKey: string; hasSave: boolean; crossing: Crossing | null }
  | { role: 'guest'; world: World; epoch: number; ticket: string; crossing: Crossing | null }
  | { role: 'wait'; world: World; retryMs: number };

export type WorldErrorCode =
  | 'sign_in'
  | 'not_found'
  | 'password_needed'
  | 'wrong_password'
  | 'full'
  | 'banned'
  | 'other_build'
  | 'newer_save'
  | 'not_host'
  | 'too_many'
  | 'bad_input';

export interface WorldSave {
  id: string;
  createdAt: string;
  playedSeconds: number;
  size: number;
  version: string | null;
  by: string | null;
}

type Ok = { ok: true };

export const worldsMeApi = endpoint<{
  res: { user: { id: string; name: string; handle: string | null; who: string } };
}>()({ method: 'GET', path: '/api/worlds/me' });
export const listWorldsApi = endpoint<{
  query: z.infer<typeof worldsQuery>;
  res: { worlds: World[]; nextCursor: string | null };
}>()({ method: 'GET', path: '/api/worlds' });
export const createWorldApi = endpoint<{ body: z.infer<typeof createWorldBody>; res: { world: World } }>()({
  method: 'POST',
  path: '/api/worlds',
});
export const myWorldsApi = endpoint<{ query: z.infer<typeof myWorldsQuery>; res: { worlds: World[] } }>()({
  method: 'GET',
  path: '/api/worlds/mine',
});
export const worldByCodeApi = endpoint<{ res: { world: World } }>()({ method: 'GET', path: '/api/worlds/code/$code' });
export const enterWorldApi = endpoint<{ body: z.infer<typeof enterWorldBody>; res: { world: World } }>()({
  method: 'POST',
  path: '/api/worlds/enter',
});
export const joinWorldApi = endpoint<{ body: z.infer<typeof joinWorldBody>; res: Join }>()({
  method: 'POST',
  path: '/api/worlds/join',
});
export const changeWorldApi = endpoint<{ body: z.infer<typeof changeWorldBody>; res: { world: World } }>()({
  method: 'PATCH',
  path: '/api/worlds/$id',
});
export const deleteWorldApi = endpoint<{ res: Ok }>()({ method: 'DELETE', path: '/api/worlds/$id' });
export const leaveWorldApi = endpoint<{ res: Ok }>()({ method: 'POST', path: '/api/worlds/$id/leave' });
export const banFromWorldApi = endpoint<{ body: z.infer<typeof banWorldBody>; res: Ok }>()({
  method: 'POST',
  path: '/api/worlds/$id/ban',
});
/** `crossing`: with a new pass, so that no host outlives the one it came with. */
export const beatWorldApi = endpoint<{
  body: z.infer<typeof beatWorldBody>;
  res: Ok & { banned: string[]; crossing: Crossing | null };
}>()({
  method: 'POST',
  path: '/api/worlds/$id/beat',
});
export const passWorldApi = endpoint<{ body: z.infer<typeof passWorldBody>; res: Ok }>()({
  method: 'POST',
  path: '/api/worlds/$id/pass',
});
export const restWorldApi = endpoint<{ body: z.infer<typeof restWorldBody>; res: Ok }>()({
  method: 'POST',
  path: '/api/worlds/$id/rest',
});
export const worldSavesApi = endpoint<{ res: { saves: WorldSave[] } }>()({
  method: 'GET',
  path: '/api/worlds/$id/saves',
});
export const restoreWorldApi = endpoint<{ body: z.infer<typeof restoreWorldBody>; res: Ok }>()({
  method: 'POST',
  path: '/api/worlds/$id/restore',
});
