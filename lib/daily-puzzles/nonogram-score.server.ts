/**
 * The nonogram's score write. The desk's other modes take a score on trust; this one does not, because its rank
 * is a time and a time with no solve behind it is worthless. The submit carries the filled grid, the server
 * regenerates the day's puzzle from the day key (`generateNonogram`, the function the player's browser ran) and
 * accepts the run only when the grid satisfies every clue. Nothing the client says about points is read: a solve is
 * worth 100 points, a solve that used "Check" 50, so the hub's points-today total cannot be inflated.
 *
 * `dnf` is "Check was used", the same column GlobeSet uses for its auto-solver, so the board orders a checked
 * solve after every clean one. Unlike GlobeSet it is still a solve: it is stored, keeps the streak, and the
 * statistics count it (`isSolved` in `stats.ts` knows the mode).
 */
import { z } from 'zod';
import { refusalBody } from '@/lib/errors/codes';
import { prisma } from '@/lib/prisma.server';
import { recordGamePlay } from '@/lib/quests/engine.server';
import { verifyNonogramGrid } from '@/lib/daily-puzzles/nonogram';

export const CLEAN_SCORE = 100;
export const CHECKED_SCORE = 50;
/** Longest run the desk keeps (three hours), as GlobeSet's. */
export const MAX_RUN_SECONDS = 10_800;

const bodySchema = z.object({
  gameMode: z.literal('nonogram'),
  dateKey: z.string(),
  timeSeconds: z.number().int().min(1).max(MAX_RUN_SECONDS),
  dnf: z.boolean().optional(),
  resultJson: z.object({
    rows: z.array(z.string().max(15)).max(15),
    checked: z.boolean().optional(),
  }),
});

const refuse = (status = 400) => Response.json({ ...refusalBody('INVALID_INPUT') }, { status });

/** Verify and store one nonogram run for `userId`; the caller has already checked the day is not in the future. */
export async function saveNonogramScore(userId: string, raw: unknown): Promise<Response> {
  const parsed = bodySchema.safeParse(raw);
  if (!parsed.success) return refuse();
  const { dateKey, timeSeconds, resultJson } = parsed.data;
  const dnf = parsed.data.dnf === true;

  if (verifyNonogramGrid(dateKey, resultJson.rows) !== null) return refuse();

  const score = dnf ? CHECKED_SCORE : CLEAN_SCORE;
  // Only what the replay needs, never the rest of what a client sent.
  const stored = { rows: resultJson.rows, checked: dnf };

  await recordGamePlay(userId);

  const existing = await prisma.dailyPuzzleScore.findUnique({
    where: { userId_gameMode_dateKey: { userId, gameMode: 'nonogram', dateKey } },
  });

  if (!existing) {
    await prisma.dailyPuzzleScore.create({
      data: { userId, gameMode: 'nonogram', dateKey, timeSeconds, score, dnf, resultJson: stored },
    });
    return Response.json({ success: true, created: true });
  }
  // A checked run never replaces a row that exists: the board has to be able to trust that a clean row was clean.
  if (dnf) return Response.json({ success: true, improved: false });
  if (existing.dnf === true) {
    await prisma.dailyPuzzleScore.update({
      where: { id: existing.id },
      data: { timeSeconds, score, dnf: false, resultJson: stored },
    });
    return Response.json({ success: true, improved: true });
  }
  if (timeSeconds >= (existing.timeSeconds ?? Infinity)) {
    return Response.json({ success: true, improved: false });
  }
  await prisma.dailyPuzzleScore.update({
    where: { id: existing.id },
    data: { timeSeconds, score, resultJson: stored },
  });
  return Response.json({ success: true, improved: true });
}
