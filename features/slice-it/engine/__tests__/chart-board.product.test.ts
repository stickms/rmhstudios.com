/**
 * A chart's board (sprint 17 03), pure product logic: the tie-break order, one best run per player, a place counted
 * after exclusions, and the client's drop-and-renumber of the rows a viewer must not see.
 */
import { describe, expect, it } from 'vitest';
import { bestPerPlayer, compareRuns, dropAndRenumber, placeOf, type RankableRun } from '../chart-board';

const run = (id: string, userId: string, score: number, accuracy = 0.9, createdAt = 1000): RankableRun => ({
  id,
  userId,
  score,
  accuracy,
  createdAt,
});

describe('compareRuns', () => {
  it('ranks a higher score first', () => {
    expect(compareRuns(run('1', 'a', 900), run('2', 'b', 800))).toBeLessThan(0);
  });

  it('breaks a score tie on accuracy', () => {
    expect(compareRuns(run('1', 'a', 900, 0.8), run('2', 'b', 900, 0.95))).toBeGreaterThan(0);
  });

  it('then on the earlier run', () => {
    expect(compareRuns(run('1', 'a', 900, 0.9, 5), run('2', 'b', 900, 0.9, 9))).toBeLessThan(0);
  });

  it('then on the lower run id, compared as numbers and not as text', () => {
    expect(compareRuns(run('9', 'a', 900), run('10', 'b', 900))).toBeLessThan(0);
    expect(compareRuns(run('10', 'a', 900), run('10', 'a', 900))).toBe(0);
  });
});

describe('bestPerPlayer', () => {
  it('keeps each player’s best and sorts best first', () => {
    const rows = bestPerPlayer([
      run('1', 'a', 500),
      run('2', 'a', 900),
      run('3', 'b', 900, 0.99),
      run('4', 'c', 100),
      run('5', 'b', 200),
    ]);
    expect(rows.map((r) => [r.userId, r.score])).toEqual([
      ['b', 900],
      ['a', 900],
      ['c', 100],
    ]);
  });

  it('is empty for no runs', () => {
    expect(bestPerPlayer([])).toEqual([]);
  });
});

describe('placeOf', () => {
  const others = [run('1', 'a', 900), run('2', 'a', 300), run('3', 'b', 800), run('4', 'c', 700)];

  it('is one more than the players whose best beats it', () => {
    expect(placeOf(run('9', 'me', 750), others, new Set())).toBe(3);
  });

  it('does not count excluded players, and counts a player once however many runs they have', () => {
    expect(placeOf(run('9', 'me', 750), others, new Set(['a']))).toBe(2);
    expect(placeOf(run('9', 'me', 250), others, new Set())).toBe(4);
  });

  it('never counts the viewer’s own other runs', () => {
    expect(placeOf(run('9', 'me', 750), [...others, run('8', 'me', 1000)], new Set())).toBe(3);
  });

  it('puts the viewer first when nobody beats them', () => {
    expect(placeOf(run('9', 'me', 5000), others, new Set())).toBe(1);
  });
});

describe('dropAndRenumber', () => {
  const entry = (place: number, userId: string, handle: string | null) => ({ place, userId, handle });
  const rows = [entry(1, 'a', 'ann'), entry(2, 'b', null), entry(3, 'c', 'cy'), entry(4, 'd', 'dee')];

  it('drops by handle and by id, and closes the places up', () => {
    expect(dropAndRenumber(rows, { handles: ['ann'], userIds: ['b'] })).toEqual([
      entry(1, 'c', 'cy'),
      entry(2, 'd', 'dee'),
    ]);
  });

  it('changes nothing when nothing is hidden', () => {
    expect(dropAndRenumber(rows, { handles: [], userIds: [] })).toEqual(rows);
  });

  it('does not treat a missing handle as a match', () => {
    expect(dropAndRenumber(rows, { handles: ['null'], userIds: [] })).toHaveLength(4);
  });
});
