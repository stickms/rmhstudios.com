/**
 * The daily nonogram: generator, clue derivation, line solver and grid check. Pure and client-safe.
 *
 * One function builds the day's puzzle from its day key, and it runs in two places: in the player's browser (to
 * play, and to mark wrong cells on "Check") and on the server (to verify a submitted grid). So nothing is stored
 * and nothing calls the model. A grid is drawn from the day seed at 55 % density, mirrored left to right so it reads
 * as a figure rather than noise, and kept only when a line solver
 * (row and column constraint propagation, no guessing) completes it, which makes the puzzle's solution unique and
 * reachable by logic alone. Otherwise the seed advances and the draw repeats, up to `MAX_ATTEMPTS` times.
 *
 * Day keys are the desk's own `YYYY-MM-DD` (America/New_York) days. Weekdays are 10 x 10, Saturday and Sunday 15 x 15.
 */
import { parseDay } from '@/lib/calendar/tz';
import { createSeededRng } from '@/lib/daily-puzzles/seed';

export type NonogramSize = 10 | 15;

export const NONOGRAM_DENSITY = 0.55;
export const MAX_ATTEMPTS = 200;

/** A cell of the filled-in solution: true is ink. */
export type SolutionGrid = boolean[][];

export interface NonogramPuzzle {
  dateKey: string;
  size: NonogramSize;
  /** One list of block lengths per row, top to bottom (a blank line is `[0]`). */
  rowClues: number[][];
  /** One list of block lengths per column, left to right. */
  colClues: number[][];
}

/** The puzzle plus the grid it was drawn from. */
export interface GeneratedNonogram extends NonogramPuzzle {
  solution: SolutionGrid;
  /** How many seeds were drawn before one solved by logic (1 = the first). */
  attempts: number;
}

/** 10 x 10 Monday to Friday, 15 x 15 on Saturday and Sunday. Null for a string that is not a day. */
export function nonogramSizeFor(dateKey: string): NonogramSize | null {
  const day = parseDay(dateKey);
  if (!day) return null;
  const weekday = new Date(Date.UTC(day.y, day.mo - 1, day.d)).getUTCDay();
  return weekday === 0 || weekday === 6 ? 15 : 10;
}

/** The block lengths of one line, in order; an empty line is `[0]`. */
export function lineClue(line: readonly boolean[]): number[] {
  const out: number[] = [];
  let run = 0;
  for (const cell of line) {
    if (cell) run++;
    else if (run > 0) {
      out.push(run);
      run = 0;
    }
  }
  if (run > 0) out.push(run);
  return out.length > 0 ? out : [0];
}

export function deriveClues(grid: readonly (readonly boolean[])[]): { rowClues: number[][]; colClues: number[][] } {
  const size = grid.length;
  const rowClues = grid.map((row) => lineClue(row));
  const colClues: number[][] = [];
  for (let c = 0; c < size; c++) colClues.push(lineClue(grid.map((row) => row[c] === true)));
  return { rowClues, colClues };
}

/* ── The line solver ───────────────────────────────────────────────────────── */

/** What is known about a cell while solving. */
const UNKNOWN = 0;
const FILLED = 1;
const EMPTY = 2;

/**
 * Everything a single line forces: for each cell, FILLED or EMPTY when every arrangement of the clue that fits what
 * is already known agrees, UNKNOWN when they differ. Returns null when no arrangement fits (a contradiction).
 */
function solveLine(clue: readonly number[], known: readonly number[]): number[] | null {
  const n = known.length;
  const blocks = clue.length === 1 && clue[0] === 0 ? [] : clue;
  const k = blocks.length;

  // feasible[pos][b]: blocks b.. fit into cells pos.. without breaking what is known.
  const feasible: boolean[][] = Array.from({ length: n + 2 }, () => new Array<boolean>(k + 1).fill(false));
  let filledAhead = 0; // known-filled cells in pos..n-1
  for (let pos = n; pos >= 0; pos--) {
    if (pos < n && known[pos] === FILLED) filledAhead++;
    feasible[pos]![k] = filledAhead === 0;
    for (let b = k - 1; b >= 0; b--) {
      if (pos >= n) continue;
      const len = blocks[b]!;
      let ok = false;
      // The cell at pos is empty.
      if (known[pos] !== FILLED && feasible[pos + 1]![b]) ok = true;
      // The block starts here.
      if (!ok && pos + len <= n) {
        let fits = true;
        for (let i = pos; i < pos + len; i++) {
          if (known[i] === EMPTY) {
            fits = false;
            break;
          }
        }
        if (fits && pos + len < n && known[pos + len] === FILLED) fits = false;
        if (fits) ok = pos + len >= n ? feasible[n]![b + 1]! : feasible[pos + len + 1]![b + 1]!;
      }
      feasible[pos]![b] = ok;
    }
  }
  if (!feasible[0]![0]) return null;

  const canFill = new Array<boolean>(n).fill(false);
  const canEmpty = new Array<boolean>(n).fill(false);
  const reached: boolean[][] = Array.from({ length: n + 2 }, () => new Array<boolean>(k + 1).fill(false));
  reached[0]![0] = true;
  for (let pos = 0; pos <= n; pos++) {
    for (let b = 0; b <= k; b++) {
      if (!reached[pos]![b] || !feasible[pos]![b]) continue;
      if (b === k) {
        // Every block is placed: the rest of the line is empty.
        for (let i = pos; i < n; i++) canEmpty[i] = true;
        continue;
      }
      if (pos >= n) continue;
      if (known[pos] !== FILLED && feasible[pos + 1]![b]) {
        canEmpty[pos] = true;
        reached[pos + 1]![b] = true;
      }
      const len = blocks[b]!;
      if (pos + len > n) continue;
      let fits = true;
      for (let i = pos; i < pos + len; i++) {
        if (known[i] === EMPTY) {
          fits = false;
          break;
        }
      }
      if (!fits || (pos + len < n && known[pos + len] === FILLED)) continue;
      const next = pos + len >= n ? n : pos + len + 1;
      if (!feasible[next]![b + 1]) continue;
      for (let i = pos; i < pos + len; i++) canFill[i] = true;
      if (pos + len < n) canEmpty[pos + len] = true;
      reached[next]![b + 1] = true;
    }
  }

  const out = new Array<number>(n);
  for (let i = 0; i < n; i++) {
    if (canFill[i] && !canEmpty[i]) out[i] = FILLED;
    else if (canEmpty[i] && !canFill[i]) out[i] = EMPTY;
    else out[i] = known[i] === UNKNOWN ? UNKNOWN : known[i]!;
    if (!canFill[i] && !canEmpty[i]) return null;
  }
  return out;
}

/**
 * Solve a puzzle by logic alone: sweep rows and columns, writing what each line forces, until nothing changes.
 * Returns the solved grid, or null when the sweep stalls before the grid is complete (the puzzle would need a
 * guess) or the clues contradict each other.
 */
export function solveByLines(puzzle: Pick<NonogramPuzzle, 'rowClues' | 'colClues'>): SolutionGrid | null {
  const size = puzzle.rowClues.length;
  if (puzzle.colClues.length !== size) return null;
  const cells: number[][] = Array.from({ length: size }, () => new Array<number>(size).fill(UNKNOWN));
  let changed = true;
  while (changed) {
    changed = false;
    for (let r = 0; r < size; r++) {
      const next = solveLine(puzzle.rowClues[r]!, cells[r]!);
      if (!next) return null;
      for (let c = 0; c < size; c++) {
        if (next[c] !== cells[r]![c]) {
          cells[r]![c] = next[c]!;
          changed = true;
        }
      }
    }
    for (let c = 0; c < size; c++) {
      const column = cells.map((row) => row[c]!);
      const next = solveLine(puzzle.colClues[c]!, column);
      if (!next) return null;
      for (let r = 0; r < size; r++) {
        if (next[r] !== cells[r]![c]) {
          cells[r]![c] = next[r]!;
          changed = true;
        }
      }
    }
  }
  if (cells.some((row) => row.some((cell) => cell === UNKNOWN))) return null;
  return cells.map((row) => row.map((cell) => cell === FILLED));
}

/* ── Generation ────────────────────────────────────────────────────────────── */

/** A stable integer for a day key, so the same day always draws the same seeds. */
function seedOf(dateKey: string): number {
  const day = parseDay(dateKey);
  if (!day) throw new Error(`bad day: ${dateKey}`);
  return day.y * 10000 + day.mo * 100 + day.d;
}

/**
 * The day's puzzle with its solution. Deterministic: the same day key gives the same grid on every machine.
 * Throws for a string that is not a day, or if 200 seeds in a row fail to give a puzzle logic can solve.
 */
export function generateNonogramWithSolution(dateKey: string): GeneratedNonogram {
  const size = nonogramSizeFor(dateKey);
  if (size === null) throw new Error(`bad day: ${dateKey}`);
  const base = seedOf(dateKey) * 1009;
  for (let attempt = 0; attempt < MAX_ATTEMPTS; attempt++) {
    const rng = createSeededRng(base + attempt);
    // The left half (and a 15 x 15 day's middle column) is drawn, the right half mirrors it: a symmetric grid reads
    // as a figure or a motif, where a fully random one reads as static.
    const half = Math.ceil(size / 2);
    const solution: SolutionGrid = [];
    for (let r = 0; r < size; r++) {
      const left: boolean[] = [];
      for (let c = 0; c < half; c++) left.push(rng() < NONOGRAM_DENSITY);
      solution.push(Array.from({ length: size }, (_, c) => left[c < half ? c : size - 1 - c]!));
    }
    const clues = deriveClues(solution);
    // A blank row or column is a free line; a puzzle that has one is not worth a day.
    if (clues.rowClues.some((c) => c[0] === 0) || clues.colClues.some((c) => c[0] === 0)) continue;
    if (solveByLines(clues)) return { dateKey, size, ...clues, solution, attempts: attempt + 1 };
  }
  throw new Error(`no solvable nonogram for ${dateKey}`);
}

/** The day's puzzle as the player sees it: the size and the clues. */
export function generateNonogram(dateKey: string): NonogramPuzzle {
  const { dateKey: key, size, rowClues, colClues } = generateNonogramWithSolution(dateKey);
  return { dateKey: key, size, rowClues, colClues };
}

/* ── Grids on the wire and the check ───────────────────────────────────────── */

/** A grid as one string per row: `1` ink, `0` anything else. Compact enough for `resultJson`. */
export function encodeGrid(grid: readonly (readonly boolean[])[]): string[] {
  return grid.map((row) => row.map((cell) => (cell ? '1' : '0')).join(''));
}

/** The inverse of {@link encodeGrid}; null unless it is a `size` x `size` grid of `0` and `1`. */
export function decodeGrid(rows: unknown, size: number): SolutionGrid | null {
  if (!Array.isArray(rows) || rows.length !== size) return null;
  const out: SolutionGrid = [];
  for (const row of rows) {
    if (typeof row !== 'string' || row.length !== size || !/^[01]+$/.test(row)) return null;
    out.push(Array.from(row, (ch) => ch === '1'));
  }
  return out;
}

/** Whether a filled grid satisfies every clue. With a unique puzzle that is the same as matching the solution. */
export function gridSolves(puzzle: Pick<NonogramPuzzle, 'rowClues' | 'colClues'>, grid: SolutionGrid): boolean {
  if (grid.length !== puzzle.rowClues.length) return false;
  const clues = deriveClues(grid);
  return (
    clues.rowClues.every((c, i) => sameClue(c, puzzle.rowClues[i])) &&
    clues.colClues.every((c, i) => sameClue(c, puzzle.colClues[i]))
  );
}

function sameClue(a: readonly number[], b: readonly number[] | undefined): boolean {
  return b !== undefined && a.length === b.length && a.every((v, i) => v === b[i]);
}

/**
 * The server's check of a submitted grid: regenerate the day, then compare. Null when the grid is the day's
 * solution, otherwise the reason it was refused.
 */
export function verifyNonogramGrid(dateKey: string, rows: unknown): 'bad-day' | 'bad-grid' | 'wrong' | null {
  const size = nonogramSizeFor(dateKey);
  if (size === null) return 'bad-day';
  const grid = decodeGrid(rows, size);
  if (!grid) return 'bad-grid';
  const puzzle = generateNonogram(dateKey);
  return gridSolves(puzzle, grid) ? null : 'wrong';
}

/* ── The player's grid ─────────────────────────────────────────────────────── */

/** A cell the player has set: `0` empty, `1` filled, `2` crossed. */
export type PlayCell = 0 | 1 | 2;

export function nextPlayCell(cell: PlayCell): PlayCell {
  return cell === 0 ? 1 : cell === 1 ? 2 : 0;
}

export function emptyPlayGrid(size: number): PlayCell[][] {
  return Array.from({ length: size }, () => new Array<PlayCell>(size).fill(0));
}

/** The ink of a play grid, for the check and the submit. */
export function inkOf(play: readonly (readonly PlayCell[])[]): SolutionGrid {
  return play.map((row) => row.map((cell) => cell === 1));
}

/** Whether a row (or column) of the play grid already shows its clue: the line's greyed-out state. */
export function lineSatisfied(clue: readonly number[], line: readonly PlayCell[]): boolean {
  const have = lineClue(line.map((cell) => cell === 1));
  return sameClue(have, clue);
}

/**
 * What "Check" marks as wrong: a cell the player filled that is empty in the solution, or crossed that is ink in
 * it. A cell the player has not touched is never marked, so Check does not point at the ink still to place.
 */
export function wrongCells(solution: SolutionGrid, play: readonly (readonly PlayCell[])[]): [number, number][] {
  const out: [number, number][] = [];
  for (let r = 0; r < solution.length; r++) {
    for (let c = 0; c < solution.length; c++) {
      const cell = play[r]?.[c];
      if ((cell === 1 && !solution[r]![c]) || (cell === 2 && solution[r]![c])) out.push([r, c]);
    }
  }
  return out;
}

/** Every cell's English label for the screen reader, e.g. "Row 3, column 7, filled". The words come from `t()`. */
export type CellState = 'empty' | 'filled' | 'crossed';
export function cellState(cell: PlayCell): CellState {
  return cell === 1 ? 'filled' : cell === 2 ? 'crossed' : 'empty';
}
