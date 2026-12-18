/**
 * What the search page shows of an understood search. A wrong mapping here applies a filter the reader did not ask
 * for, hides one they can no longer remove, or calls co-authors something the index does not know, so the addresses
 * each choice leads to are pinned against answers shaped like the endpoint's own (`find-route.test.ts`).
 */
import { describe, expect, it } from 'vitest';
import type { FindResponse } from '@/lib/rmh-research/find.contract';
import { parseResearchSearch } from '@/lib/rmh-research/params';
import { clearFilters, exactWords, filterView, labView, namedPeople, readView, removeFilter, setFilter, sortSearch, sortsFor, yearBuckets, yearsInWords, yearsOf, yearsSearch } from '../find-view';

const JHU = 'I145311948';
const UCB = 'I95457486';
const DOUDNA = 'A5067184382';

const works = (over: Record<string, unknown> = {}) =>
  ({ kind: 'works', source: 'all', total: 1, exactTotal: false, page: 1, perPage: 20, hasMore: false, results: [], years: [{ year: 2021, count: 1 }], yearsScope: 'results', sortApplied: 'relevance', typeApplied: 'any', sources: [], pending: [], pass: 0, notices: [], level: 'normal', until: null, resolved: null, ...over }) as FindResponse['search'];

function answer(over: Omit<Partial<FindResponse>, 'filters'> & { filters?: Partial<FindResponse['filters']> }): FindResponse {
  const { filters, ...rest } = over;
  return {
    mode: 'keyword',
    reading: { intent: 'papers', topic: '', people: [], institutions: [], venue: null, field: null, years: { from: null, to: null }, type: null, openAccess: false, sort: null },
    readBy: 'rules',
    model: 'not-needed',
    understood: [],
    unmatched: [],
    suggestions: [],
    filters: { q: '', institution: null, author: null, venue: null, field: null, from: null, to: null, type: 'any', oa: false, sort: 'relevance', source: 'all', inferred: [], ...filters },
    people: [],
    lab: null,
    search: works(),
    facets: { years: { scope: 'results', values: [] }, types: { scope: 'results', values: [] }, fields: { scope: 'results', values: [] }, openAccess: null, institutions: { scope: 'results', values: [] } },
    ...rest,
  };
}

const person = (id: string, name: string) => ({ id, name, orcid: null, institution: null, works: 10, citations: 100, h: 5, fields: [], topTopics: [] });
const head = { ...person(DOUDNA, 'Jennifer A. Doudna'), i10: null, meanCitedness2y: null, institutions: [], worksByYear: [], citesByYear: [], topics: [], alternateNames: [] } as unknown as NonNullable<FindResponse['lab']>['head'];

const lab = answer({
  mode: 'index',
  understood: [
    { kind: 'institution', status: 'applied', text: 'berkeley', value: 'University of California, Berkeley', id: UCB, from: 'query' },
    { kind: 'person', status: 'applied', text: 'doudna', value: 'Jennifer A. Doudna', id: DOUDNA, role: 'head', from: 'query' },
  ],
  filters: { institution: { id: UCB, name: 'University of California, Berkeley', country: 'US' }, author: { id: DOUDNA, name: 'Jennifer A. Doudna' }, sort: 'newest', source: 'openalex', inferred: ['institution', 'person'] },
  people: [person(DOUDNA, 'Jennifer A. Doudna'), person('A5001804573', 'Andrew H. Doudna Cate')],
  lab: {
    head,
    institution: { id: UCB, name: 'University of California, Berkeley', country: 'US' },
    counted: 'institution',
    coauthors: [
      { id: 'A8000000001', name: 'Gavin J. Knott', orcid: null, papers: 30, lastYear: 2024 },
      { id: 'A8000000002', name: 'Kaihong Zhou', orcid: null, papers: 10, lastYear: 2024 },
    ],
    basis: { papers: 30, total: 415, sort: 'newest' },
  },
  search: works({ source: 'openalex', total: 415, exactTotal: true, hasMore: true }),
  facets: {
    years: { scope: 'index', values: [{ year: 2023, count: 40 }, { year: 2024, count: 55 }] },
    types: { scope: 'index', values: [{ type: 'article', count: 350 }, { type: 'review', count: 65 }] },
    fields: { scope: 'index', values: [{ field: { id: 13, name: 'Biochemistry, Genetics and Molecular Biology' }, count: 400 }] },
    openAccess: { scope: 'index', open: 300, closed: 115 },
    institutions: { scope: 'index', values: [{ id: UCB, name: 'University of California, Berkeley', count: 415 }, { id: 'I4210', name: 'Howard Hughes Medical Institute', count: 280 }] },
  },
});

describe('the filters of an address', () => {
  it('names a filter the reading set in drop, in one fixed order, and takes a reader-set filter out of the address', () => {
    expect(removeFilter({ q: 'x' }, 'years', ['years', 'oa'])).toEqual({ q: 'x', drop: 'years' });
    expect(removeFilter({ q: 'x', drop: 'years' }, 'institution', ['institution', 'years'])).toEqual({ q: 'x', drop: 'institution,years' });
    expect(removeFilter({ q: 'x', from: 2020, to: 2022, page: 3 }, 'years', [])).toEqual({ q: 'x' });
    expect(removeFilter({ q: 'x', author: DOUDNA }, 'person', [])).toEqual({ q: 'x' });
  });

  it('sets a filter, goes back to page one, and stops dropping what the reader now set', () => {
    expect(setFilter({ q: 'x', page: 4, drop: 'years,oa' }, 'years', { from: 2019 })).toEqual({ q: 'x', from: 2019, drop: 'oa' });
    expect(setFilter({ q: 'x', from: 2010, to: 2012 }, 'years', { to: 2020 })).toEqual({ q: 'x', to: 2020 });
  });

  it('makes addresses the page keeps whole', () => {
    for (const s of [removeFilter({ q: 'x' }, 'type', ['type', 'years']), setFilter({ q: 'x' }, 'institution', { institution: JHU }), exactWords({ q: 'x', drop: 'oa', author: DOUDNA })]) {
      expect(parseResearchSearch(s as Record<string, unknown>)).toEqual(s);
    }
  });

  it('searches the exact words with nothing the reading or a pick added', () => {
    expect(exactWords({ q: 'wei zhang lab', author: 'A7000000001', drop: 'sort', from: 2020, page: 2 })).toEqual({ q: 'wei zhang lab', from: 2020, interpret: '0' });
  });

  it('reads the year codes', () => {
    expect(yearsOf('2020-')).toEqual({ from: 2020, to: null });
    expect(yearsOf('-2019')).toEqual({ from: null, to: 2019 });
    expect(yearsOf('2015-2020')).toEqual({ from: 2015, to: 2020 });
    expect(yearsOf('2021')).toEqual({ from: 2021, to: 2021 });
    expect(yearsOf('recent')).toBeNull();
  });
});

describe('how the question was read', () => {
  it('lets each applied filter of a lab be removed, by the name the endpoint drops it with', () => {
    const view = readView({ q: 'berkeley doudna lab' }, lab);
    expect(view.items.map((i) => [i.kind, i.status, i.value, i.role, i.text])).toEqual([
      ['institution', 'applied', 'University of California, Berkeley', null, 'berkeley'],
      ['person', 'applied', 'Jennifer A. Doudna', 'head', 'doudna'],
    ]);
    expect(view.items[0]!.remove).toEqual({ q: 'berkeley doudna lab', drop: 'institution' });
    expect(view.items[1]!.remove).toEqual({ q: 'berkeley doudna lab', drop: 'person' });
    expect(view.exact).toEqual({ q: 'berkeley doudna lab', interpret: '0' });
    expect(view.reread).toBeNull();
  });

  it('removes a second person on its own: through drop when the words named it, from the address when the reader picked it', () => {
    const KNOTT = 'A8000000001';
    const both = (from: 'query' | 'param') =>
      answer({
        mode: 'index',
        understood: [
          { kind: 'person', status: 'applied', text: 'doudna', value: 'Jennifer A. Doudna', id: DOUDNA, role: 'head', from: 'query' },
          { kind: 'person', status: 'applied', text: 'knott', value: 'Gavin J. Knott', id: KNOTT, role: 'coauthor', from },
        ],
        filters: { author: { id: DOUDNA, name: 'Jennifer A. Doudna' }, coauthor: { id: KNOTT, name: 'Gavin J. Knott' }, source: 'openalex', inferred: from === 'query' ? ['person', 'coauthor'] : ['person'] },
      });
    const read = readView({ q: 'knott berkeley doudna lab' }, both('query'));
    expect(read.items.map((i) => [i.role, i.remove])).toEqual([
      ['head', { q: 'knott berkeley doudna lab', drop: 'person' }],
      ['coauthor', { q: 'knott berkeley doudna lab', drop: 'coauthor' }],
    ]);
    expect(filterView({ q: 'knott berkeley doudna lab' }, both('query')).groups.find((g) => g.key === 'author')?.options.map((o) => [o.id, o.search])).toEqual([
      [DOUDNA, { q: 'knott berkeley doudna lab', drop: 'person' }],
      [KNOTT, { q: 'knott berkeley doudna lab', drop: 'coauthor' }],
    ]);
    // Picked by the reader: it is the address's author, and removing it leaves the head the words named.
    const s = { q: 'knott berkeley doudna lab', author: KNOTT };
    expect(readView(s, both('param')).items[1]!.remove).toEqual({ q: 'knott berkeley doudna lab' });
    expect(filterView(s, both('param')).groups.find((g) => g.key === 'author')?.options[1]!.search).toEqual({ q: 'knott berkeley doudna lab' });
    expect(parseResearchSearch({ q: 'x', drop: 'coauthor,person' }).drop).toBe('person,coauthor');
  });

  it('offers the institution it recognised and says the person is not in the index, applying neither', () => {
    const view = readView(
      { q: 'johns hopkins kachibatola lab' },
      answer({
        understood: [
          { kind: 'institution', status: 'recognised', text: 'johns hopkins', value: 'Johns Hopkins University', id: JHU, from: 'query' },
          { kind: 'person', status: 'unmatched', text: 'kachibatola', value: 'kachibatola', id: null, from: 'query' },
          { kind: 'topic', status: 'applied', text: 'johns hopkins kachibatola lab', value: 'johns hopkins kachibatola lab', id: null, from: 'query' },
        ],
        unmatched: [{ kind: 'person', text: 'kachibatola', reason: 'none' }],
        filters: { q: 'johns hopkins kachibatola lab' },
      }),
    );
    const [inst, who, words] = view.items;
    expect(inst).toMatchObject({ status: 'recognised', apply: { q: 'johns hopkins kachibatola lab', institution: JHU }, remove: null });
    expect(who).toMatchObject({ status: 'unmatched', reason: 'none', value: 'kachibatola', apply: null, remove: null, choices: [] });
    expect(words).toMatchObject({ kind: 'topic', remove: null, apply: null });
  });

  it('offers an institution once when the answer both recognises and suggests it', () => {
    const view = readView(
      { q: 'johns hopkins kachibatola lab' },
      answer({
        understood: [{ kind: 'institution', status: 'recognised', text: 'johns hopkins', value: 'Johns Hopkins University', id: JHU, from: 'query' }],
        suggestions: [{ kind: 'institution', id: JHU, name: 'Johns Hopkins University', text: 'johns hopkins' }],
      }),
    );
    expect(view.items.map((i) => i.status)).toEqual(['recognised']);
  });

  it('lists the researchers of one name as picks, with their hint and counts', () => {
    const view = readView(
      { q: 'wei zhang lab', sort: 'cited' },
      answer({
        understood: [{ kind: 'person', status: 'ambiguous', text: 'wei zhang', value: 'wei zhang', id: null, role: 'head', from: 'query' }],
        unmatched: [
          {
            kind: 'person',
            text: 'wei zhang',
            reason: 'several',
            people: [
              { id: 'A7000000001', name: 'Wei Zhang', hint: 'Tsinghua University, China', works: 900, citations: 9000 },
              { id: 'A7000000002', name: 'Wei Zhang', hint: 'Peking University, China', works: 700, citations: 7000 },
            ],
          },
        ],
      }),
    );
    expect(view.items).toHaveLength(1);
    expect(view.items[0]).toMatchObject({ status: 'ambiguous', reason: 'several' });
    expect(view.items[0]!.choices).toEqual([
      { id: 'A7000000001', name: 'Wei Zhang', hint: 'Tsinghua University, China', works: 900, citations: 9000, search: { q: 'wei zhang lab', sort: 'cited', author: 'A7000000001' } },
      { id: 'A7000000002', name: 'Wei Zhang', hint: 'Peking University, China', works: 700, citations: 7000, search: { q: 'wei zhang lab', sort: 'cited', author: 'A7000000002' } },
    ]);
  });

  it('removes inferred years, access and order through drop, and a keyword type has nothing to remove', () => {
    const view = readView(
      { q: 'most cited open access reviews on CRISPR since 2020' },
      answer({
        understood: [
          { kind: 'years', status: 'applied', text: 'since 2020', value: '2020-', id: null, from: 'query' },
          { kind: 'oa', status: 'applied', text: 'open access', value: '1', id: null, from: 'query' },
          { kind: 'sort', status: 'applied', text: 'most cited', value: 'cited', id: null, from: 'query' },
          { kind: 'type', status: 'keyword', text: 'reviews', value: 'review', id: null, from: 'query' },
          { kind: 'topic', status: 'applied', text: 'CRISPR', value: 'CRISPR review', id: null, from: 'query' },
        ],
        filters: { q: 'CRISPR review', from: 2020, oa: true, sort: 'cited', inferred: ['years', 'oa', 'sort'] },
      }),
    );
    expect(view.items.map((i) => i.remove?.drop ?? null)).toEqual(['years', 'oa', 'sort', null, null]);
    expect(view.items[0]!.years).toEqual({ from: 2020, to: null });
  });

  it('removes a filter the reader set by taking it out of the address', () => {
    const s = { q: 'johns hopkins kachibatola lab', author: DOUDNA };
    const view = readView(
      s,
      answer({
        mode: 'index',
        understood: [{ kind: 'person', status: 'applied', text: null, value: 'Jennifer A. Doudna', id: DOUDNA, from: 'param' }],
        filters: { author: { id: DOUDNA, name: 'Jennifer A. Doudna' }, source: 'openalex' },
      }),
    );
    expect(view.items[0]!.remove).toEqual({ q: 'johns hopkins kachibatola lab' });
  });

  it('offers a suggestion to apply, and reports a name that has no line of its own', () => {
    const view = readView(
      { q: 'johns hopkins crispr screens' },
      answer({
        model: 'unconfirmed',
        understood: [{ kind: 'topic', status: 'applied', text: 'johns hopkins crispr screens', value: 'johns hopkins crispr screens', id: null, from: 'query' }],
        unmatched: [{ kind: 'person', text: 'screens', reason: 'none' }],
        suggestions: [{ kind: 'institution', id: JHU, name: 'Johns Hopkins University', text: 'johns hopkins' }],
      }),
    );
    expect(view.items.map((i) => [i.kind, i.status, i.value])).toEqual([
      ['topic', 'applied', 'johns hopkins crispr screens'],
      ['person', 'unmatched', 'screens'],
      ['institution', 'suggested', 'Johns Hopkins University'],
    ]);
    expect(view.items[2]!.apply).toEqual({ q: 'johns hopkins crispr screens', institution: JHU });
  });

  it('shows nothing for a question that was only words, whatever the model did', () => {
    for (const model of ['not-needed', 'limited', 'failed', 'unavailable'] as const) {
      const view = readView({ q: 'gene drive' }, answer({ model, understood: [{ kind: 'topic', status: 'applied', text: 'gene drive', value: 'gene drive', id: null, from: 'query' }] }));
      expect(view).toEqual({ items: [], exact: null, reread: null });
    }
    expect(readView({ q: 'crispr AND "gene drive"' }, answer({ readBy: 'none' }))).toEqual({ items: [], exact: null, reread: null });
  });

  it('offers the reading back when the address switched it off', () => {
    const view = readView({ q: 'berkeley doudna lab', interpret: '0' }, answer({ readBy: 'none' }));
    expect(view).toEqual({ items: [], exact: null, reread: { q: 'berkeley doudna lab' } });
  });
});

describe('the lab', () => {
  it('gives the co-author wording its numbers: who was counted, over how many of how many papers, in what order', () => {
    expect(labView(lab)).toMatchObject({
      institution: 'University of California, Berkeley',
      papers: 415,
      counted: 'institution',
      basis: { papers: 30, total: 415, sort: 'newest' },
    });
    expect(labView(lab)!.coauthors.map((c) => [c.name, c.papers])).toEqual([['Gavin J. Knott', 30], ['Kaihong Zhou', 10]]);
  });

  it('has no basis to word when no paper could be counted (the list is resting)', () => {
    const top = answer({ ...lab, mode: 'top', lab: { ...lab.lab!, coauthors: [], basis: { papers: 0, total: 0, sort: 'newest' } }, search: works({ total: 1 }) });
    expect(labView(top)).toMatchObject({ basis: null, coauthors: [], papers: null });
    expect(labView(answer({}))).toBeNull();
  });

  it('shows the namesakes, never the head twice, and nobody over a list of researchers', () => {
    expect(namedPeople(lab).map((p) => p.id)).toEqual(['A5001804573']);
    expect(namedPeople(answer({ people: [person('A1', 'x')], search: { kind: 'authors', source: 'openalex', total: 0, exactTotal: true, page: 1, perPage: 20, hasMore: false, results: [], years: [], notices: [], until: null, resolved: null } }))).toEqual([]);
  });
});

describe('the filter lists', () => {
  it('reads what is on from the answer, counts by the answer’s scope, and removes an inferred filter through drop', () => {
    const view = filterView({ q: 'berkeley doudna lab' }, lab);
    expect(view.years).toEqual({ values: [{ year: 2023, count: 40 }, { year: 2024, count: 55 }], scope: 'index', from: null, to: null, inWords: false });
    expect(view.groups.map((g) => [g.key, g.scope])).toEqual([['type', 'index'], ['oa', 'index'], ['field', 'index'], ['institution', 'index'], ['author', null]]);
    const type = view.groups[0]!;
    expect(type.options.map((o) => [o.id, o.count, o.on])).toEqual([['any', null, true], ['article', 350, false], ['review', 65, false], ['preprint', null, false], ['book', null, false], ['dataset', null, false]]);
    expect(type.options[2]!.search).toEqual({ q: 'berkeley doudna lab', type: 'review' });
    const place = view.groups[3]!;
    expect(place.options.map((o) => [o.name, o.count, o.on])).toEqual([['University of California, Berkeley', 415, true], ['Howard Hughes Medical Institute', 280, false]]);
    expect(place.options[0]!.search).toEqual({ q: 'berkeley doudna lab', drop: 'institution' });
    expect(place.options[1]!.search).toEqual({ q: 'berkeley doudna lab', institution: 'I4210' });
    expect(view.groups[4]!.options[0]!.search).toEqual({ q: 'berkeley doudna lab', drop: 'person' });
    expect(view.on).toBe(2);
  });

  it('offers reviews only where OpenAlex answers, and toggles open access both ways', () => {
    const joined = filterView({ q: 'crispr', oa: '1' }, answer({ filters: { q: 'crispr', oa: true }, facets: { ...lab.facets, openAccess: { scope: 'results', open: 12, closed: 8 }, types: { scope: 'results', values: [] } } }));
    expect(joined.groups[0]!.options.map((o) => o.id)).toEqual(['any', 'article', 'preprint', 'book', 'dataset', 'software']);
    expect(joined.groups[0]!.scope).toBeNull();
    expect(joined.groups[1]).toEqual({ key: 'oa', scope: 'results', options: [{ id: 'open', name: null, count: 12, on: true, search: { q: 'crispr' } }] });
    const off = filterView({ q: 'crispr' }, answer({ filters: { q: 'crispr' } }));
    expect(off.groups[1]!.options[0]).toMatchObject({ on: false, count: null, search: { q: 'crispr', oa: '1' } });
    // Years fall back to the search's own when the answer counted none.
    expect(off.years).toMatchObject({ values: [{ year: 2021, count: 1 }], scope: 'results' });
  });

  it('orders: no relevance for a list with no words, and relevance removes an order the words set', () => {
    expect(sortsFor(lab.filters)).toEqual(['cited', 'newest']);
    const cited = answer({ filters: { q: 'CRISPR', sort: 'cited', inferred: ['sort'] } }).filters;
    expect(sortsFor(cited)).toEqual(['relevance', 'cited', 'newest']);
    expect(sortSearch({ q: 'most cited CRISPR' }, cited, 'relevance')).toEqual({ q: 'most cited CRISPR', drop: 'sort' });
    expect(sortSearch({ q: 'most cited CRISPR', drop: 'sort' }, cited, 'newest')).toEqual({ q: 'most cited CRISPR', sort: 'newest' });
  });

  it('years: a range sets the address, and clearing a range the words set drops it', () => {
    const f = answer({ filters: { from: 2020, inferred: ['years'] } }).filters;
    expect(yearsSearch({ q: 'x since 2020' }, f, 2015, 2018)).toEqual({ q: 'x since 2020', from: 2015, to: 2018 });
    expect(yearsSearch({ q: 'x since 2020' }, f, undefined, undefined)).toEqual({ q: 'x since 2020', drop: 'years' });
  });
});

describe('years in one click', () => {
  // The words say "since 2020" and the reader typed 2015 to 2018 over them: the answer applies the reader's range, so
  // `inferred` does not name the years, but the reading would put the words' years back on the next request.
  const words = { q: 'crispr since 2020', from: 2015, to: 2018 };
  const over = answer({
    understood: [{ kind: 'years', status: 'applied', text: null, value: '2015-2018', id: null, from: 'param' }],
    reading: { intent: 'papers', topic: 'crispr', people: [], institutions: [], venue: null, field: null, years: { from: 2020, to: null }, type: null, openAccess: false, sort: null },
    filters: { q: 'crispr', from: 2015, to: 2018, inferred: [] },
  });

  it('knows when the words carry years whoever set the range', () => {
    expect(yearsInWords(over)).toBe(true);
    expect(yearsInWords(answer({}))).toBe(false);
  });

  it('removes a range over the words in ONE address: no range, and the words years named in drop', () => {
    const once = yearsSearch(words, over.filters, undefined, undefined, yearsInWords(over));
    expect(once).toEqual({ q: 'crispr since 2020', drop: 'years' });
    // The next reading of that one address has no years left to put back.
    expect(once.from).toBeUndefined();
    expect(once.to).toBeUndefined();
  });

  it('gives the same one address from the read line and from the filter list', () => {
    const read = readView(words, over).items.find((i) => i.kind === 'years');
    expect(read?.remove).toEqual({ q: 'crispr since 2020', drop: 'years' });
  });

  it('removes years the words set with the same single address', () => {
    const f = answer({ filters: { from: 2020, inferred: ['years'] } }).filters;
    expect(yearsSearch({ q: 'x since 2020' }, f, undefined, undefined, true)).toEqual({ q: 'x since 2020', drop: 'years' });
  });
});

describe('clearing every filter', () => {
  it('takes every parameter out and names what the words would set again', () => {
    const find = answer({
      understood: [{ kind: 'years', status: 'applied', text: 'since 2020', value: '2020-', id: null, from: 'query' }],
      filters: { from: 2020, oa: true, inferred: ['years'] },
    });
    const s = { q: 'crispr since 2020', oa: '1' as const, type: 'review' as const, sort: 'cited' as const, field: 13, page: 3, source: 'pubmed' as const };
    expect(clearFilters(s, find)).toEqual({ q: 'crispr since 2020', drop: 'years' });
    expect(clearFilters(s, null)).toEqual({ q: 'crispr since 2020' });
  });
});

describe('an id the address names and the index does not know', () => {
  it('is reported with the address that removes it, and no filter is claimed', () => {
    const s = { q: 'crispr', institution: 'I999999999999' };
    const view = readView(
      s,
      answer({
        understood: [{ kind: 'institution', status: 'unmatched', text: 'I999999999999', value: 'I999999999999', id: null, from: 'query' }],
        unmatched: [{ kind: 'institution', text: 'I999999999999', reason: 'unknown-id' }],
      }),
    );
    expect(view.items).toHaveLength(1);
    expect(view.items[0]).toMatchObject({ kind: 'institution', status: 'unmatched', reason: 'unknown-id', apply: null, remove: { q: 'crispr' } });
  });

  it('is reported even when the answer left it out of the reading', () => {
    const view = readView({ q: 'x', author: 'A999999999' }, answer({ unmatched: [{ kind: 'person', text: 'A999999999', reason: 'unknown-id' }] }));
    expect(view.items[0]).toMatchObject({ kind: 'person', reason: 'unknown-id', remove: { q: 'x' } });
  });
});

describe('the years figure', () => {
  const counts = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => ({ year: from + i, count: 10 + i }));

  it('is one bar a year while they fit, and runs of years when they do not, each with its range', () => {
    expect(yearBuckets(counts(2015, 2024), 2026).map((b) => b.from)).toEqual([2015, 2016, 2017, 2018, 2019, 2020, 2021, 2022, 2023, 2024]);
    const runs = yearBuckets(counts(1980, 2024), 2026);
    expect(runs.length).toBeLessThanOrEqual(14);
    expect(runs.at(-1)?.to).toBe(2024);
    expect(runs.reduce((n, b) => n + b.count, 0)).toBe(counts(1980, 2024).reduce((n, v) => n + v.count, 0));
    expect(runs.every((b, i) => i === 0 || b.from === runs[i - 1]!.to + 1)).toBe(true);
  });

  it('leaves out years dated ahead of the present', () => {
    expect(yearBuckets([...counts(2020, 2024), { year: 2031, count: 9 }], 2026).at(-1)?.to).toBe(2024);
    expect(yearBuckets([], 2026)).toEqual([]);
  });
});
