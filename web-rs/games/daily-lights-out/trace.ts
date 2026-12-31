/** Days of Lights Out as the TypeScript plays them, for the Rust to repeat (`pnpm games:traces daily-lights-out`). */
import {
  generatePuzzle,
  isSolved,
  solvePuzzle,
  toggleCellInGrid,
} from "@/lib/lights-out/lights-out";
import { createSeededRng, getDateSeed } from "@/lib/lights-out/seed";
import { generateShareText } from "@/lib/lights-out/share";
import {
  getDailyShape,
  getShapeLabel,
  isActiveCell,
} from "@/lib/lights-out/shapes";
import { dateOf, days } from "../daily/days";

function play(
  date: string,
  presses: number[],
  solveIt: boolean,
  hint: boolean,
) {
  const seed = getDateSeed(dateOf(date));
  const shape = getDailyShape(seed);
  const board = generatePuzzle(createSeededRng(seed), shape);
  const optimal = solvePuzzle(board, shape)!.length;
  const cells = board
    .flatMap((row, r) => row.map((_, c) => [r, c] as const))
    .filter(([r, c]) => isActiveCell(shape, r, c));
  let grid = board;
  let moves = 0;
  for (const press of presses) {
    const [r, c] = cells[press % cells.length]!;
    grid = toggleCellInGrid(grid, r, c, shape);
    moves++;
  }
  const hinted = solvePuzzle(grid, shape);
  if (solveIt) {
    for (const [r, c] of hinted ?? []) {
      grid = toggleCellInGrid(grid, r, c, shape);
      moves++;
    }
  }
  const solved = isSolved(grid, shape);
  return {
    label: getShapeLabel(shape),
    board,
    optimal,
    grid,
    hinted,
    moves,
    solved,
    share: generateShareText(date, shape, moves, optimal, !solved, hint),
  };
}

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const all = days(seed, 16);
  yield [play(all[0]!, [], false, false)];
  for (const [i, date] of all.entries()) {
    const presses = Array.from(
      { length: (seed + i) % 7 },
      (_, n) => (seed * 17 + i * 5 + n * 11) % 97,
    );
    const act = {
      date,
      presses,
      solve: (seed + i) % 3 !== 0,
      hint: i % 2 === 0,
    };
    yield [act, play(act.date, act.presses, act.solve, act.hint)];
  }
}
