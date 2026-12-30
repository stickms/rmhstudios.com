/** What the worlds endpoints take in (docs/hosted-worlds.md). */
import { z } from 'zod';

/** Games with worlds of this kind, by the id they also sign in with (lib/auth/oauth-clients.ts). */
export const WORLD_GAMES = { 'industrial-messiah': { name: 'Industrial Messiah' } } as const;
export type WorldGame = keyof typeof WORLD_GAMES;

export const worldGame = z.enum(['industrial-messiah']);
export const MAX_WORLDS = 3;
export const MAX_SAVE_BYTES = 16 * 1024 * 1024;

/** One line, no control or invisible characters, no runs of spaces. */
const name = z
  .string()
  .max(200)
  .transform((text) =>
    text
      .normalize('NFC')
      .replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu, '')
      .replace(/\s+/g, ' ')
      .trim(),
  )
  .pipe(z.string().min(1).max(40));
const password = z.string().min(1).max(64);
const visibility = z.enum(['public', 'unlisted']);
const id = z.string().min(1).max(64);
const epoch = z.number().int().min(1).max(2_000_000_000);

export const createWorldBody = z.object({
  game: worldGame,
  name,
  visibility,
  password: password.optional(),
  maxPlayers: z.number().int().min(1).max(32),
});

export const changeWorldBody = z.object({
  name: name.optional(),
  visibility: visibility.optional(),
  password: password.nullable().optional(),
  newCode: z.boolean().optional(),
});

export const joinWorldBody = z
  .object({
    game: worldGame,
    id: id.optional(),
    code: z.string().max(40).optional(),
    password: z.string().max(64).optional(),
    version: z.string().min(1).max(32),
    build: z.string().min(1).max(64),
    format: z.number().int().min(0).max(1_000_000),
    lost: z.number().int().min(0).optional(),
  })
  .refine((body) => Boolean(body.id) !== Boolean(body.code), 'Give an id or a code');

export const enterWorldBody = z.object({ code: z.string().max(40), password: z.string().max(64).optional() });

export const beatWorldBody = z.object({
  epoch,
  players: z.array(id).max(64),
  seconds: z.number().min(0).max(2_000_000_000),
  direct: z.array(z.string().max(64)).max(8).optional(),
});

export const passWorldBody = z.object({ epoch, to: id });
export const restWorldBody = z.object({ epoch });
export const banWorldBody = z.object({ userId: id, banned: z.boolean() });
export const restoreWorldBody = z.object({ saveId: id });

export const worldsQuery = z.object({
  game: worldGame,
  q: z.string().max(40).optional(),
  cursor: z.string().max(100).optional(),
});
export const myWorldsQuery = z.object({ game: worldGame });
export const saveQuery = z.object({ epoch: z.coerce.number().int().min(1).optional() });
