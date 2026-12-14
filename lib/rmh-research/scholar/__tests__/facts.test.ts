import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({ getResearcher: vi.fn(), wikidataFacts: vi.fn(), rorOrganization: vi.fn() }));
vi.mock('../openalex.server', () => ({ getResearcher: m.getResearcher }));
vi.mock('../clients/wikidata.server', async (importActual) => ({
  ...(await importActual<typeof import('../clients/wikidata.server')>()),
  wikidataFacts: m.wikidataFacts,
}));
vi.mock('../clients/ror.server', async (importActual) => ({
  ...(await importActual<typeof import('../clients/ror.server')>()),
  rorOrganization: m.rorOrganization,
}));

import { toFactsInstitution } from '../clients/ror.server';
import { factsFromBindings, wikidataQuery } from '../clients/wikidata.server';
import { researcherFacts } from '../facts.server';
import { SourceError } from '../net/http.server';
import { fixture } from './fixture';

type Bindings = { results: { bindings: Record<string, { value: string }>[] } };

describe('Wikidata', () => {
  it('reads a researcher’s fields, employers, education and awards, and nothing else', () => {
    const facts = factsFromBindings(fixture<Bindings>('wikidata/wdqs-facts-by-openalex-id.json').results.bindings);
    if (!facts || facts === 'ambiguous') throw new Error('expected facts');
    expect(facts.qid).toBe('Q106454');
    expect(facts.url).toBe('https://www.wikidata.org/wiki/Q106454');
    expect(facts.educatedAt).toContain('Harvard University');
    expect(facts.employers.length).toBeGreaterThan(0);
    expect(facts.awards.length).toBeGreaterThan(0);
    // The recorded answer carries an image (P18) and an ORCID (P496) row; neither becomes a fact.
    expect(JSON.stringify(facts)).not.toMatch(/commons\.wikimedia|FilePath|\d{4}-\d{4}-\d{4}-\d{3}[\dX]/);
    const years = facts.awards.map((a) => a.year ?? 0);
    expect([...years].sort((a, b) => b - a)).toEqual(years);
  });
  it('shows nothing when two items match one researcher', () => {
    expect(factsFromBindings(fixture<Bindings>('wikidata/wdqs-people-with-both-ids.json').results.bindings)).toBe('ambiguous');
    expect(factsFromBindings([])).toBeNull();
  });
  it('matches by ORCID or OpenAlex id, never by name, and never asks for an image', () => {
    const q = wikidataQuery({ orcid: '0000-0002-1825-0097', openalexId: 'A5023888391', lang: 'de-AT' });
    expect(q).toContain('wdt:P496 "0000-0002-1825-0097"');
    expect(q).toContain('"A5023888391"');
    expect(q).not.toMatch(/P18\b/);
    expect(q).not.toMatch(/rdfs:label|schema:name/);
    expect(q).toContain('"de,en"');
    // A malformed ORCID is left out rather than quoted into the query.
    expect(wikidataQuery({ orcid: '" } DROP', openalexId: 'A1', lang: 'en' })).not.toContain('DROP');
  });
});

describe('ROR', () => {
  it('maps an organization record', () => {
    expect(toFactsInstitution(fixture('ror/organization-by-id.json'))).toMatchObject({
      ror: '02crff812',
      url: 'https://ror.org/02crff812',
      name: 'University of Zurich',
    });
  });
});

describe('researcherFacts', () => {
  let n = 0;
  const id = () => `A${String(Date.now()).slice(-8)}${++n}`;
  const researcher = (aid: string, rors: (string | null)[]) => ({
    id: aid,
    orcid: '0000-0002-1825-0097',
    institutions: rors.map((ror, i) => ({ id: `I${i}`, name: `Inst ${i}`, ror })),
  });
  const inst = (ror: string) => ({ ror, url: `https://ror.org/${ror}`, name: ror, country: null, types: [], website: null, established: null });

  beforeEach(() => Object.values(m).forEach((f) => f.mockReset()));

  it('asks ROR about two institutions at most and leaves a failing one out', async () => {
    const aid = id();
    m.getResearcher.mockResolvedValue(researcher(aid, ['01aaaaa11', null, '02bbbbb22', '01aaaaa11', '03ccccc33']));
    m.wikidataFacts.mockResolvedValue(null);
    m.rorOrganization.mockImplementation(async (r: string) => {
      if (r === '02bbbbb22') throw new SourceError('ror', 429, 'rate-limit');
      return inst(r);
    });
    const facts = await researcherFacts(aid.toLowerCase(), 'en-GB');
    expect(m.rorOrganization.mock.calls.map((c) => c[0])).toEqual(['01aaaaa11', '02bbbbb22']);
    expect(m.wikidataFacts).toHaveBeenCalledWith({ orcid: '0000-0002-1825-0097', openalexId: aid, lang: 'en' });
    expect(facts).toEqual({ wikidata: null, institutions: [inst('01aaaaa11')] });
  });
  it('keeps facts that left out a busy ROR for minutes only, and each institution on its own', async () => {
    const aid = id();
    const ror = `05${String(Date.now()).slice(-5)}55`;
    m.getResearcher.mockResolvedValue(researcher(aid, [ror]));
    m.wikidataFacts.mockResolvedValue(null);
    m.rorOrganization.mockRejectedValueOnce(new SourceError('ror', 0, 'busy'));
    expect(await researcherFacts(aid, 'en')).toEqual({ wikidata: null, institutions: [] });
    vi.useFakeTimers({ now: Date.now() + 11 * 60_000, toFake: ['Date'] });
    try {
      m.rorOrganization.mockResolvedValue(inst(ror));
      expect(await researcherFacts(aid, 'en')).toEqual({ wikidata: null, institutions: [inst(ror)] });
      // The institution is now cached by itself: another researcher there costs ROR nothing.
      const other = id();
      m.getResearcher.mockResolvedValue(researcher(other, [ror]));
      await researcherFacts(other, 'en');
      expect(m.rorOrganization).toHaveBeenCalledTimes(2);
    } finally {
      vi.useRealTimers();
    }
  });
  it('shows no Wikidata facts for an ambiguous match', async () => {
    const aid = id();
    m.getResearcher.mockResolvedValue(researcher(aid, []));
    m.wikidataFacts.mockResolvedValue('ambiguous');
    expect(await researcherFacts(aid, 'en')).toEqual({ wikidata: null, institutions: [] });
  });
  it('does not keep a Wikidata failure: the next view asks again', async () => {
    const aid = id();
    m.getResearcher.mockResolvedValue(researcher(aid, []));
    m.wikidataFacts.mockRejectedValueOnce(new SourceError('wikidata', 0, 'timeout'));
    await expect(researcherFacts(aid, 'en')).rejects.toBeInstanceOf(SourceError);
    m.wikidataFacts.mockResolvedValueOnce(null);
    expect(await researcherFacts(aid, 'en')).toEqual({ wikidata: null, institutions: [] });
    // Cached now, empty or not.
    await researcherFacts(aid, 'en');
    expect(m.wikidataFacts).toHaveBeenCalledTimes(2);
  });
  it('is null, and not kept, for a researcher OpenAlex does not know', async () => {
    const aid = id();
    m.getResearcher.mockResolvedValue(null);
    expect(await researcherFacts(aid, 'en')).toBeNull();
    expect(await researcherFacts(aid, 'en')).toBeNull();
    expect(m.getResearcher).toHaveBeenCalledTimes(2);
  });
});
