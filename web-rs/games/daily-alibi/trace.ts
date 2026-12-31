/** Days of Alibi as the TypeScript plays them, for the Rust to repeat (`pnpm games:traces daily-alibi`). */
import {
  checkAlibiGuess,
  computeAlibiScore,
  generateAlibiPuzzle,
} from "@/lib/daily-puzzles/alibi";
import { getPuzzleNumber } from "@/lib/daily-puzzles/seed";
import { generateAlibiShare } from "@/lib/daily-puzzles/share";
import { dateOf, days } from "../daily/days";

function play(date: string, picks: number[], seconds: number) {
  const puzzle = generateAlibiPuzzle(dateOf(date));
  const guesses: string[] = [];
  let solved = false;
  let failed = false;
  let score = 0;
  for (const pick of picks) {
    const name = puzzle.suspects[pick]!.name;
    if (solved || failed || guesses.includes(name)) continue;
    guesses.push(name);
    solved = checkAlibiGuess(puzzle, name);
    failed = !solved && guesses.length >= 2;
    if (solved || failed)
      score = computeAlibiScore(solved, guesses.length, seconds);
  }
  const share = generateAlibiShare(
    getPuzzleNumber(dateOf(date)),
    solved,
    guesses.length,
    seconds,
    score,
    puzzle.difficulty,
  );
  return { puzzle, case: { guesses, solved, failed }, score, share };
}

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const all = days(seed, 30);
  yield [play(all[0]!, [], 0)];
  for (const [i, date] of all.entries()) {
    const picks = [(seed + i) % 4, (seed + i * 3) % 4, i % 4];
    const act = { date, picks, seconds: (seed * 13 + i * 17) % 400 };
    yield [act, play(act.date, act.picks, act.seconds)];
  }
}
