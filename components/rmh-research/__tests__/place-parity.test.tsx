// @vitest-environment node
/**
 * The flat document and the wall are one list read two ways. Each place's builder makes a `Place`; the room hangs its
 * sheets, and `PlaceSheet` draws the same `Place` as one link per sheet, then the way back and the neighbours. This
 * renders the document for a place of every kind and checks it holds exactly what the wall hangs, in the order it hangs
 * it, and nothing the wall lacks. A builder that hangs a sheet the document cannot reach (or the other way round) fails
 * here.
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
];

/** The path and sorted search of an address, so `q=a+b` and `q=a%20b` are one. */
const canon = (href: string): string => {
  const u = new URL(href, 'http://x');
  return `${u.pathname.replace(/\/$/, '') || '/'}?${[...u.searchParams.entries()].map(([k, v]) => `${k}=${v}`).sort().join('&')}`;
};

/** What the wall hangs, in order, as the addresses a reader can follow. */
function wall(p: Place): { href: string; title: string }[] {
  const out: { href: string; title: string }[] = [];
  if (p.state === 'ready') for (const sheet of p.sheets) {
    const href = sheet.target.kind === 'external' ? sheet.target.href : hrefOf(sheet.target as never);
    if (href) out.push({ href, title: sheet.record.title });
  }
  for (const b of p.back.slice(0, 3)) out.push({ href: b.href, title: b.title });
  if (p.prev) out.push({ href: p.prev.href, title: p.prev.title });
  if (p.next) out.push({ href: p.next.href, title: p.next.title });
  return out;
}

/** What the document lists: every link of the place's lists, in document order. */
function document(p: Place): { href: string; text: string }[] {
  const html = renderToString(createElement(PlaceSheet, { place: p }));
  return [...html.matchAll(/<a [^>]*?href="([^"]*)"[^>]*>([\s\S]*?)<\/a>/g)].map((m) => ({ href: (m[1] ?? '').replace(/&amp;/g, '&'), text: (m[2] ?? '').replace(/<[^>]*>/g, ' ').replace(/&amp;/g, '&').replace(/\s+/g, ' ').trim() }));
}

describe('the document lists exactly what the wall hangs', () => {
  it.each(places)('%s', (_name, p) => {
    const hung = wall(p);
    const listed = document(p);
    if (p.state === 'ready' && p.sheets.length) expect(hung.length).toBeGreaterThanOrEqual(p.sheets.length);
    expect(listed.map((l) => canon(l.href))).toEqual(hung.map((h) => canon(h.href)));
    hung.forEach((h, i) => expect(listed[i]?.text, `${h.href}`).toContain(h.title));
  });

  it('has a place of every kind in it, so a new kind of place has to be added here', () => {
    const states = new Set(places.map(([, p]) => p.state));
    expect(states).toEqual(new Set(['ready', 'failed', 'empty']));
    const ids = places.map(([, p]) => p.id.split('?')[0]);
    for (const head of ['/rmh-research', '/rmh-research/fields', '/rmh-research/fields/chemistry', '/rmh-research/authors', '/rmh-research/authors/A5/works', '/rmh-research/search', '/rmh-research/topics', '/rmh-research/reports', '/rmh-research/read', '/rmh-research/library'])
      expect(ids, head).toContain(head);
  });

  it('fails when the document drops a sheet the wall hangs', () => {
    const [, p] = places[2]!;
    const trimmed: Place = { ...p, sheets: p.sheets.slice(0, -1) };
    expect(document(trimmed).length).toBe(wall(p).length - 1);
    expect(document(trimmed).map((l) => canon(l.href))).not.toEqual(wall(p).map((h) => canon(h.href)));
  });
});
