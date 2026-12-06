/**
 * The daily nonogram's pure logic: the line solver on known puzzles, a year of days that all generate a grid logic
 * solves uniquely, the weekday and weekend sizes, determinism, the wire format and the player's-grid helpers.
 */
import { describe, expect, it } from 'vitest';
import { addDays } from '@/lib/calendar/tz';
import {
  MAX_ATTEMPTS,
  cellState,
  decodeGrid,
  deriveClues,
  emptyPlayGrid,
  encodeGrid,
  generateNonogram,
  generateNonogramWithSolution,
  gridSolves,
  inkOf,
  lineClue,
  lineSatisfied,
  nextPlayCell,
  nonogramSizeFor,
  solveByLines,
  verifyNonogramGrid,
  wrongCells,
  type PlayCell,
  type SolutionGrid,
} from '@/lib/daily-puzzles/nonogram';
import { DESK_MODES } from '@/lib/daily-puzzles/desk-modes';
import { hasNonogramResult, readNonogramResult } from '@/lib/daily-puzzles/result-shapes';
import { generateNonogramShare } from '@/lib/daily-puzzles/share';
import { metricOf } from '@/lib/daily-puzzles/stats';

const parse = (art: string[]): SolutionGrid => art.map((row) => Array.from(row, (ch) => ch === '#'));

describe('lineClue and deriveClues', () => {
  it('reads the blocks of a line, and a blank line as [0]', () => {
    expect(lineClue([true, true, false, true, false, false, true, true, true])).toEqual([2, 1, 3]);
    expect(lineClue([false, false, false])).toEqual([0]);
    expect(lineClue([true, true, true])).toEqual([3]);
  });

  it('derives row and column clues from a grid', () => {
    const grid = parse(['##.', '.#.', '###']);
    expect(deriveClues(grid)).toEqual({ rowClues: [[2], [1], [3]], colClues: [[1, 1], [3], [1]] });
  });
});

describe('solveByLines on known puzzles', () => {
  it('solves a plus sign', () => {
    const grid = parse(['..#..', '..#..', '#####', '..#..', '..#..']);
    expect(solveByLines(deriveClues(grid))).toEqual(grid);
  });

  it('solves a staircase that needs both axes', () => {
    const grid = parse(['#....', '##...', '###..', '####.', '#####']);
    expect(solveByLines(deriveClues(grid))).toEqual(grid);
  });

  it('solves a frame with a centre', () => {
    const grid = parse(['#####', '#...#', '#.#.#', '#...#', '#####']);
    expect(solveByLines(deriveClues(grid))).toEqual(grid);
  });

  it('refuses a puzzle that needs a guess (two solutions: a swap square)', () => {
    // 2 x 2 with one ink per row and column: the diagonal and the anti-diagonal both fit.
    expect(solveByLines({ rowClues: [[1], [1]], colClues: [[1], [1]] })).toBeNull();
  });

  it('refuses clues that contradict each other', () => {
    expect(solveByLines({ rowClues: [[3], [3], [3]], colClues: [[1], [1], [1]] })).toBeNull();
  });

  it('refuses clues of different counts', () => {
    expect(solveByLines({ rowClues: [[1], [1]], colClues: [[1]] })).toBeNull();
  });
});

describe('sizes by weekday', () => {
  it('is 10 x 10 Monday to Friday and 15 x 15 at the weekend', () => {
    // 2026-12-07 is a Monday.
    const week = Array.from({ length: 7 }, (_, i) => nonogramSizeFor(addDays('2026-12-07', i)));
    expect(week).toEqual([10, 10, 10, 10, 10, 15, 15]);
  });

  it('is null for a string that is not a day', () => {
    expect(nonogramSizeFor('2026-02-31')).toBeNull();
    expect(nonogramSizeFor('tomorrow')).toBeNull();
    expect(() => generateNonogram('2026-02-31')).toThrow();
  });
});

describe('generation', () => {
  it('is deterministic: the same day is the same puzzle', () => {
    const a = generateNonogramWithSolution('2026-12-06');
    const b = generateNonogramWithSolution('2026-12-06');
    expect(b).toEqual(a);
    expect(generateNonogram('2026-12-06')).toEqual({
      dateKey: a.dateKey,
      size: a.size,
      rowClues: a.rowClues,
      colClues: a.colClues,
    });
  });

  it('differs from day to day', () => {
    expect(generateNonogramWithSolution('2026-12-07').solution).not.toEqual(
      generateNonogramWithSolution('2026-12-08').solution,
    );
  });

  it('gives every day of a year a grid that logic alone solves, to its own solution', () => {
    let day = '2026-12-06';
    let weekend = 0;
    let maxAttempts = 0;
    for (let i = 0; i < 366; i++) {
      const p = generateNonogramWithSolution(day);
      expect(p.size).toBe(nonogramSizeFor(day));
      expect(p.solution).toHaveLength(p.size);
      expect(p.solution.every((row) => row.length === p.size)).toBe(true);
      expect(p.attempts).toBeLessThanOrEqual(MAX_ATTEMPTS);
      maxAttempts = Math.max(maxAttempts, p.attempts);
      // The clues are the solution's, and the solver reaches exactly that grid with no guessing.
      expect(deriveClues(p.solution)).toEqual({ rowClues: p.rowClues, colClues: p.colClues });
      expect(solveByLines(p)).toEqual(p.solution);
      if (p.size === 15) weekend++;
      day = addDays(day, 1);
    }
    expect(weekend).toBeGreaterThan(90);
    expect(maxAttempts).toBeGreaterThan(0);
  });

  it('has no blank row or column, so every line says something', () => {
    for (const day of ['2026-12-07', '2026-12-12', '2027-03-01']) {
      const p = generateNonogram(day);
      expect([...p.rowClues, ...p.colClues].every((c) => c[0] !== 0)).toBe(true);
    }
  });

  it('mirrors every grid left to right, so a day reads as a figure and not as noise', () => {
    let day = '2026-12-06';
    for (let i = 0; i < 30; i++) {
      const { solution } = generateNonogramWithSolution(day);
      for (const row of solution) expect([...row].reverse()).toEqual(row);
      day = addDays(day, 1);
    }
  });

  it('draws about 55 % ink', () => {
    let ink = 0;
    let cells = 0;
    let day = '2026-12-06';
    for (let i = 0; i < 60; i++) {
      const { solution } = generateNonogramWithSolution(day);
      for (const row of solution) {
        for (const cell of row) {
          cells++;
          if (cell) ink++;
        }
      }
      day = addDays(day, 1);
    }
    expect(ink / cells).toBeGreaterThan(0.45);
    expect(ink / cells).toBeLessThan(0.65);
  });

  it('builds a 15 x 15 day in under 50 ms (median of several runs)', () => {
    const weekend = '2026-12-12'; // a Saturday
    expect(nonogramSizeFor(weekend)).toBe(15);
    const times: number[] = [];
    for (let i = 0; i < 9; i++) {
      // A different weekend each time: the cost is the attempts, which vary by day.
      const day = addDays(weekend, i * 7);
      const t0 = performance.now();
      generateNonogram(day);
      times.push(performance.now() - t0);
    }
    times.sort((a, b) => a - b);
    expect(times[Math.floor(times.length / 2)]).toBeLessThan(50);
  });
});

describe('grids on the wire', () => {
  it('round-trips through encodeGrid and decodeGrid', () => {
    const grid = parse(['#.#', '.#.', '###']);
    expect(encodeGrid(grid)).toEqual(['101', '010', '111']);
    expect(decodeGrid(encodeGrid(grid), 3)).toEqual(grid);
  });

  it('refuses anything that is not a size x size grid of 0 and 1', () => {
    expect(decodeGrid(['101', '010'], 3)).toBeNull();
    expect(decodeGrid(['101', '010', '11'], 3)).toBeNull();
    expect(decodeGrid(['101', '010', '11x'], 3)).toBeNull();
    expect(decodeGrid(['101', '010', 7], 3)).toBeNull();
    expect(decodeGrid('101010111', 3)).toBeNull();
    expect(decodeGrid(null, 3)).toBeNull();
  });

  it('accepts the day solution and nothing else', () => {
    const day = '2026-12-09';
    const { solution, size } = generateNonogramWithSolution(day);
    expect(verifyNonogramGrid(day, encodeGrid(solution))).toBeNull();

    const flipped = solution.map((row) => [...row]);
    flipped[0]![0] = !flipped[0]![0];
    expect(verifyNonogramGrid(day, encodeGrid(flipped))).toBe('wrong');
    expect(verifyNonogramGrid(day, encodeGrid(solution.map((row) => row.map(() => true))))).toBe('wrong');
    expect(verifyNonogramGrid(day, encodeGrid(solution.slice(1)))).toBe('bad-grid');
    expect(verifyNonogramGrid(day, ['1'.repeat(size + 1)])).toBe('bad-grid');
    expect(verifyNonogramGrid('2026-13-40', encodeGrid(solution))).toBe('bad-day');
  });

  it("does not accept another day's solution", () => {
    const other = generateNonogramWithSolution('2026-12-09');
    const sameSizeDay = '2026-12-10';
    expect(nonogramSizeFor(sameSizeDay)).toBe(other.size);
    expect(verifyNonogramGrid(sameSizeDay, encodeGrid(other.solution))).toBe('wrong');
  });

  it('gridSolves matches the clues, not a count of cells', () => {
    const p = generateNonogram('2026-12-09');
    expect(gridSolves(p, generateNonogramWithSolution('2026-12-09').solution)).toBe(true);
    expect(gridSolves(p, [])).toBe(false);
  });
});

describe("the player's grid", () => {
  it('cycles empty, filled, crossed, empty', () => {
    const order: PlayCell[] = [0];
    for (let i = 0; i < 3; i++) order.push(nextPlayCell(order[i]!));
    expect(order).toEqual([0, 1, 2, 0]);
  });

  it('names a cell state for the screen reader', () => {
    expect([0, 1, 2].map((c) => cellState(c as PlayCell))).toEqual(['empty', 'filled', 'crossed']);
  });

  it('greys a line only when its filled cells spell its clue (crosses do not count)', () => {
    expect(lineSatisfied([2, 1], [1, 1, 0, 1, 0])).toBe(true);
    expect(lineSatisfied([2, 1], [1, 1, 2, 1, 2])).toBe(true);
    expect(lineSatisfied([2, 1], [1, 1, 1, 0, 0])).toBe(false);
    expect(lineSatisfied([2, 1], [1, 0, 0, 1, 0])).toBe(false);
  });

  it('marks a filled cell that should be empty and a crossed cell that should be ink, and nothing untouched', () => {
    const solution = parse(['#.', '.#']);
    const play = emptyPlayGrid(2);
    play[0]![0] = 1; // right
    play[0]![1] = 1; // wrong: should be empty
    play[1]![0] = 2; // crossed, correct (empty in the solution)
    // [1][1] is ink in the solution but untouched: not marked, Check does not point at ink still to place
    expect(wrongCells(solution, play)).toEqual([[0, 1]]);
    play[1]![1] = 2; // crossed over ink: wrong
    expect(wrongCells(solution, play)).toEqual([
      [0, 1],
      [1, 1],
    ]);
    expect(inkOf(play)).toEqual([
      [true, true],
      [false, false],
    ]);
  });
});

describe('the desk around the mode', () => {
  it('appends nonogram last, so the 1-7 shortcuts keep their games and 8 opens it', () => {
    expect(DESK_MODES.map((m) => m.id).slice(0, 7)).toEqual([
      'lights-out',
      'alibi',
      'spectrum',
      'outcast',
      'chainlink',
      'impostor',
      'globeset',
    ]);
    expect(DESK_MODES[7]?.id).toBe('nonogram');
    expect(metricOf('nonogram')).toBe('time');
  });

  it('reads a stored result with safe defaults', () => {
    expect(hasNonogramResult({ rows: ['10', '01'], checked: true })).toBe(true);
    expect(hasNonogramResult({})).toBe(false);
    expect(hasNonogramResult(null)).toBe(false);
    expect(readNonogramResult({ rows: ['10', 3, '01'], checked: true })).toEqual({ rows: ['10', '01'], checked: true });
    expect(readNonogramResult('junk')).toEqual({ rows: [], checked: false });
  });

  it('shares the size and the time, never the picture', () => {
    const clean = generateNonogramShare(12, 10, 125, false);
    expect(clean).toBe('🔳 RMH Nonogram #12 — 10×10\n\n⏱️ 2:05\n\nhttps://rmhstudios.com/daily/nonogram');
    expect(generateNonogramShare(12, 15, 59, true)).toContain('⏱️ 0:59 (checked)');
    expect(clean).not.toMatch(/[█■▮]/);
  });
});
