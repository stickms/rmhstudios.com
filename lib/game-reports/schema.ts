/**
 * What Industrial Messiah sends, and what the admin page sends back (docs/game-reports.md). Client-safe.
 *
 * Both reports are anonymous, so every object is strict: a field the privacy page does not name is refused, not kept.
 */
import { z } from 'zod';

/** The largest body read, for either endpoint. */
export const MAX_REPORT_BYTES = 32_768;

const version = z.string().regex(/^\d{1,3}\.\d{1,3}\.\d{1,3}$/);
/** The first nine characters of the commit, as the game's builds stamp it, or nothing. */
const commit = z.string().regex(/^[0-9a-f]{0,9}$/);
const upTo = (max: number) => z.string().max(max);
const whole = (min: number, max: number) => z.number().int().min(min).max(max);

const gameError = z.strictObject({
  text: upTo(300),
  at: z.array(upTo(200)).max(30),
});

export const gameReportBody = z.strictObject({
  version,
  commit,
  os: upTo(80),
  processor: upTo(80),
  graphics: upTo(120),
  driver: upTo(80),
  preset: upTo(20),
  kind: z.enum(['broke', 'error']),
  /** How long the game had run. */
  seconds: whole(0, 100_000_000),
  errors: z.array(gameError).max(20),
});
export type GameReport = z.infer<typeof gameReportBody>;

export const gamePlayBody = z.strictObject({
  version,
  commit,
  os: upTo(80),
  preset: upTo(20),
  minutes: whole(1, 1_440),
  fps: whole(0, 1_000),
  /** The fps of the slowest 1 in 100. */
  slow: whole(0, 1_000),
  crew: whole(1, 8),
  planet: whole(1, 100),
  /** The steps of the guide finished in this session, each with the seconds of playing time it took. */
  guide: z
    .array(
      z.strictObject({ step: z.string().regex(/^[a-z0-9_]{1,40}$/), at: whole(0, 100_000_000) }),
    )
    .max(60),
});
export type GamePlay = z.infer<typeof gamePlayBody>;

export const gameReportsQuery = z.object({ version: version.optional() });
export const resolveGameReportBody = z.object({
  id: z.string().min(1).max(40),
  resolved: z.boolean(),
});
