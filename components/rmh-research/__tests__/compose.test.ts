/**
 * The composer's parser. A misparse silently changes a researcher's results and their URL, so what it reads is
 * pinned here, and so is the round trip: every question's search is an address `parseResearchSearch` keeps whole, and
 * every search draws back as the conditions it was read from.
 */
import { describe, expect, it } from 'vitest';
import {
  compose,
  conditionsOf,
  dropCondition,
  filtersOf,
  mergeKept,
  prefixes,
  searchOf,
  splitQuery,
} from '@/lib/rmh-research/compose';
import { parseResearchSearch } from '@/lib/rmh-research/params';

describe('compose: what is read', () => {
  it('reads the prototype question into four conditions and the search they are', () => {
    const c = compose('crispr in medicine since 2020, open access');
    expect(c.search).toEqual({ q: 'crispr', field: 27, from: 2020, oa: '1' });
    expect(c.conditions.map((x) => x.kind)).toEqual(['about', 'field', 'years', 'oa']);
  });

  it('reads year phrases: since, after, before, until, in, ranges', () => {
    expect(compose('crispr since 2020').search).toEqual({ q: 'crispr', from: 2020 });
    expect(compose('crispr after 2020').search).toEqual({ q: 'crispr', from: 2021 });
    expect(compose('crispr before 2020').search).toEqual({ q: 'crispr', to: 2019 });
    expect(compose('crispr until 2020').search).toEqual({ q: 'crispr', to: 2020 });
    expect(compose('crispr in 2020').search).toEqual({ q: 'crispr', from: 2020, to: 2020 });
    expect(compose('crispr 2020 to 2026').search).toEqual({ q: 'crispr', from: 2020, to: 2026 });
    expect(compose('crispr 2020-2026').search).toEqual({ q: 'crispr', from: 2020, to: 2026 });
    expect(compose('crispr 2020–2026').search).toEqual({ q: 'crispr', from: 2020, to: 2026 });
    expect(compose('crispr from 2020 to 2026').search).toEqual({ q: 'crispr', from: 2020, to: 2026 });
    expect(compose('crispr between 2020 and 2026').search).toEqual({ q: 'crispr', from: 2020, to: 2026 });
    expect(compose('crispr 2026 to 2020').search).toEqual({ q: 'crispr', from: 2020, to: 2026 });
  });

  it('keeps a bare year in the words: only a range or a year word makes a year condition', () => {
    expect(compose('COVID 2020 vaccines').search).toEqual({ q: 'COVID 2020 vaccines' });
    expect(compose('Windows 2000').search).toEqual({ q: 'Windows 2000' });
  });

  it('reads Eastern Arabic digits and Arabic range words', () => {
    expect(compose('crispr ٢٠٢٠ إلى ٢٠٢٦').search).toEqual({ q: 'crispr', from: 2020, to: 2026 });
    expect(compose('crispr 2020-2026').conditions).toContainEqual({ kind: 'years', from: 2020, to: 2026 });
  });

  it('reads a field only after "in", in English and in the words it is given', () => {
    expect(compose('stem cells in Computer Science').search).toEqual({ q: 'stem cells', field: 17 });
    expect(compose('graphs in social sciences').search).toEqual({ q: 'graphs', field: 33 });
    // "medicine" with no "in" is a word of the topic
    expect(compose('regenerative medicine').search).toEqual({ q: 'regenerative medicine' });
    expect(compose('Krebs في الطب', { fields: { 27: 'الطب' } }).search).toEqual({ q: 'Krebs', field: 27 });
    expect(compose('im Medizin', { fields: { 27: 'Medizin' } }).search).toEqual({ q: 'im Medizin' });
  });

  it('reads NOT as the form the indexes take, and leaves a lone negation as words', () => {
    expect(compose('crispr not mouse').search).toEqual({ q: 'crispr NOT mouse' });
    expect(compose('crispr without mouse').search).toEqual({ q: 'crispr NOT mouse' });
    expect(compose('crispr -mouse -rat').search).toEqual({ q: 'crispr NOT mouse NOT rat' });
    expect(compose('crispr not "mouse model"').search).toEqual({ q: 'crispr NOT "mouse model"' });
    expect(compose('not mouse').search).toEqual({ q: 'not mouse' });
    // "not open access" is a thing the API cannot filter: the words stay words
    expect(compose('crispr not open access').search).toEqual({ q: 'crispr not', oa: '1' });
  });

  it('sets the order from order words and draws no condition for them', () => {
    const c = compose('crispr most cited in medicine');
    expect(c.search).toEqual({ q: 'crispr', field: 27, sort: 'cited' });
    expect(c.sort).toBe('cited');
    expect(c.conditions.map((x) => x.kind)).toEqual(['about', 'field']);
    expect(compose('crispr newest').search).toEqual({ q: 'crispr', sort: 'newest' });
  });

  it('opens an identifier and reads nothing else in it', () => {
    for (const id of ['10.1038/nature14539', 'arXiv:1706.03762', 'PMID 32015507', 'W2626778328', '0000-0001-9161-999X']) {
      const c = compose(id);
      expect(c.identifier).not.toBeNull();
      expect(c.conditions).toEqual([]);
      expect(c.search).toEqual({ q: id });
    }
  });

  it('passes a question through untouched when nothing is read in it', () => {
    expect(compose('  CRISPR,   base editing ').search).toEqual({ q: 'CRISPR,   base editing' });
    expect(compose('single-cell atlas of the human retina').conditions).toEqual([{ kind: 'about', text: 'single-cell atlas of the human retina' }]);
  });

  it("passes the reader's own index syntax through as typed", () => {
    for (const q of ['crispr AND (cas9 OR cas12) in medicine', 'cancer[title] since 2020', '"base editing" OR "prime editing"']) {
      const c = compose(q);
      expect(c.passthrough).toBe(true);
      expect(c.search).toEqual({ q });
    }
  });

  it('keeps the first of a repeated condition and leaves the second in the words', () => {
    expect(compose('crispr in medicine in nursing').search).toEqual({ q: 'crispr in nursing', field: 27 });
    expect(compose('crispr since 2015 before 2020').search).toEqual({ q: 'crispr', from: 2015, to: 2019 });
  });

  it('refuses a year outside 1500 to 2100 as a year', () => {
    expect(compose('crispr since 1200').search).toEqual({ q: 'crispr since 1200' });
    expect(compose('crispr since 2300').search).toEqual({ q: 'crispr since 2300' });
  });

  it('caps the words at 300 characters', () => {
    const c = compose(`${'a'.repeat(400)} open access`);
    expect(c.search.q).toHaveLength(300);
  });
});

describe('compose: the round trip with the address', () => {
  const questions = [
    'crispr in medicine since 2020, open access',
    'crispr not mouse in medicine 2015-2020',
    'transformer attention most cited',
    'deep learning before 2012',
    'graphs in social sciences newest open access',
    'single-cell atlas of the human retina',
    'crispr AND cas9',
    '10.1038/nature14539',
    'not mouse',
    'in medicine',
    '',
    '   ',
  ];

  it.each(questions)('the search of %j is an address parseResearchSearch keeps whole', (question) => {
    const { search } = compose(question);
    expect(parseResearchSearch({ ...search })).toEqual(search);
  });

  it.each(questions)('the conditions of %j are the search they were read from', (question) => {
    const { search, conditions, identifier } = compose(question);
    // an identifier opens its object and has no conditions
    if (identifier) return expect(conditions).toEqual([]);
    const { sort: _sort, ...filters } = search;
    expect(searchOf(conditions)).toEqual(filters);
    expect(conditionsOf(search)).toEqual(conditions);
  });

  it('writing a search out and reading it again changes nothing', () => {
    for (const q of questions) {
      const once = compose(q).search;
      const again = compose(once.q ?? '').search;
      // reading the words alone gives the words back; the filters travel in the address
      expect(again.q).toBe(once.q);
    }
  });
});

describe('compose: conditions of an address', () => {
  it('draws a search as about, field, years, open access and then not, in that order', () => {
    expect(conditionsOf({ q: 'crispr NOT mouse', oa: '1', from: 2020, field: 27 })).toEqual([
      { kind: 'about', text: 'crispr' },
      { kind: 'field', field: 27 },
      { kind: 'years', from: 2020, to: null },
      { kind: 'oa' },
      { kind: 'not', text: 'mouse' },
    ]);
  });

  it('keeps an operator query as its words', () => {
    expect(splitQuery('a NOT b AND c')).toEqual({ about: 'a NOT b AND c', nots: [] });
    expect(splitQuery('NOT b')).toEqual({ about: 'NOT b', nots: [] });
    expect(splitQuery('a NOT "b c" NOT d')).toEqual({ about: 'a', nots: ['"b c"', 'd'] });
  });

  it('drops one condition and resets the page', () => {
    const s = { q: 'crispr NOT mouse', field: 27, from: 2020, oa: '1' as const, page: 3, sort: 'cited' as const };
    expect(dropCondition(s, { kind: 'field', field: 27 })).toEqual({ q: 'crispr NOT mouse', from: 2020, oa: '1', sort: 'cited' });
    expect(dropCondition(s, { kind: 'years', from: 2020, to: null })).toEqual({ q: 'crispr NOT mouse', field: 27, oa: '1', sort: 'cited' });
    expect(dropCondition(s, { kind: 'oa' }).oa).toBeUndefined();
    expect(dropCondition(s, { kind: 'not', text: 'mouse' }).q).toBe('crispr');
    expect(dropCondition(s, { kind: 'about', text: 'crispr' }).q).toBeUndefined();
  });

  it('asks each count for the conditions before it, in the order drawn', () => {
    const conditions = conditionsOf({ q: 'crispr', field: 27, from: 2020, oa: '1' });
    expect(prefixes(conditions).map((p) => filtersOf(p))).toEqual([
      { q: 'crispr' },
      { q: 'crispr', field: 27 },
      { q: 'crispr', field: 27, from: 2020 },
      { q: 'crispr', field: 27, from: 2020, oa: '1' },
    ]);
  });

  it('lets what is typed win over the filters kept', () => {
    expect(mergeKept({ q: 'a', field: 17 }, { field: 27, from: 2010, oa: '1' })).toEqual({ q: 'a', field: 17, from: 2010, oa: '1' });
    expect(mergeKept({ q: 'a', to: 2015 }, { from: 2010 })).toEqual({ q: 'a', to: 2015 });
  });
});
