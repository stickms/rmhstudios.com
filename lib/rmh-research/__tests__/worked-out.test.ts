import { describe, expect, it } from 'vitest';
import { timeRows, workedOut } from '../worked-out';

describe('workedOut', () => {
  it('finds citing works dated before the paper and references dated after it', () => {
    const f = workedOut({
      year: 2017,
      citing: [
        { year: 2012, count: 1 },
        { year: 2016, count: 6 },
        { year: 2017, count: 55 },
        { year: 2020, count: 400 },
      ],
      references: [
        { year: 2014, count: 10 },
        { year: 2018, count: 3 },
        { year: 2025, count: 2 },
      ],
      witnesses: [],
    });
    expect(f).toEqual([
      { kind: 'citing-before', count: 7, from: 2012, to: 2016, year: 2017 },
      { kind: 'references-after', count: 5, total: 15, latest: 2025, year: 2017 },
    ]);
  });

  it('works out the spread between the witnesses that were read', () => {
    const f = workedOut({
      year: null,
      citing: null,
      references: null,
      witnesses: [
        { siglum: 'A', value: 132_066 },
        { siglum: 'B', value: 128_188 },
        { siglum: 'C', value: null },
      ],
    });
    expect(f).toEqual([{ kind: 'spread', spread: 3878, high: 'A', low: 'B' }]);
  });

  it('says nothing when everything agrees or is not counted', () => {
    expect(workedOut({ year: 2020, citing: [{ year: 2021, count: 3 }], references: [], witnesses: [{ siglum: 'A', value: 3 }, { siglum: 'B', value: 3 }] })).toEqual([]);
    expect(workedOut({ year: 2020, citing: null, references: null, witnesses: [] })).toEqual([]);
  });
});

describe('timeRows', () => {
  it('merges both lists by year, oldest first', () => {
    expect(timeRows([{ year: 2020, count: 4 }], [{ year: 2018, count: 2 }, { year: 2020, count: 1 }])).toEqual([
      { year: 2018, references: 2, citing: 0 },
      { year: 2020, references: 1, citing: 4 },
    ]);
  });
});
