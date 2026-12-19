// @vitest-environment node
/**
 * The flat document and the wall are one list read two ways. Each place's builder makes a `Place`; the room hangs its
 * sheets, and `PlaceSheet` draws the same `Place` as one link per sheet, then the way back and the neighbours. This
 * renders the document for a place of every kind and checks it holds exactly what the wall hangs, in the order it hangs
 * it, and nothing the wall lacks. A builder that hangs a sheet the document cannot reach (or the other way round) fails
 * here.
 *
 * The wall side is what the room does with a `Place`: it hangs the first `placeCapacity(PLACE_ROWS)` sheets
 * (`hangPlace` in silo/silo-scene.ts), the first `PLACE_BACK_MAX` way-back entries and the neighbours; a sheet that is
 * a link goes where `hrefOf` (paper/stack.ts, the resolution the head and foot neighbours follow) says; a sheet that
 * is a `retry` goes nowhere and asks again (`st.retry` in silo/Room.tsx); a place still asking hangs blanks, which
 * lead nowhere. The room's own `follow` is a closure over the router (silo/Room.tsx), so it is not called here.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import type { WorkListResponse } from '@/lib/rmh-research/scholar.contract';
import type { RegisterEntry, RegisterPage, ResearcherSummary, WorkSummary } from '@/lib/rmh-research/scholar/types';
import type { TopicResponse } from '@/lib/rmh-research/topics.contract';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (k: string, o?: { defaultValue?: string; defaultValue_one?: string; count?: number; [key: string]: unknown }) =>
      ((o?.count === 1 ? o.defaultValue_one : undefined) ?? o?.defaultValue ?? k).replace(/\{\{(\w+)\}\}/g, (_m, key: string) => String(o?.[key] ?? '')),
    i18n: { language: 'en' },
  }),
}));

/** A link as the real one writes its address, from the route pattern and what it was given. */
vi.mock('@tanstack/react-router', () => ({
  getRouteApi: () => ({ useSearch: () => ({}) }),
  useNavigate: () => () => Promise.resolve(),
  useRouter: () => ({ navigate: () => Promise.resolve(), buildLocation: () => ({ href: '/' }) }),
  Link: ({ children, className, to, params, search }: { children?: unknown; className?: string; to: string; params?: Record<string, string>; search?: Record<string, string> }) => {
    let href = to;
    for (const [k, v] of Object.entries(params ?? {})) href = href.replace(k === '_splat' ? '$' : `$${k}`, v);
    const q = new URLSearchParams(search ?? {}).toString();
    return createElement('a', { className, href: q ? `${href}?${q}` : href }, children as never);
  },
}));

const { default: PlaceSheet } = await import('../paper/PlaceSheet');
const { hrefOf } = await import('../paper/stack');
const { navOf, hrefOfNav } = await import('../silo/follow');
const { PLACE_BACK_MAX, PLACE_ROWS, placeCapacity } = await import('../silo/silo-math');
const { fieldsPlace } = await import('../places/fields-place');
const { fieldPlace } = await import('../places/field-place');
const { researchersPlace } = await import('../places/researchers-place');
const { worksPlace } = await import('../places/works-place');
const { resultsChoices, resultsPlace, researcherEntry } = await import('../places/results-place');
const { topicPlace } = await import('../places/topic-place');
const { reportsPlace } = await import('../places/reports-place');
const { readPlace } = await import('../places/read-place');
const { libraryPlace } = await import('../places/library-place');
const { lobbyPlace, paperEntry } = await import('../silo/silo-data');
type Place = import('../silo/silo-types').Place;
type SiloWords = import('../silo/silo-data').SiloWords;

/** Words for a builder: the named keys are functions that say what they were asked, every other key is its own name. */
function words<T = never>(fns: string[] = [], own: Record<string, unknown> = {}): T {
  return new Proxy({}, { get: (_t, k) => (String(k) in own ? own[String(k)] : fns.includes(String(k)) ? (...a: unknown[]) => `${String(k)} ${a.join(' ')}`.trim() : String(k)) }) as T;
}
const siloWords: SiloWords = { paper: 'Paper', researcher: 'Researcher', field: 'Field', page: 'Page', report: 'Report', search: 'Search', untitled: 'Untitled', etAl: 'et al.', pageName: new Proxy({}, { get: (_t, k) => String(k) }) as SiloWords['pageName'], fieldName: (id) => `Field ${id}` };

const work = (i: number): WorkSummary => ({
  id: `W${1000 + i}`,
  title: `Paper ${i}`,
  year: 2020,
  date: null,
  type: 'article',
  venue: 'Nature',
  authors: [{ id: 'A1', name: 'Ada Lovelace', orcid: null, institutions: [] }],
  moreAuthors: false,
  citedBy: 10,
  field: { id: 17, name: 'Computer Science' },
  ids: { openalex: null, doi: null, pmid: null, pmcid: null, arxiv: null },
  locations: { pdfUrl: null, landingUrl: null, isOpenAccess: true, oaStatus: null, readable: true },
  source: 'openalex',
});
const works = (n: number) => Array.from({ length: n }, (_, i) => work(i));
const papers = (n: number) => works(n).flatMap((w) => paperEntry('search', w, siloWords) ?? []);
const person = (i: number): RegisterEntry => ({ id: `A${100 + i}`, name: `Person ${i}`, institution: 'Somewhere', r: 90 - i, h: 20, works: 100, citations: 1000, field: { id: 17, name: 'Computer Science' }, computedAt: '2026-01-01' });
const register = (n: number, total = n): RegisterPage => ({ total, page: 1, perPage: 25, entries: Array.from({ length: n }, (_, i) => person(i)) });
const workList = (n: number, total = n): WorkListResponse => ({ total, page: 1, perPage: 20, results: works(n), mode: 'full', until: null });
const researcher = (i: number): ResearcherSummary => ({ id: `A${7000 + i}`, name: `Scholar ${i}`, orcid: null, institution: { id: null, name: 'MIT', country: 'US' }, works: 10, citations: 100, h: 5, fields: [{ id: 17, name: 'Computer Science' }], topTopics: [] });
const topicData = (rows: number): TopicResponse =>
  ({
    query: null,
    matches: null,
    picks: [{ kind: 'topic', id: 'T10682', name: 'Protein folding', works: 900 }],
    missing: [],
    list: { order: 'cited', page: 1, total: rows, rows: works(rows).map((w) => ({ work: w, saved: false, citesSaved: 0 })), narrow: null, status: 'ok', until: null },
  }) as TopicResponse;
const s: ResearchSearch = { q: 'retina' };
const choiceWords = words<never>(['researchers', 'papers'], { sortNames: { relevance: 'Relevance', cited: 'Most cited', newest: 'Newest' } });

const place = (p: Place): [string, Place] => [`${p.id} (${p.state})`, p];
const places: [string, Place][] = [
  place(lobbyPlace({ since: '2026-11-01', total: 12, results: works(12), fields: [], mode: 'full', until: null }, siloWords, ['fields', 'register', 'reports', 'reader', 'library'].map((page) => ({ page: page as never, name: page, line: `${page} line` })), { title: 'RMH Research', next: { href: '/rmh-research/fields', title: 'Fields' } })),
  place(fieldsPlace(new Map([[17, 1200]]), words(['domain', 'field', 'articles']))),
  place(fieldPlace({ id: 16, slug: 'chemistry' }, { status: 'ready', papers: papers(12), topics: [{ name: 'Organic', count: 7 }, { name: 'Green', count: 3 }] }, words(['works']))),
  place(researchersPlace({ data: register(25, 60), status: 'success' }, words(['line', 'r', 'counts', 'field', 'range', 'empty']))),
  place(researchersPlace({ field: 17, page: 2, data: register(5, 30), status: 'success' }, words(['line', 'r', 'counts', 'field', 'range', 'empty']))),
  place(worksPlace({ authorId: 'A5', order: 'cited', page: 1, data: workList(20, 45), status: 'success' }, words(['line', 'range', 'fieldName']))),
  place(resultsPlace({ s, state: 'ready', rows: papers(20), choices: resultsChoices(s, null, choiceWords), paging: { page: 1, perPage: 20, total: 412, hasNext: true } }, words(['range']))),
  place(resultsPlace({ s: { ...s, kind: 'authors' }, state: 'ready', rows: [0, 1, 2].map((i) => researcherEntry(researcher(i), words(['field']))), choices: [], paging: { page: 2, perPage: 20, total: 50, hasNext: false } }, words(['range']))),
  place(topicPlace({ pick: 'T10682' }, { state: 'ready', data: topicData(5) }, words(['count', 'range', 'facts', 'resting', 'missing']))),
  place(topicPlace({ pick: 'T10682' }, { state: 'signed-out', signInHref: '/login' }, words(['count', 'range', 'facts', 'resting', 'missing']))),
  place(reportsPlace(words())),
  place(readPlace({ status: 'ready', papers: works(8) }, words(['field']))),
  place(libraryPlace({}, false, { status: 'ready', items: [1, 2, 3].map((i) => ({ id: `W${2000 + i}`, title: `Kept ${i}`, byline: 'A', status: 'reading' as const, tags: [] })), total: 3, tags: [{ tag: 'methods', count: 2 }] }, words<never>(['status', 'kept', 'keptHere', 'range'], { view: { connections: 'Connections', map: 'Map', export: 'Export' } }))),
  place(libraryPlace({ status: 'done' }, true, { status: 'ready', items: [], total: 0, tags: [] }, words<never>(['status', 'kept', 'keptHere', 'range'], { view: { connections: 'C', map: 'M', export: 'E' } }))),
  place(topicPlace({ pick: 'T10682' }, { state: 'failed' }, words(['count', 'range', 'facts', 'resting', 'missing']))),
  place(resultsPlace({ s, state: 'loading', rows: [], choices: [], paging: { page: 1, perPage: 20, total: 0, hasNext: false } }, words(['range']))),
  place(resultsPlace({ s, state: 'failed', rows: [], choices: [], paging: { page: 1, perPage: 20, total: 0, hasNext: false } }, words(['range']))),
  place(resultsPlace({ s, state: 'ready', rows: [], choices: [], paging: { page: 1, perPage: 20, total: 0, hasNext: false } }, words(['range']))),
  place(libraryPlace({}, false, { status: 'loading' }, words<never>(['status', 'kept', 'keptHere', 'range'], { view: { connections: 'C', map: 'M', export: 'E' } }))),
  place(libraryPlace({}, false, { status: 'failed' }, words<never>(['status', 'kept', 'keptHere', 'range'], { view: { connections: 'C', map: 'M', export: 'E' } }))),
  place(researchersPlace({ data: null, status: 'error' }, words(['line', 'r', 'counts', 'field', 'range', 'empty']))),
  place(researchersPlace({ field: 20, data: register(0, 0), status: 'success' }, words(['line', 'r', 'counts', 'field', 'range', 'empty']))),
  place(worksPlace({ authorId: 'A5', order: 'cited', page: 1, data: workList(0), status: 'success' }, words(['line', 'range', 'fieldName']))),
];

/** The path and sorted search of an address, so `q=a+b` and `q=a%20b` are one. */
const canon = (href: string): string => {
  const u = new URL(href, 'http://x');
  return `${u.pathname.replace(/\/$/, '') || '/'}?${[...u.searchParams.entries()].map(([k, v]) => `${k}=${v}`).sort().join('&')}`;
};

interface Hung {
  href: string;
  title: string;
}

/** What a reader can follow on the wall, in order: the sheets the scene hangs (cut at its capacity), the way back, the neighbours. */
function wall(p: Place): Hung[] {
  const out: Hung[] = [];
  if (p.state === 'ready') {
    for (const sheet of p.sheets.slice(0, placeCapacity(PLACE_ROWS))) {
      const href = sheet.target.kind === 'external' ? sheet.target.href : navOf(sheet.target) ? hrefOfNav(navOf(sheet.target)!) : hrefOf(sheet.target as never);
      if (href) out.push({ href, title: sheet.record.title });
    }
  }
  for (const b of p.back.slice(0, PLACE_BACK_MAX)) out.push({ href: b.href, title: b.title });
  if (p.prev) out.push({ href: p.prev.href, title: p.prev.title });
  if (p.next) out.push({ href: p.next.href, title: p.next.title });
  return out;
}

/** The links of the document, in order. */
function links(html: string): { href: string; text: string }[] {
  return [...html.matchAll(/<a [^>]*?href="([^"]*)"[^>]*>([\s\S]*?)<\/a>/g)].map((m) => ({
    href: (m[1] ?? '').replace(/&amp;/g, '&'),
    text: (m[2] ?? '').replace(/<[^>]*>/g, ' ').replace(/&amp;/g, '&').replace(/\s+/g, ' ').trim(),
  }));
}

const retry = (): void => undefined;
const render = (p: Place): string => renderToString(createElement(PlaceSheet, { place: p, retry }));

/** Where the document and the wall differ, in words; empty when they agree. */
function differences(p: Place, html: string): string[] {
  const hung = wall(p);
  const listed = links(html);
  const out: string[] = [];
  const n = Math.max(hung.length, listed.length);
  for (let i = 0; i < n; i++) {
    const h = hung[i];
    const l = listed[i];
    if (!h) out.push(`document has an extra link ${l?.href}`);
    else if (!l) out.push(`document lacks ${h.href}`);
    else if (canon(h.href) !== canon(l.href)) out.push(`link ${i}: wall ${h.href}, document ${l.href}`);
    else if (!l.text.includes(h.title)) out.push(`link ${i}: wall says "${h.title}", document "${l.text}"`);
  }
  return out;
}

const html = new Map<Place, string>();
const documentOf = (p: Place): string => {
  let h = html.get(p);
  if (!h) html.set(p, (h = render(p)));
  return h;
};

describe('the document lists exactly what the wall hangs', () => {
  it.each(places)('%s', (_name, p) => {
    expect(differences(p, documentOf(p))).toEqual([]);
  });

  it('keeps every place within what the wall holds, so nothing is cut silently', () => {
    for (const [name, p] of places) expect(p.sheets.length, name).toBeLessThanOrEqual(placeCapacity(PLACE_ROWS));
  });

  it('has a place of every kind and state in it, so a new kind of place has to be added here', () => {
    const states = new Set(places.map(([, p]) => p.state));
    expect(states).toEqual(new Set(['ready', 'loading', 'failed', 'empty']));
    const ids = places.map(([, p]) => p.id.split('?')[0]);
    for (const head of ['/rmh-research', '/rmh-research/fields', '/rmh-research/fields/chemistry', '/rmh-research/authors', '/rmh-research/authors/A5/works', '/rmh-research/search', '/rmh-research/topics', '/rmh-research/reports', '/rmh-research/read', '/rmh-research/library'])
      expect(ids, head).toContain(head);
  });

  it('shows a place that is still asking as a loading line, and its blanks lead nowhere', () => {
    const asking = places.filter(([, p]) => p.state === 'loading');
    expect(asking.length).toBeGreaterThanOrEqual(2);
    for (const [name, p] of asking) {
      expect(p.sheets, name).toEqual([]);
      const doc = documentOf(p);
      expect(doc, name).toContain('aria-busy="true"');
      expect(links(doc).map((l) => canon(l.href)), name).toEqual(wall(p).map((h) => canon(h.href)));
    }
  });

  it('makes the one sheet of a failed or empty place the retry, and the document asks again with a button', () => {
    const one = places.filter(([, p]) => p.state === 'failed' || p.state === 'empty');
    expect(one.filter(([, p]) => p.state === 'failed').length).toBeGreaterThanOrEqual(3);
    expect(one.filter(([, p]) => p.state === 'empty').length).toBeGreaterThanOrEqual(2);
    for (const [name, p] of one) {
      expect(p.sheets, name).toHaveLength(1);
      // a sheet the document has no link for goes nowhere on the wall either: it asks again
      expect(p.sheets[0]?.target, name).toEqual({ kind: 'retry' });
      const doc = documentOf(p).replace(/<!-- -->/g, '');
      expect(doc, name).toContain(p.sheets[0]!.record.title);
      if (p.state === 'failed') expect(doc, name).toMatch(/<button[^>]*>[^<]*Try again/);
    }
  });
});

describe('the check itself can fail', () => {
  const [, ready] = places.find(([, p]) => p.id.startsWith('/rmh-research/search') && p.state === 'ready')!;
  const doc = documentOf(ready);
  const items = [...doc.matchAll(/<li[^>]*class="pp-home-sheet"[^>]*>[\s\S]*?<\/li>/g)].map((m) => m[0]);

  it('is clean for the real document', () => {
    expect(items.length).toBeGreaterThan(5);
    expect(differences(ready, doc)).toEqual([]);
  });

  it('reports a document that drops a sheet', () => {
    expect(differences(ready, doc.replace(items[3]!, ''))).not.toEqual([]);
  });

  it('reports a document that lists the sheets in another order', () => {
    expect(differences(ready, doc.replace(items[2]!, '\u0000').replace(items[4]!, items[2]!).replace('\u0000', items[4]!))).not.toEqual([]);
  });

  it('reports a document whose link leads somewhere else', () => {
    const href = links(items[5]!)[0]!.href;
    expect(differences(ready, doc.replace(items[5]!, items[5]!.replace(/href="[^"]*"/, 'href="/rmh-research/elsewhere"')))).not.toEqual([]);
    expect(href).not.toBe('/rmh-research/elsewhere');
  });

  it('reports a wall that hangs more than the document lists', () => {
    const more: Place = { ...ready, sheets: [...ready.sheets, { ...ready.sheets.at(-1)!, record: { ...ready.sheets.at(-1)!.record, id: 'x', title: 'One more' }, target: { kind: 'paper', workId: 'W9999' } }] };
    expect(differences(more, doc)).not.toEqual([]);
  });

  it('cuts at the wall capacity, so a sheet past it is not hung and the document that lists it differs', () => {
    const base = ready.sheets.at(-1)!;
    const over: Place = {
      ...ready,
      sheets: Array.from({ length: placeCapacity(PLACE_ROWS) + 3 }, (_, i) => ({ ...base, record: { ...base.record, id: `over:${i}`, title: `Over ${i}` }, target: { kind: 'paper' as const, workId: `W${5000 + i}` } })),
    };
    expect(wall(over).filter((h) => h.title.startsWith('Over'))).toHaveLength(placeCapacity(PLACE_ROWS));
    expect(differences(over, render(over))).not.toEqual([]);
  });
});
