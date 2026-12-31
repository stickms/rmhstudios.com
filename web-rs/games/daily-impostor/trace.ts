/** Days of Impostor as the TypeScript plays them, for the Rust to repeat (`pnpm games:traces daily-impostor`). */
import {
  checkImpostorGuess,
  computeImpostorScore,
  generateImpostorPuzzle,
} from "@/lib/daily-puzzles/impostor";
import { getPuzzleNumber } from "@/lib/daily-puzzles/seed";
import { generateImpostorShare } from "@/lib/daily-puzzles/share";
import { dateOf, days } from "../daily/days";

/** The page's two guesses (`ImpostorGame.tsx`), each a list of presses and then "Lock In". */
function play(date: string, rounds: number[][]) {
  const puzzle = generateImpostorPuzzle(dateOf(date));
  let number = 1;
  let selected: number[] = [];
  const confirmed: number[] = [];
  let found: string[] = [];
  let done: number | null = null;
  for (const presses of rounds) {
    for (const i of presses) {
      if (
        done !== null ||
        confirmed.includes(i) ||
        found.includes(puzzle.statements[i]!.text)
      )
        continue;
      if (selected.includes(i)) selected = selected.filter((s) => s !== i);
      else if (selected.length < 2 - found.length) selected.push(i);
    }
    if (done !== null || selected.length !== 2 - found.length) continue;
    const texts = selected.map((i) => puzzle.statements[i]!.text);
    const result = checkImpostorGuess(puzzle, texts);
    const wrong = selected.filter((i) =>
      result.wrongTexts.includes(puzzle.statements[i]!.text),
    );
    found = [...found, ...result.correctTexts];
    if (number === 1) {
      if (result.correctCount === 2) done = computeImpostorScore(1, 2);
      else {
        for (const i of wrong) if (!confirmed.includes(i)) confirmed.push(i);
        selected = [];
        number = 2;
      }
    } else
      done = computeImpostorScore(found.length === 2 ? 2 : null, found.length);
  }
  const results = puzzle.statements.map((s) =>
    puzzle._solution.some((x) => x.isFake && x.text === s.text)
      ? found.includes(s.text)
        ? "fake-found"
        : "fake-missed"
      : "real",
  );
  const score = done ?? 0;
  const share = generateImpostorShare(
    getPuzzleNumber(dateOf(date)),
    puzzle.topic,
    puzzle.topicEmoji,
    results,
    score,
    score === 100 ? 1 : 2,
  );
  return {
    puzzle,
    guesses: { number, selected, confirmed_real: confirmed, found, done },
    share,
  };
}

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const all = days(seed, 30);
  yield [play(all[0]!, [])];
  for (const [i, date] of all.entries()) {
    const act = {
      date,
      rounds: [
        [seed % 5, (seed + i) % 5, i % 5],
        [(seed + i * 2) % 5, (i + 3) % 5, (seed * i) % 5],
      ],
    };
    yield [act, play(act.date, act.rounds)];
  }
}
