/** Days of Outcast as the TypeScript plays them, for the Rust to repeat (`pnpm games:traces daily-outcast`). */
import {
  checkOutcastGuess,
  computeOutcastScore,
  generateOutcastPuzzle,
} from "@/lib/daily-puzzles/outcast";
import { getPuzzleNumber } from "@/lib/daily-puzzles/seed";
import { generateOutcastShare } from "@/lib/daily-puzzles/share";
import { dateOf, days } from "../daily/days";

function play(date: string, picks: number[]) {
  const puzzle = generateOutcastPuzzle(dateOf(date));
  const correct = picks.map((pick, i) =>
    checkOutcastGuess(puzzle.rounds[i]!, puzzle.rounds[i]!.items[pick]!.name),
  );
  const score = computeOutcastScore(correct);
  return {
    puzzle,
    correct,
    score,
    share: generateOutcastShare(
      getPuzzleNumber(dateOf(date)),
      correct,
      score,
      175,
    ),
  };
}

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const all = days(seed, 30);
  yield [play(all[0]!, [0, 0, 0, 0, 0])];
  for (const [i, date] of all.entries()) {
    const act = {
      date,
      picks: [0, 1, 2, 3, 4].map((r) => (seed + i * (r + 1) + r) % 5),
    };
    yield [act, play(act.date, act.picks)];
  }
}
