import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { editDistance, SEARCH_TERMS, searchMatches, searchSchools, searchTier } from './school-search';

// The real registry (233 schools, their source aliases), so every case reads as the search box would.
const registry = (
  JSON.parse(readFileSync('data/medschools/schools.json', 'utf8')) as {
    schools: {
      slug: string;
      name: string;
      shortName: string;
      city: string;
      state: string;
      degree: string;
      aliases: { sourceKey: string }[];
    }[];
  }
).schools.map((s) => ({ ...s, terms: s.aliases.map((a) => a.sourceKey) }));
const find = (q: string) => searchSchools(registry, q).map((s) => s.slug);

describe('searchSchools over the registry (owner 2026-12-04: acronyms, and fuzzy over state and city)', () => {
  it.each([
    ['UCLA', 'university-of-california-los-angeles'],
    ['ucsf', 'university-of-california-san-francisco'],
    ['HMS', 'harvard'],
    ['harvard medical school', 'harvard'],
    ['JHU', 'johns-hopkins'],
    ['hopkins', 'johns-hopkins'],
    ['UNC', 'north-carolina'],
    ['UTSW', 'university-of-texas-southwestern'],
    ['WashU', 'washington-university-saint-louis'],
    ['UPenn', 'pennsylvania'],
    ['uchicago', 'chicago'],
    ['umich', 'michigan'],
    ['MSSM', 'mount-sinai'],
    ['mt sinai', 'mount-sinai'],
    ['WCM', 'cornell'],
    ['P&S', 'columbia'],
    ['YSM', 'yale'],
    ['OHSU', 'oregon-health-and-science'],
    ['UTMB', 'university-of-texas-medical-branch'],
    ['UAB', 'alabama'],
    ['TAMU', 'texas-a-m'],
    ['keck school', 'university-of-southern-california'],
    ['geffen', 'university-of-california-los-angeles'],
    ['duke nc', 'duke'],
    ['boston u', 'boston'],
    ['harvrd', 'harvard'],
    ['stanfrod', 'stanford'],
  ])('%s finds only %s', (q, slug) => {
    expect(find(q)).toEqual([slug]);
  });
  it('a medical-school acronym finds the schools whose initials it is', () => {
    expect(find('TUSM')).toEqual(expect.arrayContaining(['tufts', 'temple', 'tulane']));
    expect(find('DUSOM')).toContain('duke');
  });
  it('matches state codes and names, cities and the degree, in any order', () => {
    const ca = find('CA');
    expect(ca.length).toBeGreaterThan(10);
    expect(ca.every((slug) => registry.find((s) => s.slug === slug)!.state === 'CA')).toBe(true);
    expect(find('california')).toEqual(expect.arrayContaining(ca));
    expect(find('boston').sort()).toEqual(['boston', 'harvard', 'tufts']);
    expect(find('texas houston')).toContain('university-of-texas-houston');
    expect(find('houston texas')).toEqual(find('texas houston'));
    expect(find('st louis').sort()).toEqual(['saint-louis', 'washington-university-saint-louis']);
    const doTexas = find('texas DO');
    expect(doTexas.length).toBeGreaterThan(0);
    expect(doTexas.every((slug) => registry.find((s) => s.slug === slug)!.degree === 'DO')).toBe(true);
  });
  it('a typo widens the search only when nothing matches as typed', () => {
    expect(find('pittsburgh').sort()).toEqual(['duquesne-university-com', 'pittsburgh']);
    expect(find('pittsburg')).toContain('pittsburgh');
  });
  it('generic words alone or nonsense find nothing new; an empty search finds every school', () => {
    expect(find('zzzzqx')).toEqual([]);
    expect(find('([')).toEqual([]);
    expect(find('')).toHaveLength(registry.length);
  });
});

describe('searchTier', () => {
  const duke = { slug: 'duke', name: 'Duke University', shortName: 'Duke', city: 'Durham', state: 'NC', degree: 'MD' };
  it('ranks exact words, then starts of words, then typos', () => {
    expect(searchTier(duke, 'duke')).toBe(0);
    expect(searchTier(duke, 'du')).toBe(0); // Duke University's initials
    expect(searchTier(duke, 'dur')).toBe(1);
    expect(searchTier(duke, 'duk')).toBe(1);
    expect(searchTier(duke, 'durhm')).toBe(2);
    expect(searchTier(duke, 'keck')).toBeNull();
    expect(searchMatches(duke, 'north carolina durham')).toBe(true);
  });
  it('two letters are a word, a state or initials, never any name holding them', () => {
    expect(searchTier(duke, 'NC')).toBe(0);
    expect(searchTier(duke, 'MD')).toBe(0);
    expect(searchTier({ name: 'Albany Medical College', shortName: 'Albany', state: 'NY' }, 'ca')).toBeNull();
  });
});

describe('editDistance', () => {
  it('counts a swap of neighbours as one edit and stops past the limit', () => {
    expect(editDistance('stanfrod', 'stanford', 2)).toBe(1);
    expect(editDistance('harvrd', 'harvard', 1)).toBe(1);
    expect(editDistance('abc', 'xyz', 1)).toBe(2);
  });
});

describe('SEARCH_TERMS', () => {
  it('names only schools in the registry', () => {
    const slugs = new Set(registry.map((s) => s.slug));
    expect(Object.keys(SEARCH_TERMS).filter((k) => !slugs.has(k))).toEqual([]);
  });
});
