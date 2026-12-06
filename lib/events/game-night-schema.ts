/** Request schemas for member game nights (zod; the contracts import their types only). */
import { z } from 'zod';
import { games } from '@/lib/catalog';
import { MAX_MINUTES_PER_GAME, MAX_NIGHT_GAMES, MIN_MINUTES_PER_GAME, MIN_NIGHT_GAMES } from '@/lib/events/game-night';

const GAME_IDS: ReadonlySet<string> = new Set(games.map((g) => g.id));

/** True when every id is a game on the site and none repeats. */
export const knownGames = (ids: readonly string[]): boolean =>
  ids.every((id) => GAME_IDS.has(id)) && new Set(ids).size === ids.length;

/** The rotation of a member game night: 2–12 games from the catalogue, 5–120 minutes each. */
export const gameNightBody = z.object({
  games: z
    .array(z.string().min(1).max(64))
    .min(MIN_NIGHT_GAMES)
    .max(MAX_NIGHT_GAMES)
    .refine(knownGames, 'Unknown or repeated game'),
  minutesPerGame: z.number().int().min(MIN_MINUTES_PER_GAME).max(MAX_MINUTES_PER_GAME),
});

/** Post (or clear, with null) the lobby code of the game that is on. */
export const lobbyBody = z.object({
  gameId: z.string().min(1).max(64),
  code: z.string().min(1).max(40).nullable(),
});
