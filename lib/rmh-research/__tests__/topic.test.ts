/**
 * F8, papers on a topic: the exact rule and the list call's shape, on OpenAlex's real autocomplete answers for
 * "medieval trade" (keywords and topics), "constitutional review" (keywords) and "judicial review" (topics).
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  citesSaved,
  classifyMatches,
  MAX_PICKS,
  narrowDrop,
  normaliseQuery,
  parsePicks,
  picksKey,
  worksFilter,
  worksSort,
  words,
  type RawAutocomplete,
} from '../cosci/topic';

const ac = (name: string) => JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', name), 'utf8')).results as RawAutocomplete[];

describe('the exact rule', () => {
  it('matches "medieval trade" to the keyword OpenAlex displays as "medieval commerce", by its slug, and says so', () => {
    const m = classifyMatches('medieval trade', ac('oa-ac-keywords-medtrade.json'), ac('oa-ac-topics-medievaltrade.json'));
    expect(m.exact[0]).toEqual({ kind: 'keyword', id: 'medieval-trade', name: 'medieval commerce', alias: 'medieval trade', works: 11604, exact: true });
    // A keyword named with both words needs no alias.
    expect(m.exact.find((x) => x.id === 'late-medieval-trade')).toMatchObject({ name: 'late medieval trade', alias: null });
    // "medieval fairs" carries both words only in a short hint ("medieval trade fairs"): exact, under that hint.
    expect(m.exact.find((x) => x.id === 'medieval-fairs')).toMatchObject({ alias: 'medieval trade fairs' });
    expect(m.exact.every((x) => x.kind === 'keyword')).toBe(true);
  });

  it('matches "constitutional review" to the keyword of that name', () => {
    const m = classifyMatches('constitutional review', ac('oa-ac-keywords-constlaw.json'), []);
    expect(m.exact[0]).toMatchObject({ id: 'constitutional-review', name: 'constitutional review', alias: null, works: 70686 });
  });

  it('offers topics not named with every word as nearest only, at most five, even when a long hint mentions them', () => {
    const m = classifyMatches('judicial review', [], ac('oa-ac-topics-judicialreview.json'));
    expect(m.exact).toEqual([]);
    expect(m.nearest).toHaveLength(5);
    expect(m.nearest[0]).toMatchObject({ kind: 'topic', id: 'T12986', name: 'Administrative Law and Governance', exact: false });
    // T13710's hint speaks of "judicial review" but is a description, not a name.
    expect(m.nearest.map((x) => x.id)).toContain('T13710');
  });

  it('folds case and accents, and treats punctuation as a break', () => {
    expect(words('Économie  du Moyen-Âge')).toEqual(['economie', 'du', 'moyen', 'age']);
    const m = classifyMatches('MÉDIÉVAL Trade', ac('oa-ac-keywords-medtrade.json'), []);
    expect(m.exact[0]!.id).toBe('medieval-trade');
  });

  it('normalises the words and refuses anything outside 2 to 120 characters', () => {
    expect(normaliseQuery('  medieval　　trade ')).toEqual({ text: 'medieval trade', key: 'medieval trade' });
    expect(normaliseQuery('a')).toBeNull();
    expect(normaliseQuery('x'.repeat(121))).toBeNull();
  });
});

describe('picks', () => {
  it('accepts up to three topic ids and keyword slugs, once each', () => {
    expect(parsePicks('T10682,medieval-trade,T10682')).toEqual([
      { kind: 'topic', id: 'T10682' },
      { kind: 'keyword', id: 'medieval-trade' },
    ]);
    expect(parsePicks(undefined)).toEqual([]);
  });

  it('refuses anything that is neither, and more than three', () => {
    expect(parsePicks('T1,../works')).toBeNull();
    expect(parsePicks('Medieval-Trade')).toBeNull();
    expect(parsePicks(Array.from({ length: MAX_PICKS + 1 }, (_, i) => `T${i + 1}`).join(','))).toBeNull();
  });

  it('names a set of picks the same whatever their order', () => {
    expect(picksKey([{ kind: 'keyword', id: 'b' }, { kind: 'topic', id: 'T1' }])).toBe(picksKey([{ kind: 'topic', id: 'T1' }, { kind: 'keyword', id: 'b' }]));
  });
});

describe('the list call', () => {
  it('ANDs the picks with commas and leaves out paratext', () => {
    expect(worksFilter([{ kind: 'keyword', id: 'short-sleep-duration' }, { kind: 'keyword', id: 'appetite' }], 'cited', '2026-12-14')).toBe(
      'keywords.id:short-sleep-duration,keywords.id:appetite,is_paratext:false',
    );
    expect(worksSort('cited')).toBe('cited_by_count:desc');
  });

  it('keeps papers dated ahead out of "newest"', () => {
    expect(worksFilter([{ kind: 'topic', id: 'T10682' }], 'newest', '2026-12-14')).toBe('topics.id:T10682,is_paratext:false,to_publication_date:2026-12-14');
    expect(worksSort('newest')).toBe('publication_date:desc');
  });

  it('offers to drop the pick with the most papers when two or more leave fewer than five', () => {
    const a = { id: 'a', works: 900 };
    const b = { id: 'b', works: 70686 };
    expect(narrowDrop([a, b], 3)).toBe(b);
    expect(narrowDrop([a, b], 5)).toBeNull();
    expect(narrowDrop([b], 0)).toBeNull();
  });

  it("counts the member's saved papers a row cites, once each", () => {
    expect(citesSaved(['W1', 'W2', 'W2', 'W9'], new Set(['W2', 'W9', 'W7']))).toBe(2);
  });
});
