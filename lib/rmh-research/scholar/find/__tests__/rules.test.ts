/**
 * The rule parser and the name matchers of the understood search. These decide, without a model and without a
 * request, which words become filters on a public endpoint, so a wrong reading here changes what every reader finds.
 */
import { describe, expect, it } from 'vitest';
import { institutionMatch, pickInstitution, pickPerson, personMatch, spelledLike, spellingProbes } from '../match';
import { labSplits, parseRules, topicOf, type SpanKind } from '../rules';

const NOW = new Date('2026-12-17T00:00:00Z');
const read = (q: string) => {
  const r = parseRules(q, NOW);
  return { ...r, topic: topicOf(q, r.spans) };
};
const CONSTRAINTS = new Set<SpanKind>(['years', 'sort', 'oa', 'type', 'field', 'noise']);

describe('parseRules: constraints', () => {
  it('reads years in every form, and takes the words out of the topic', () => {
    expect(read('crispr since 2020')).toMatchObject({ years: { from: 2020, to: null }, topic: 'crispr' });
    expect(read('crispr after 2020').years).toEqual({ from: 2021, to: null });
    expect(read('crispr before 2010').years).toEqual({ from: null, to: 2009 });
    expect(read('crispr 2015-2020').years).toEqual({ from: 2015, to: 2020 });
    expect(read('crispr between 2015 and 2020')).toMatchObject({ years: { from: 2015, to: 2020 }, topic: 'crispr' });
    expect(read('crispr in 2021').years).toEqual({ from: 2021, to: 2021 });
    expect(read('gene therapy in the last five years')).toMatchObject({ years: { from: 2021, to: null }, topic: 'gene therapy' });
    expect(read('gene therapy past decade').years).toEqual({ from: 2016, to: null });
  });

  it('leaves a bare year and a reversed range alone', () => {
    expect(read('covid 2019')).toMatchObject({ years: { from: null, to: null }, topic: 'covid 2019' });
    expect(read('crispr 2020-2015').years).toEqual({ from: null, to: null });
  });

  it('reads order, open access and type together', () => {
    const r = read('most cited open access reviews on CRISPR since 2020');
    expect(r).toMatchObject({ sort: 'cited', openAccess: true, type: 'review', years: { from: 2020, to: null }, topic: 'CRISPR' });
    expect(read('latest preprints on protein folding')).toMatchObject({ sort: 'newest', type: 'preprint', topic: 'protein folding' });
    expect(read('free to read datasets about sea ice')).toMatchObject({ openAccess: true, type: 'dataset', topic: 'sea ice' });
  });

  it('does not take a type out of a phrase that only contains its word', () => {
    expect(read('peer review bias').type).toBeNull();
    expect(read('software engineering practices').type).toBeNull();
    expect(read('dataset shift in machine learning').type).toBeNull();
  });

  it('reads a field only after "in"', () => {
    expect(read('machine learning in medicine')).toMatchObject({ field: 27, topic: 'machine learning' });
    expect(read('deep learning in the field of chemical engineering').field).toBe(15);
    expect(read('medicine shortages').field).toBeNull();
  });

  it('interprets nothing in a query that uses search syntax', () => {
    for (const q of ['crispr AND cancer since 2020', '"gene drive" reviews', 'doudna[au]', '(crispr) lab']) {
      const r = read(q);
      expect(r.literal).toBe(true);
      expect(r.spans).toEqual([]);
      expect(r.topic).toBe(q);
    }
  });

  it('returns a query with nothing to read exactly as typed', () => {
    expect(read('  transformer attention mechanisms ').topic).toBe('transformer attention mechanisms');
    expect(read('the role of the gut microbiome').topic).toBe('the role of the gut microbiome');
  });
});

describe('parseRules: names are cued, never judged', () => {
  it('finds the words before "lab"', () => {
    expect(read('johns hopkins kachibatola lab').lab).toEqual({ before: ['johns', 'hopkins', 'kachibatola'] });
    expect(read('the Doudna lab').lab).toEqual({ before: ['Doudna'] });
    expect(read("Jennifer Doudna's lab crispr").lab).toEqual({ before: ['Jennifer', 'Doudna'] });
    expect(read('doudna research group').lab).toEqual({ before: ['doudna'] });
    expect(read('lab of Jennifer Doudna')).toMatchObject({ lab: null, person: { text: 'Jennifer Doudna', strong: true, head: true } });
  });

  it('does not read a lab into "wet lab", "national laboratory", "lab on a chip" or "control group"', () => {
    for (const q of ['wet lab automation', 'lawrence berkeley national laboratory', 'lab on a chip', 'control group bias', 'lab safety']) {
      const r = read(q);
      expect(r.lab, q).toBeNull();
      expect(r.person, q).toBeNull();
    }
  });

  it('marks "by", "at" and "from" as weak cues', () => {
    expect(read('crispr by jennifer doudna')).toMatchObject({ person: { text: 'jennifer doudna', strong: false, head: false } });
    expect(read('crispr at stanford since 2020')).toMatchObject({ institution: { text: 'stanford', strong: false }, years: { from: 2020, to: null } });
    expect(read('papers from MIT on robotics')).toMatchObject({ institution: { text: 'MIT', strong: false } });
    expect(read('reviews published in Nature')).toMatchObject({ venue: { text: 'Nature' }, type: 'review' });
  });

  it('puts the words of a cue that was not confirmed back into the topic', () => {
    const q = 'step by step guide since 2020';
    const r = parseRules(q, NOW);
    expect(r.person?.text).toBe('step guide');
    // The resolver cuts only the constraint spans when the index does not know "step guide".
    expect(topicOf(q, r.spans, CONSTRAINTS)).toBe('step by step guide');
  });
});

describe('labSplits', () => {
  it('tries the longest institution first, then names with no institution', () => {
    expect(labSplits(['johns', 'hopkins', 'kachibatola'])).toEqual([
      { institution: 'johns hopkins', person: 'kachibatola', rest: '' },
      { institution: 'johns', person: 'hopkins kachibatola', rest: '' },
      { institution: null, person: 'johns hopkins kachibatola', rest: '' },
      { institution: null, person: 'hopkins kachibatola', rest: 'johns' },
      { institution: null, person: 'kachibatola', rest: 'johns hopkins' },
    ]);
    expect(labSplits(['doudna'])).toEqual([{ institution: null, person: 'doudna', rest: '' }]);
  });
});

describe('name matching', () => {
  it('matches an institution whole, by its initials, or in part', () => {
    expect(institutionMatch('johns hopkins', 'Johns Hopkins University')).toBe('exact');
    expect(institutionMatch('mit', 'Massachusetts Institute of Technology')).toBe('exact');
    expect(institutionMatch('ucla', 'University of California, Los Angeles')).toBe('exact');
    expect(institutionMatch('berkeley', 'University of California, Berkeley')).toBe('partial');
    expect(institutionMatch('climate change', 'Environment and Climate Change Canada')).toBe('partial');
    expect(institutionMatch('cancer', 'Cancer Research UK')).toBe('partial');
    expect(institutionMatch('crispr', 'Johns Hopkins University')).toBeNull();
  });

  it('offers words nobody cued only when they name the institution whole', () => {
    const hits = [{ id: 'I1', name: 'Environment and Climate Change Canada', hint: null, works: 9 }];
    expect(pickInstitution('climate change', hits, 'exact')).toBeNull();
    expect(pickInstitution('climate change', hits, 'partial')?.id).toBe('I1');
  });

  it('accepts one researcher, or one far ahead of the rest, and offers the others', () => {
    const p = (id: string, name: string, works: number) => ({ id, name, hint: null, works, citations: works * 10 });
    expect(personMatch('j doudna', 'Jennifer A. Doudna')).toBe(true);
    expect(personMatch('wet', 'Wetherby Jones')).toBe(false);
    expect(pickPerson('doudna', [p('A1', 'Jennifer A. Doudna', 746), p('A2', 'Andrew H. Doudna Cate', 19)])).toMatchObject({ status: 'one', person: { id: 'A1' } });
    expect(pickPerson('wei zhang', [p('A1', 'Wei Zhang', 900), p('A2', 'Wei Zhang', 700)])).toMatchObject({ status: 'several' });
    expect(pickPerson('kachibatola', [p('A1', 'M. Kachi', 5)])).toEqual({ status: 'none' });
  });

  it('finds near spellings only for a name it was asked about', () => {
    expect(spellingProbes('kachibatola')).toEqual(['kachibato', 'kachiba', 'kachi']);
    expect(spelledLike('kachibatola', 'Ravi Kachibatla')).toBe(true);
    expect(spelledLike('kachibatola', 'Shu Kachi')).toBe(false);
    expect(spelledLike('doudna', 'Jennifer Doudna')).toBe(false);
  });
});
