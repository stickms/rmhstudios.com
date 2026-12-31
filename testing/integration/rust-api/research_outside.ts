import Redis from 'ioredis';
import type { Case, Domain, World } from './cases';
import { put } from './rows';

/**
 * RMH Research's endpoints that ask OpenAlex. Nothing here may reach it: the day is marked as refused for every call
 * and the source as resting, both in Redis, where both servers look before they send. Only what is answered then, or
 * before any asking, is compared.
 */
let redis: Redis | undefined;
let waited = false;
/** 2100-01-01, so that both servers say the same moment. */
const UNTIL = 4102444800000;

async function closed() {
  if (!process.env.REDIS_URL) throw new Error('these cases need Redis, or OpenAlex would be asked');
  redis ??= new Redis(process.env.REDIS_URL);
  await redis.set('rr:oa:b:out', JSON.stringify({ until: UNTIL, scope: 'all' }), 'PX', 60_000);
  await redis.set('rr:src:openalex:cool', String(UNTIL), 'PX', 60_000);
  // A server keeps its copy of the day's figures for two seconds.
  if (!waited) await new Promise((resolve) => setTimeout(resolve, 2_100));
  waited = true;
}

/** Crossref is resting, so that nothing is sent to it. */
async function crossrefResting() {
  await closed();
  await redis!.set('rr:src:crossref:cool', String(UNTIL), 'PX', 60_000);
}

/** Every index is resting, so that a paper's record can only come from what is kept. */
async function allResting() {
  await closed();
  for (const source of ['crossref', 'datacite', 'arxiv', 'pubmed', 'opencitations', 'wikidata', 'ror']) {
    await redis!.set(`rr:src:${source}:cool`, String(UNTIL), 'PX', 60_000);
  }
}

/** A record both servers find kept, as `fullWork` keeps it. */
async function keptWork(world: World) {
  await papers(world);
  await allResting();
  const work = {
    id: 'W90',
    title: '  Kept \u{1F600} paper ',
    year: 2020,
    date: '2020-01-02',
    type: 'article',
    venue: ' Nature ',
    authors: ['Jennifer A. Doudna', 'van Gogh, Vincent, Jr.', 'Smith IV', '王 小明'].map((name) => ({
      id: null,
      name,
      orcid: null,
      institutions: [],
    })),
    moreAuthors: false,
    citedBy: 3,
    field: { id: 17, name: 'Computer Science' },
    ids: {
      openalex: 'W90',
      doi: '10.1000/kept',
      pmid: null,
      pmcid: null,
      arxiv: null,
    },
    locations: {
      pdfUrl: null,
      landingUrl: null,
      isOpenAccess: false,
      oaStatus: null,
      readable: false,
    },
    source: 'openalex',
    kind: 'article',
    retracted: false,
    abstract: 'Words.',
    topics: [],
    keywords: [],
    biblio: { volume: '1', issue: null, firstPage: '2', lastPage: null },
    publisher: 'A Press',
    citesByYear: [],
    referenceCount: 0,
    related: [],
    language: 'en',
    versions: [],
    copies: [],
    provenance: {
      record: 'openalex',
      abstract: 'openalex',
      citedBy: 'openalex',
    },
  };
  await redis!.set('rr:work:v3:w90', JSON.stringify({ v: work, freshUntil: UNTIL }), 'PX', 60_000);
}

const SAVED_ROWS = () => [
  {
    text: `select "workId", title, authors, year, venue, doi, "fieldId", citation, tags, note, status
      from research_saved_work order by "workId", "userId"`,
  },
  {
    text: `select page, "startOffset", "endPage", "endOffset", exact, prefix, suffix, section, origin, tag, note
      from research_highlight order by page, "startOffset", exact`,
  },
];

/** Two papers at one moment with one key, others of every kind, and two passages. */
async function papers({ db, ids }: World) {
  const at = '2026-01-02T03:04:05.000Z';
  const kept = {
    id: 'W77',
    title: 'A <i>study</i> of "quotes", = and \u{1F600}',
    authors: ['Jennifer A. Doudna', 'van Gogh, Vincent, Jr.', 'Smith IV', 'The X Consortium', '王 小明'],
    moreAuthors: false,
    year: 2014,
    date: '2014-11-28',
    type: 'article',
    venue: 'Science',
    publisher: null,
    biblio: {
      volume: '346',
      issue: '6213',
      firstPage: '1258096-1258099',
      lastPage: null,
    },
    ids: {
      openalex: 'W77',
      doi: '10.1126/science.1258096',
      pmid: '25430774',
      pmcid: null,
      arxiv: null,
    },
    url: 'https://doi.org/10.1126/science.1258096',
  };
  const types = ['preprint', 'book', 'book-chapter', 'dissertation', 'dataset'];
  const papers = [
    kept,
    { ...kept, id: 'W78' },
    ...types.map((type, n) => ({
      ...kept,
      id: `W8${n}`,
      type,
      publisher: 'A Press',
      url: 'https://example.org/x',
    })),
  ];
  await put(
    db,
    'research_saved_work',
    papers.map((citation) => ({
      id: `rrx${citation.id}`,
      userId: ids.member,
      workId: citation.id,
      title: citation.title,
      authors: 'J. Doudna et al.',
      doi: citation.ids.doi,
      citation,
      tags: ['x'],
      createdAt: at,
      updatedAt: at,
    })),
  );
  await put(
    db,
    'research_highlight',
    ['=first', 'second, with *marks*'].map((exact, n) => ({
      id: `rrxh${n}`,
      userId: ids.member,
      savedWorkId: 'rrxW77',
      page: 1,
      startOffset: n,
      endPage: 1,
      endOffset: 9,
      exact,
      origin: n ? 'passage' : 'member',
      tag: n ? 'finding' : 'none',
      note: n ? 'a "note"' : '',
      section: n ? 'Methods' : null,
      createdAt: at,
      updatedAt: at,
    })),
  );
}

const EXPORT = '/api/research/library/export';
const QUOTES = '/api/research/highlights/export';

const asks = (endpoint: string, paths: string[]): Case => ({
  endpoint,
  fresh: true,
  before: closed,
  paths,
});

const WORKS = '/api/research/researcher/works';
const CITATIONS = '/api/research/work/citations';

export const researchOutside: Domain = {
  name: 'research_outside',
  cases: [
    {
      endpoint: 'GET /api/research/library/export',
      before: papers,
      paths: [
        EXPORT,
        `${EXPORT}?format=txt`,
        `${EXPORT}?format=bibtex`,
        `${EXPORT}?format=ris`,
        `${EXPORT}?format=csl-json`,
        `${EXPORT}?format=ris&tag=x&status=to_read`,
        `${EXPORT}?format=ris&ids=w77,W80`,
        `${EXPORT}?format=ris&ids=nope`,
        `${EXPORT}?format=csl-json&tag=none-such`,
      ],
    },
    {
      endpoint: 'GET /api/research/highlights/export',
      before: papers,
      paths: [
        QUOTES,
        `${QUOTES}?format=csv`,
        `${QUOTES}?format=csv&tag=finding`,
        ...['apa', 'mla', 'chicago', 'harvard', 'vancouver', 'ieee'].map(
          (style) => `${QUOTES}?format=md&style=${style}`,
        ),
      ],
    },
    {
      endpoint: 'POST /api/research/watches',
      paths: ['/api/research/watches'],
      before: closed,
      // No name can be asked for, so nothing is written: every answer is a refusal.
      bodies: [
        {},
        { pick: '' },
        { pick: 'A B' },
        { pick: 'ab,cd,ef,gh' },
        { pick: 'T12' },
        { pick: ' medieval-trade,T12 ' },
      ],
      rows: () => [{ text: 'select * from research_watch order by id' }],
    },
    {
      endpoint: 'GET /api/research/work/notices',
      fresh: true,
      before: crossrefResting,
      paths: [
        '/api/research/work/notices',
        '/api/research/work/notices?doi=nothing',
        '/api/research/work/notices?doi=10.1000/a/../b',
        '/api/research/work/notices?doi=10.1000/resting',
      ],
    },
    {
      endpoint: 'GET /api/research/library/notices',
      fresh: true,
      before: crossrefResting,
      paths: ['/api/research/library/notices'],
      // The moment of the asking.
      unstable: ['readAt'],
    },
    {
      endpoint: 'GET /api/research/work',
      fresh: true,
      before: keptWork,
      paths: [
        '/api/research/work',
        '/api/research/work?id=x',
        '/api/research/work?id=a%20b',
        '/api/research/work?id=nothing-known',
        '/api/research/work?id=W90',
        '/api/research/work?id=w90',
        '/api/research/work?id=W12',
        '/api/research/work?id=doi:10.1000/resting',
        '/api/research/work?id=pmid:5',
        '/api/research/work?id=arxiv:2101.00001',
      ],
    },
    {
      endpoint: 'POST /api/research/library',
      paths: ['/api/research/library'],
      before: keptWork,
      bodies: [{}, { id: 'x' }, { id: 'a b' }, { id: 'nothing-known' }, { id: 'W90' }, { id: ' w90 ' }, { id: 'W12' }],
      rows: SAVED_ROWS,
      unstable: ['createdAt', 'updatedAt'],
    },
    {
      endpoint: 'POST /api/research/highlights',
      paths: ['/api/research/highlights'],
      before: keptWork,
      bodies: [
        {},
        { work: 'W77' },
        ...[
          {},
          { exact: 'ab' },
          { page: 0 },
          { endOffset: 0, startOffset: 5 },
          { origin: 'other' },
          { tag: 'loud' },
          { section: ' ' },
          { section: ' Methods ', tag: 'finding', note: ' n ', prefix: ' p' },
          { work: 'W90' },
          { work: 'W12' },
          { work: 'doi:10.1000/x' },
        ].map((change) => ({
          work: 'W77',
          page: 2,
          startOffset: 1,
          endPage: 2,
          endOffset: 9,
          exact: '  words kept  ',
          origin: 'member',
          ...change,
        })),
      ],
      rows: SAVED_ROWS,
      unstable: ['id', 'createdAt', 'updatedAt'],
    },
    asks('GET /api/research/work/time', [
      '/api/research/work/time',
      '/api/research/work/time?id=x',
      '/api/research/work/time?id=W12',
      '/api/research/work/time?id=nothing-known',
    ]),
    {
      endpoint: 'GET /api/research/count',
      fresh: true,
      before: allResting,
      paths: [
        '/api/research/count',
        '/api/research/count?q=crispr',
        '/api/research/count?q=crispr%20AND%20cas9',
        '/api/research/count?field=17&from=2000&type=article&oa=1',
        '/api/research/count?type=software',
        '/api/research/count?source=pubmed',
        '/api/research/count?source=pubmed&q=crispr',
        '/api/research/count?source=scholar',
        '/api/research/count?from=1400',
        '/api/research/count?oa=0',
      ],
      // The moment of the asking.
      unstable: ['readAt'],
    },
    {
      endpoint: 'GET /api/research/researcher/facts',
      fresh: true,
      before: allResting,
      paths: [
        '/api/research/researcher/facts',
        '/api/research/researcher/facts?id=W12',
        '/api/research/researcher/facts?id=A12',
        '/api/research/researcher/facts?id=a12&lang=fr-CA',
        '/api/research/researcher/facts?id=A12&lang=FR',
      ],
    },
    asks('GET /api/research/researcher', [
      '/api/research/researcher',
      '/api/research/researcher?id=x',
      '/api/research/researcher?id=a%20b',
      '/api/research/researcher?id=%3Cx%3E',
      // No address of a researcher: not found without asking.
      '/api/research/researcher?id=W12',
      '/api/research/researcher?id=orcid:12',
    ]),
    asks('GET /api/research/researcher/works', [
      WORKS,
      `${WORKS}?id=W12`,
      `${WORKS}?id=A12&page=0`,
      `${WORKS}?id=A12&page=51`,
      `${WORKS}?id=A12&sort=old`,
      // The top form has one page: the second is empty, with when to ask again.
      `${WORKS}?id=A12&page=2`,
      `${WORKS}?id=a12&page=2&sort=newest`,
    ]),
    asks('GET /api/research/work/citations', [
      CITATIONS,
      `${CITATIONS}?id=W12`,
      `${CITATIONS}?id=W12&dir=up`,
      `${CITATIONS}?id=W12&dir=cited-by&page=2`,
      `${CITATIONS}?id=w12&dir=references&page=3`,
      `${CITATIONS}?id=nothing-known&dir=references`,
    ]),
    asks('GET /api/research/pulse', ['/api/research/pulse']),
    asks('GET /api/research/field', [
      '/api/research/field',
      '/api/research/field?slug=x',
      '/api/research/field?slug=no-such-field',
    ]),
    asks('GET /api/research/suggest', [
      '/api/research/suggest',
      '/api/research/suggest?q=%20',
      '/api/research/suggest?q=a',
      '/api/research/suggest?q=crispr',
      `/api/research/suggest?q=${'x'.repeat(81)}`,
    ]),
  ],
};
