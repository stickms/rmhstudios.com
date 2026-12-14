import { describe, expect, it } from 'vitest';
import { europepmcQuery } from '../clients/europepmc.server';
import { pubmedTerm } from '../pubmed.server';
import { groupSafe, parseQueryTerms, queryKey, stem } from '../search/query';

describe('parseQueryTerms', () => {
  it('keeps quoted phrases and their words as terms', () => {
    const p = parseQueryTerms('"dark matter" halo');
    expect(p.phrases).toEqual(['dark matter']);
    expect(p.terms).toEqual(['dark', 'matter', 'halo']);
  });
  it('drops stopwords and one-character terms, folds case and diacritics', () => {
    expect(parseQueryTerms('The Effect of a Café on X').terms).toEqual(['effect', 'cafe']);
  });
  it('splits hyphenated words into both parts', () => {
    expect(parseQueryTerms('cross-linking').terms).toEqual(['cross', 'linking']);
  });
  it('keeps at most 8 terms', () => {
    expect(parseQueryTerms('one two three four five six seven eight nine ten').terms).toHaveLength(8);
  });
  it('notices operators and field tags', () => {
    expect(parseQueryTerms('crispr AND zebrafish').operators).toBe(true);
    expect(parseQueryTerms('crispr[ti]').operators).toBe(true);
    expect(parseQueryTerms('crispr and zebrafish').operators).toBe(false);
    expect(parseQueryTerms('crispr AND zebrafish').terms).toEqual(['crispr', 'zebrafish']);
  });
});

describe('stem', () => {
  it('stems only for matching', () => {
    expect(stem('studies')).toBe('study');
    expect(stem('models')).toBe('model');
    expect(stem('running')).toBe('runn');
    expect(stem('gas')).toBe('gas');
  });
});

describe('queryKey', () => {
  it('folds case and whitespace, except with operators', () => {
    expect(queryKey('  CRISPR   Cas9 ')).toBe('crispr cas9');
    expect(queryKey('CRISPR AND Cas9')).toBe('CRISPR AND Cas9');
  });
});

describe('groupSafe', () => {
  it('keeps a query from closing the group its index filters follow', () => {
    expect(groupSafe('crispr) OR (cancer')).toBe('crispr OR (cancer)');
    expect(groupSafe('(a OR b) AND c')).toBe('(a OR b) AND c');
    expect(groupSafe('((a')).toBe('((a))');
    expect(groupSafe('"open (quote')).toBe('open (quote)');
    expect(groupSafe('"a ) b" c')).toBe('"a ) b" c');
  });
  it('is what PubMed and Europe PMC receive ahead of their filters', () => {
    expect(europepmcQuery({ q: 'crispr) OR (cancer', from: null, to: null, type: 'any', oaOnly: true })).toBe('(crispr OR (cancer)) AND OPEN_ACCESS:y');
    expect(pubmedTerm({ q: 'x) OR (y', from: 2020, to: null, type: 'any', oaOnly: false })).toBe('(x OR (y)) AND 2020:3000[dp]');
  });
});

