/**
 * The body of a Doctrine puzzle answer (`/api/doctrine/puzzles/submit` and the replay POST). Client-safe.
 *
 * `timeMs` feeds the score's time bonus, so it is bounded here: a negative time used to make the bonus grow without
 * limit (about 10.7M points at the int4 floor against a legitimate ceiling of 1,000). The upper bound is the column's.
 */
import { z } from 'zod';

export const doctrinePuzzleSubmitBody = z.object({
  puzzleId: z.string().min(1).max(64),
  answer: z.unknown(),
  timeMs: z.number().int().min(0).max(2_147_483_647),
  attempts: z.number().int().min(1).max(100),
});
