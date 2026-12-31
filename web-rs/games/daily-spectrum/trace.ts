/** Days of Spectrum as the TypeScript plays them, for the Rust to repeat (`pnpm games:traces daily-spectrum`). */
import {
  computeSpectrumScore,
  generateSpectrumPuzzle,
} from "@/lib/daily-puzzles/spectrum";
import {
  getPuzzleNumber,
  seededShuffle,
  createSeededRng,
} from "@/lib/daily-puzzles/seed";
import { generateSpectrumShare } from "@/lib/daily-puzzles/share";
import { dateOf, days } from "../daily/days";

function play(date: string, shuffle: number) {
  const puzzle = generateSpectrumPuzzle(dateOf(date));
  const order = seededShuffle(
    puzzle.items.map((i) => i.name),
    createSeededRng(shuffle),
  );
  const result = computeSpectrumScore(order, puzzle._solution);
  const share = generateSpectrumShare(
    getPuzzleNumber(dateOf(date)),
    result.accuracy,
    result.itemScores.map((s) => s.score),
    result.points,
    puzzle.label,
  );
  return { puzzle, result, share };
}

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const all = days(seed, 30);
  yield [play(all[0]!, 0)];
  for (const [i, date] of all.entries()) {
    const act = { date, shuffle: seed * 31 + i };
    yield [act, play(act.date, act.shuffle)];
  }
}
