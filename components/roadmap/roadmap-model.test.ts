import { describe, expect, it } from 'vitest';
import { COMMITTED_YEARS, eraKindFor } from './roadmap-model';
import { roadmap } from './roadmap-data';

describe('roadmap model', () => {
  it('marks the committed eras apart from the aspirational ones', () => {
    for (const y of COMMITTED_YEARS) expect(eraKindFor(y)).toBe('committed');
    expect(eraKindFor('Years 6–7')).toBe('aspirational');
  });
  it('keeps the chronology whole and ordered', () => {
    expect(roadmap).toHaveLength(31);
    expect(roadmap[0]?.year).toBe('Year 1');
    expect(roadmap.at(-1)?.year).toBe('Years 751–1,000');
    for (const y of COMMITTED_YEARS) expect(roadmap.some((s) => s.year === y)).toBe(true);
  });
});
