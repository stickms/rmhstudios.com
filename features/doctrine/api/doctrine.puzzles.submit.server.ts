import { apiRoute } from '@/lib/api/route.server';
import type { Prisma } from '@prisma/client';
import { defineHandler } from '@/lib/api/handler.server';
import { prisma } from '@/lib/prisma.server';
import { doctrinePuzzleSubmitBody } from '@features/doctrine/engine/puzzle-submit-schema';
import { validateAnswer, calculateScore } from '@features/doctrine/engine/puzzle-engine';
import { awardXp, updateStreak } from '@features/doctrine/engine/reputation';
import { isSahurActive, SAHUR_WINDOW } from '@features/doctrine/engine';
import { invalidateTag } from '@/lib/cached.server';

export const route = apiRoute('/api/doctrine/puzzles/submit', {
  POST: defineHandler(
    {
      rateLimit: { limit: 10, windowMs: 60_000, prefix: 'doctrine-puzzle-submit' },
      body: doctrinePuzzleSubmitBody,
    },
    async ({ body, session }) => {
      try {
        // Bounded by the wrapper's schema: a non-integer or negative time, or attempts below one, is a 400.
        const { puzzleId, answer, timeMs, attempts } = body;

        // Fetch puzzle
        const puzzle = await prisma.doctrinePuzzle.findUnique({
          where: { id: puzzleId },
        });

        if (!puzzle) {
          return Response.json({ error: 'Puzzle not found' }, { status: 404 });
        }

        // Check expiry
        if (new Date() > puzzle.resetsAt) {
          return Response.json(
            { error: 'Puzzle has expired. Time waits for no one.' },
            { status: 410 },
          );
        }

        // Check Sahur exclusivity
        if (puzzle.isSahur) {
          const user = await prisma.user.findUnique({
            where: { id: session.user.id },
            select: { doctrineTimezone: true },
          });
          if (!isSahurActive(user?.doctrineTimezone ?? 'America/New_York')) {
            return Response.json(
              { error: 'This puzzle is only available during Sahur Mode (3-4 AM).' },
              { status: 403 },
            );
          }
        }

        // Check duplicate
        const existing = await prisma.doctrinePuzzleSubmission.findUnique({
          where: { puzzleId_userId: { puzzleId, userId: session.user.id } },
        });
        if (existing) {
          return Response.json(
            { error: 'Already submitted. No second chances. TUNG TUNG TUNG.' },
            { status: 409 },
          );
        }

        // Validate and score
        const puzzleData = {
          mode: puzzle.mode.toLowerCase() as
            'alibi' | 'spectrum' | 'outcast' | 'chainlink' | 'impostor',
          seed: puzzle.seed,
          difficulty: puzzle.difficulty,
          content: puzzle.data,
        };
        const correct = validateAnswer(puzzleData.mode, puzzleData, answer);
        const score = calculateScore(timeMs, attempts, puzzle.difficulty, correct);

        // Create submission
        const submission = await prisma.doctrinePuzzleSubmission.create({
          data: {
            puzzleId,
            userId: session.user.id,
            answer: answer as Prisma.InputJsonValue,
            timeMs,
            attempts,
            correct,
            score,
          },
        });

        // Award XP
        let xpMultiplier = 1;
        if (puzzle.isSahur) xpMultiplier = SAHUR_WINDOW.xpMultiplier;

        if (correct) {
          await awardXp(session.user.id, 'PUZZLE_SOLVE', { puzzleId, score });

          // Update streak: consecutive puzzle days, and the bonus once per day it advances.
          const { streak, advanced } = await updateStreak(session.user.id, puzzle.date, submission.id);
          if (advanced && streak > 1) {
            await awardXp(session.user.id, 'PUZZLE_SOLVE_STREAK_BONUS', { streak });
          }

          if (puzzle.isSahur) {
            await awardXp(session.user.id, 'SAHUR_CHALLENGE_COMPLETE', { puzzleId });
          }

          // Check if first solve
          const solveCount = await prisma.doctrinePuzzleSubmission.count({
            where: { puzzleId, correct: true },
          });
          if (solveCount === 1) {
            await awardXp(session.user.id, 'PUZZLE_FIRST_SOLVE', { puzzleId });
          }
        }

        // Invalidate leaderboard cache
        const dateStr = puzzle.date.toISOString().slice(0, 10);
        await invalidateTag(`doctrine:leaderboard:${puzzle.mode}:${dateStr}`);

        return Response.json({ success: true, submission: { correct, score }, xpMultiplier });
      } catch (e) {
        console.error('Doctrine puzzle submit failed:', e);
        return Response.json({ error: 'Internal Server Error' }, { status: 500 });
      }
    },
  ),
});
