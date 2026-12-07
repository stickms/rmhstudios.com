import { describe, expect, it } from 'vitest';
import {
  ELECTION_SECTIONS,
  SECTION_HEAD,
  cycleParamOf,
  isElectionSection,
  legacyTarget,
  validateElectionsSearch,
} from '../site';

describe('elections sub-pages', () => {
  it('lists every section once, each with head copy', () => {
    expect(new Set(ELECTION_SECTIONS).size).toBe(ELECTION_SECTIONS.length);
    for (const s of ELECTION_SECTIONS) {
      expect(SECTION_HEAD[s].title.length).toBeGreaterThan(3);
      expect(SECTION_HEAD[s].description.length).toBeGreaterThan(40);
    }
  });

  it('validates a section param', () => {
    expect(isElectionSection('map')).toBe(true);
    expect(isElectionSection('methodology')).toBe(true);
    expect(isElectionSection('MAP')).toBe(false);
    expect(isElectionSection('index')).toBe(false);
    expect(isElectionSection(undefined)).toBe(false);
    expect(isElectionSection('__proto__')).toBe(false);
  });
});

describe('validateElectionsSearch', () => {
  it('keeps the old hub params and accepts a numeric cycle', () => {
    expect(
      validateElectionsSearch({ cycle: 2028, race: 'PA-G-S-2026-11-03', p: 'PA-G-S.d', room: 'ABCD', league: 'XYZ', state: 'PA' }),
    ).toEqual({ cycle: '2028', race: 'PA-G-S-2026-11-03', p: 'PA-G-S.d', room: 'ABCD', league: 'XYZ', state: 'PA' });
  });

  it('drops values that are too long or not strings', () => {
    const out = validateElectionsSearch({ cycle: '2026-11-03-extra', state: 'PAX', p: 'x'.repeat(401), room: {} });
    expect(out).toEqual({ cycle: undefined, race: undefined, p: undefined, room: undefined, league: undefined, state: undefined });
  });
});

describe('legacyTarget: old one-page links land on their new page', () => {
  it('leaves a plain overview visit alone', () => {
    expect(legacyTarget({})).toBeNull();
    expect(legacyTarget({ cycle: '2026' }, '#results')).toBeNull();
    expect(legacyTarget({ cycle: '2026' }, '#chamber-senate-DEM')).toBeNull();
    expect(legacyTarget({ room: 'ABCD' })).toBeNull();
  });

  it('sends a shared prediction map to the forecast, keeping the cycle', () => {
    expect(legacyTarget({ cycle: '2026', p: 'PA-G-S.d' }, '#predict')).toEqual({
      section: 'forecast',
      search: { cycle: '2026', p: 'PA-G-S.d' },
    });
  });

  it('sends a league invite (cycle, code, #predict) to the leagues page', () => {
    expect(legacyTarget({ cycle: '2026', league: 'K7Q2' }, '#predict')).toEqual({
      section: 'leagues',
      search: { cycle: '2026', league: 'K7Q2' },
    });
  });

  it('sends a race share link to the explorer and a state link to the map', () => {
    expect(legacyTarget({ race: 'PA-G-S-2026-11-03' }, '#races')).toEqual({
      section: 'races',
      search: { race: 'PA-G-S-2026-11-03' },
    });
    expect(legacyTarget({ state: 'GA', cycle: '2026' })).toEqual({ section: 'map', search: { cycle: '2026', state: 'GA' } });
  });

  it('keeps an open watch room across the move', () => {
    expect(legacyTarget({ room: 'ABCD', race: 'x' })?.search).toEqual({ room: 'ABCD', race: 'x' });
  });

  it('maps the market subject anchor #race-<key> to a pinned race', () => {
    expect(legacyTarget({ cycle: '2026' }, '#race-PA-G-S')).toEqual({
      section: 'races',
      search: { cycle: '2026', race: 'PA-G-S' },
    });
  });

  it('maps every old section anchor', () => {
    const cases: Record<string, string> = {
      map: 'map',
      races: 'races',
      measures: 'ballot',
      offices: 'ballot',
      polls: 'calendar',
      days: 'calendar',
      wire: 'newswire',
      timeline: 'newswire',
      live: 'watch',
      rooms: 'watch',
      predict: 'forecast',
      markets: 'forecast',
    };
    for (const [hash, section] of Object.entries(cases)) expect(legacyTarget({}, `#${hash}`)?.section).toBe(section);
    expect(legacyTarget({}, '#markets')?.hash).toBe('markets');
    expect(legacyTarget({}, '#nonsense')).toBeNull();
  });
});

describe('cycleParamOf', () => {
  it('is the year for a general and the date otherwise', () => {
    expect(cycleParamOf({ kind: 'midterm', year: 2026, date: '2026-11-03' })).toBe('2026');
    expect(cycleParamOf({ kind: 'other', year: 2026, date: '2026-06-02' })).toBe('2026-06-02');
  });
});
