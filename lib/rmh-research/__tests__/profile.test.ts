/**
 * Profile facts: the field mix is summed over topic counts (not works), the spread is 0 for one field and 1 for an
 * even split, year runs collapse, and the empty cases say nothing. The author mapping carries affiliations with their
 * years and the claim. The fixture is Avner Greif's real OpenAlex record (fixtures/CREDITS.md).
 */
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { careerSpan, fieldMix, runsText, spread, yearRuns } from '@/lib/rmh-research/profile';
import { toResearcher } from '@/lib/rmh-research/scholar/openalex.server';

const greif = JSON.parse(readFileSync(new URL('./fixtures/oa-author-greif.json', import.meta.url), 'utf8')) as Parameters<typeof toResearcher>[0];
const person = toResearcher(greif);

describe('fieldMix', () => {
  it('sums Greif’s topic counts per field: economics 239 of 310, social sciences 71', () => {
    const mix = fieldMix(person.topics);
    expect(mix.map((m) => [m.fieldId, m.count, Math.round(m.share * 100)])).toEqual([
      [20, 239, 77],
      [33, 71, 23],
    ]);
    expect(mix[0]!.domainId).toBe(2);
  });

  it('leaves out topics with no field or no count, and is empty for none', () => {
    expect(fieldMix([{ count: 4, field: null }, { count: 0, field: { id: 20, name: 'Economics' } }])).toEqual([]);
    expect(fieldMix([])).toEqual([]);
  });
});

describe('spread', () => {
  const row = (fieldId: number, share: number) => ({ fieldId, name: '', domainId: null, count: share * 100, share });
  it('is 0 for one field and 1 for an even split', () => {
    expect(spread([row(20, 1)])).toEqual({ fields: 1, entropy: 0 });
    expect(spread([row(20, 0.5), row(33, 0.5)]).entropy).toBeCloseTo(1, 10);
    expect(spread([row(1, 1 / 3), row(2, 1 / 3), row(3, 1 / 3)]).entropy).toBeCloseTo(1, 10);
    expect(spread([])).toEqual({ fields: 0, entropy: 0 });
  });

  it('puts Greif’s 77/23 split between the two', () => {
    const e = spread(fieldMix(person.topics)).entropy;
    expect(e).toBeGreaterThan(0.7);
    expect(e).toBeLessThan(0.8);
  });
});

describe('years', () => {
  it('collapses runs', () => {
    expect(yearRuns([1991, 1989, 1990, 2030, 1990])).toEqual([
      { from: 1989, to: 1991 },
      { from: 2030, to: 2030 },
    ]);
    expect(runsText(yearRuns([1998, 2004, 2008, 2010, 2011, 2012, 2013]))).toBe('1998, 2004, 2008, 2010–2013');
    expect(yearRuns([])).toEqual([]);
  });

  it('spans the years with at least one work', () => {
    expect(careerSpan(person.worksByYear)).toEqual({ from: 1989, to: 2026 });
    expect(careerSpan([{ year: 2001, count: 0 }])).toBeNull();
    expect(careerSpan([])).toBeNull();
  });
});

describe('toResearcher (profile fields)', () => {
  it('carries affiliations with their years, most recent first, and the claim', () => {
    expect(person.claimed).toBe(false);
    expect(person.affiliations!.length).toBe(8);
    // Stanford's latest year (2026) is the most recent, so it leads; CIFAR (latest 2025) follows
    expect(person.affiliations![0]!.institution.name).toBe('Stanford University');
    const cifar = person.affiliations![1]!;
    expect(cifar.institution.name).toBe('Canadian Institute for Advanced Research');
    expect(cifar.institution.ror).toBe('01sdtdd95');
    expect(cifar.years).toEqual([2025, 2024, 2020, 2016, 2015, 2013, 2012, 2011, 2010, 2008, 2004, 1998]);
    for (let i = 1; i < person.affiliations!.length; i++) {
      expect((person.affiliations![i - 1]!.years[0] ?? 0) >= (person.affiliations![i]!.years[0] ?? 0)).toBe(true);
    }
  });

  it('keeps every topic with its subfield', () => {
    expect(person.topics).toHaveLength(5);
    expect(person.topics[2]).toMatchObject({ count: 71, subfield: 'Development', field: { id: 33 } });
  });

  it('reads a claimed profile and no affiliations', () => {
    const p = toResearcher({ id: 'https://openalex.org/A1', is_claimed: true });
    expect(p.claimed).toBe(true);
    expect(p.affiliations).toEqual([]);
  });
});
