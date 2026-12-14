import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({
  fetchCitations: vi.fn(),
  fetchAuthorWorks: vi.fn(),
  fetchFieldFeed: vi.fn(),
  fetchPulse: vi.fn(),
  getResearcher: vi.fn(),
  rowSingle: vi.fn(),
  titlesAutocomplete: vi.fn(),
  fullWork: vi.fn(),
  budgetLevel: vi.fn(),
}));
vi.mock('../openalex.server', () => ({
  citationsFilter: (id: string, dir: string) => (dir === 'cited-by' ? `cites:${id}` : `cited_by:${id}`),
  fieldFeedFilter: (id: number) => `primary_topic.field.id:${id}`,
  fetchCitations: m.fetchCitations,
  fetchAuthorWorks: m.fetchAuthorWorks,
  fetchFieldFeed: m.fetchFieldFeed,
  fetchPulse: m.fetchPulse,
  getResearcher: m.getResearcher,
  rowSingle: m.rowSingle,
  titlesAutocomplete: m.titlesAutocomplete,
}));
vi.mock('../service.server', () => ({ fullWork: m.fullWork, windowStart: () => '2026-01-01' }));
vi.mock('../net/budget.server', () => ({ budgetLevel: m.budgetLevel }));

import { SourceError } from '../net/http.server';
import { fieldFeedSWR, pulseSWR, researcherWorks, topByFilter, workCitations } from '../lists.server';
import { row } from './make';

const REOPENS = Date.parse('2026-12-14T00:01:00Z');
const refusal = () => new SourceError('openalex', 0, 'budget', 'credits out', REOPENS);
let n = 0;
const W = () => `W${String(Date.now()).slice(-8)}${++n}`;

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
  m.budgetLevel.mockResolvedValue({ level: 'resting', until: REOPENS + 5, share: 0 });
  m.rowSingle.mockResolvedValue(null);
});
afterEach(() => vi.useRealTimers());

describe('workCitations', () => {
  it('falls back to the free top ten with the reopening time when the gate refuses a cold list', async () => {
    const id = W();
    m.fetchCitations.mockRejectedValue(refusal());
    m.titlesAutocomplete.mockResolvedValue([
      { id: `${id}1`, title: 'Most cited citer', hint: 'A. Author, B. Author', citedBy: 900, doi: null },
      { id: `${id}2`, title: 'Next citer', hint: null, citedBy: 40, doi: '10.1038/next' },
    ]);
    m.rowSingle.mockImplementation(async (wid: string) => (wid === `${id}1` ? row({ id: wid, title: 'Most cited citer (full row)' }) : null));
    const list = await workCitations(id, 'cited-by', 1);
    expect(m.titlesAutocomplete).toHaveBeenCalledWith('', `cites:${id}`);
    expect(list.mode).toBe('top');
    expect(list.until).toBe(new Date(REOPENS).toISOString());
    expect(list.results.map((r) => r.title)).toEqual(['Most cited citer (full row)', 'Next citer']);
    expect(list.results[1]?.citedBy).toBe(40);
  });
  it('gives later pages of the top form empty', async () => {
    m.fetchCitations.mockRejectedValue(refusal());
    m.titlesAutocomplete.mockResolvedValue([{ id: 'W9', title: 'x', hint: null, citedBy: 1, doi: null }]);
    const list = await workCitations(W(), 'references', 2);
    expect(list).toMatchObject({ mode: 'top', results: [], page: 2 });
  });
  it('keeps serving the stale copy when a refresh is refused', async () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    const id = W();
    m.fetchCitations.mockResolvedValueOnce({ total: 1, page: 1, perPage: 20, results: [row({ id: 'W5', title: 'Kept' })] });
    expect((await workCitations(id, 'cited-by', 1)).mode).toBe('full');
    vi.setSystemTime(Date.now() + 4 * 86_400_000);
    m.fetchCitations.mockRejectedValue(refusal());
    const stale = await workCitations(id, 'cited-by', 1);
    expect(stale).toMatchObject({ mode: 'full', until: null });
    expect(stale.results[0]?.title).toBe('Kept');
    expect(m.titlesAutocomplete).not.toHaveBeenCalled();
  });
  it('has no OpenAlex list for a record OpenAlex does not hold', async () => {
    m.fullWork.mockResolvedValue({ ids: { openalex: null } });
    expect(await workCitations('doi:10.1038/only-crossref', 'cited-by', 1)).toMatchObject({ mode: 'full', total: 0 });
    expect(m.fetchCitations).not.toHaveBeenCalled();
  });
  it('passes other sources’ failures through', async () => {
    m.fullWork.mockRejectedValue(new SourceError('crossref', 0, 'down'));
    await expect(workCitations('doi:10.1038/x', 'cited-by', 1)).rejects.toBeInstanceOf(SourceError);
  });
});

describe('researcherWorks and the field feed', () => {
  it('uses the author filter for the top form', async () => {
    m.fetchAuthorWorks.mockRejectedValue(refusal());
    m.titlesAutocomplete.mockResolvedValue([]);
    const list = await researcherWorks(`A${String(Date.now()).slice(-8)}`, 1, 'cited');
    expect(m.titlesAutocomplete.mock.calls[0]?.[1]).toMatch(/^author\.id:A\d+$/);
    expect(list.mode).toBe('top');
  });
  it('gives a field’s top papers and no topics when refused cold', async () => {
    m.fetchFieldFeed.mockRejectedValue(refusal());
    m.titlesAutocomplete.mockResolvedValue([{ id: 'W77', title: 'Field paper', hint: null, citedBy: 5, doi: null }]);
    const feed = await fieldFeedSWR('chemistry');
    expect(feed).toMatchObject({ mode: 'top', topTopics: [], total: 1, until: new Date(REOPENS).toISOString() });
    expect(feed?.field.slug).toBe('chemistry');
  });
  it('is null for an unknown field', async () => {
    expect(await fieldFeedSWR('alchemy')).toBeNull();
  });
});

describe('pulseSWR', () => {
  it('is the empty pulse in top mode when refused cold, with the gate’s level time when the source is only cooling', async () => {
    m.fetchPulse.mockRejectedValue(new SourceError('openalex', 0, 'cooling', 'resting', Date.now() + 60_000));
    const pulse = await pulseSWR();
    expect(pulse).toMatchObject({ total: 0, results: [], fields: [], mode: 'top', until: new Date(REOPENS + 5).toISOString() });
  });
});

describe('topByFilter', () => {
  it('stops waiting for singles after the time box and builds the rest from the hits', async () => {
    vi.useFakeTimers();
    m.titlesAutocomplete.mockResolvedValue([{ id: `${W()}0`, title: 'Slow', hint: 'C. Writer', citedBy: 3, doi: null }]);
    m.rowSingle.mockImplementation(() => new Promise(() => undefined));
    const pending = topByFilter('authorships.institutions.id:I1');
    await vi.advanceTimersByTimeAsync(2_100);
    const rows = await pending;
    expect(rows[0]).toMatchObject({ title: 'Slow', citedBy: 3 });
    expect(rows[0]?.authors[0]?.name).toBe('C. Writer');
  });
});
