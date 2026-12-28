/**
 * The saved library's pure parts and schemas (user data): tags are tidied and deduplicated the way the contract says,
 * the list cursor reads back exactly and refuses anything else, a stored row maps to the view the page shows, and the
 * snapshot taken from a paper fits its columns.
 */
import type { Db } from '@/lib/db';
import { describe, expect, it } from 'vitest';
import { CITE_FORMATS } from '../cite';
import type { CiteRecord } from '../cite-record';
import { LIBRARY_LIMITS, LIBRARY_SORTS, type LibrarySort } from '../library.contract';
import {
  adoptLibraryCasing,
  bylineOf,
  citationOf,
  clip,
  cursorFor,
  decodeCursor,
  dedupeTags,
  encodeCursor,
  keysetWhere,
  normaliseTag,
  normaliseWorkId,
  parseIdList,
  shortName,
  snapshotOf,
  toSavedWorkView,
} from '../library/model';
import {
  libraryExportQuery,
  libraryItemQuery,
  libraryListQuery,
  librarySaveBody,
  libraryUpdateBody,
} from '../library/schemas';
import type { Work } from '../scholar/types';

type ResearchSavedWork = Db.Row<'researchSavedWork'>;

const WORK: Work = {
  id: 'W2045435533',
  title: 'A Programmable Dual-RNA-Guided DNA Endonuclease in Adaptive Bacterial Immunity',
  year: 2012,
  date: '2012-08-17',
  type: 'article',
  venue: 'Science',
  authors: [
    { id: 'A1', name: 'Martin Jinek', orcid: null, institutions: [] },
    { id: 'A2', name: 'Krzysztof Chylinski', orcid: null, institutions: [] },
    { id: 'A3', name: 'Ines Fonfara', orcid: null, institutions: [] },
    { id: 'A4', name: 'Jennifer A. Doudna', orcid: null, institutions: [] },
  ],
  moreAuthors: false,
  citedBy: 15000,
  field: { id: 13, name: 'Biochemistry, Genetics and Molecular Biology' },
  ids: { openalex: 'W2045435533', doi: '10.1126/science.1225829', pmid: '22745249', pmcid: null, arxiv: null },
  locations: { pdfUrl: null, landingUrl: 'https://www.science.org/doi/10.1126/science.1225829', isOpenAccess: false, oaStatus: 'closed', readable: false },
  source: 'openalex',
  abstract: null,
  topics: [],
  keywords: [],
  biblio: { volume: '337', issue: '6096', firstPage: '816', lastPage: '821' },
  publisher: 'AAAS',
  citesByYear: [],
  referenceCount: 0,
  related: [],
  language: 'en',
  retracted: false,
};

function rowOf(work: Work, extra: Partial<ResearchSavedWork> = {}): ResearchSavedWork {
  const snap = snapshotOf(work);
  return {
    id: 'clx0row0000001',
    userId: 'user-1',
    workId: work.id,
    ...snap,
    citation: snap.citation as unknown as ResearchSavedWork['citation'],
    tags: ['CRISPR'],
    note: 'Read the methods.',
    status: 'reading',
    lastPage: 4,
    createdAt: new Date('2026-12-01T10:00:00.123Z'),
    updatedAt: new Date('2026-12-02T11:30:00.456Z'),
    ...extra,
  };
}

describe('tags', () => {
  it('tidies a tag: NFC, trimmed, inner whitespace closed up', () => {
    expect(normaliseTag('  machine \t  learning \n')).toBe('machine learning');
    expect(normaliseTag('café')).toBe('café');
  });

  it('dedupes ignoring case and keeps the first spelling written', () => {
    expect(dedupeTags(['ML', 'Genomics', 'ml', 'GENOMICS', 'Ml'])).toEqual(['ML', 'Genomics']);
  });

  it('adopts the spelling the library already uses, then dedupes', () => {
    const existing = new Map([['ml', 'ML']]);
    expect(adoptLibraryCasing(['ml', 'Deep', 'Ml'], existing)).toEqual(['ML', 'Deep']);
  });

  it('the update schema trims, dedupes and holds each tag to 1 to 40 characters', () => {
    const ok = libraryUpdateBody.parse({ id: 'w12', tags: ['  CRISPR ', 'crispr', 'gene  editing'] });
    expect(ok.tags).toEqual(['CRISPR', 'gene editing']);
    expect(libraryUpdateBody.safeParse({ id: 'W12', tags: ['   '] }).success).toBe(false);
    expect(libraryUpdateBody.safeParse({ id: 'W12', tags: ['x'.repeat(41)] }).success).toBe(false);
    expect(libraryUpdateBody.safeParse({ id: 'W12', tags: [`  ${'x'.repeat(40)}  `] }).success).toBe(true);
    expect(libraryUpdateBody.safeParse({ id: 'W12', tags: ['a\u0007b'] }).success).toBe(false);
  });

  it('refuses more than 20 tags', () => {
    const tags = Array.from({ length: LIBRARY_LIMITS.tags + 1 }, (_, i) => `t${i}`);
    expect(libraryUpdateBody.safeParse({ id: 'W12', tags }).success).toBe(false);
    expect(libraryUpdateBody.safeParse({ id: 'W12', tags: tags.slice(1) }).success).toBe(true);
  });
});

describe('schemas', () => {
  it('normalises a saved address and refuses any other kind', () => {
    expect(libraryItemQuery.parse({ id: ' w2045435533 ' }).id).toBe('W2045435533');
    expect(libraryItemQuery.parse({ id: 'PMID:22745249' }).id).toBe('pmid:22745249');
    expect(libraryItemQuery.safeParse({ id: 'doi:10.1126/science.1225829' }).success).toBe(false);
    expect(libraryItemQuery.safeParse({ id: 'W1' }).success).toBe(false);
    expect(libraryItemQuery.safeParse({ id: 'A2045435533' }).success).toBe(false);
  });

  it('saving takes any address the sources resolve, but no markup or whitespace', () => {
    expect(librarySaveBody.safeParse({ id: 'doi:10.1126/science.1225829' }).success).toBe(true);
    expect(librarySaveBody.safeParse({ id: 'W1 W2' }).success).toBe(false);
    expect(librarySaveBody.safeParse({ id: '<script>' }).success).toBe(false);
  });

  it('holds the page size to 1 to 50, coercing the query string', () => {
    expect(libraryListQuery.parse({ limit: '50' }).limit).toBe(50);
    expect(libraryListQuery.safeParse({ limit: '0' }).success).toBe(false);
    expect(libraryListQuery.safeParse({ limit: '51' }).success).toBe(false);
    expect(libraryListQuery.parse({ field: '17' }).field).toBe(17);
    expect(libraryListQuery.safeParse({ sort: 'cited' }).success).toBe(false);
    expect(libraryListQuery.safeParse({ status: 'archived' }).success).toBe(false);
  });

  it('holds the note and the last page to their limits; null clears the page', () => {
    expect(libraryUpdateBody.safeParse({ id: 'W12', note: 'x'.repeat(LIBRARY_LIMITS.note) }).success).toBe(true);
    expect(libraryUpdateBody.safeParse({ id: 'W12', note: 'x'.repeat(LIBRARY_LIMITS.note + 1) }).success).toBe(false);
    expect(libraryUpdateBody.safeParse({ id: 'W12', lastPage: 0 }).success).toBe(false);
    expect(libraryUpdateBody.safeParse({ id: 'W12', lastPage: 100_001 }).success).toBe(false);
    expect(libraryUpdateBody.safeParse({ id: 'W12', lastPage: 2.5 }).success).toBe(false);
    expect(libraryUpdateBody.parse({ id: 'W12', lastPage: null }).lastPage).toBeNull();
  });

  it('exports in the three formats the exporter knows, and only a well-formed id list', () => {
    expect(libraryExportQuery.shape.format.options).toEqual([...CITE_FORMATS]);
    expect(libraryExportQuery.safeParse({ format: 'ris', ids: 'W12,pmid:9' }).success).toBe(true);
    expect(libraryExportQuery.safeParse({ format: 'ris', ids: 'W12,doi:10.1/x' }).success).toBe(false);
    expect(libraryExportQuery.safeParse({ format: 'endnote' }).success).toBe(false);
  });
});

describe('parseIdList', () => {
  it('normalises, drops repeats and blanks', () => {
    expect(parseIdList(' w12, PMID:9 ,,W12 ')).toEqual(['W12', 'pmid:9']);
  });

  it('refuses a malformed entry, an empty list and more than 500 ids', () => {
    expect(parseIdList('W12,nope')).toBeNull();
    expect(parseIdList(' , ')).toBeNull();
    const many = Array.from({ length: LIBRARY_LIMITS.exportIds + 1 }, (_, i) => `W${100 + i}`).join(',');
    expect(parseIdList(many)).toBeNull();
    expect(parseIdList(many.split(',').slice(1).join(','))).toHaveLength(LIBRARY_LIMITS.exportIds);
  });

  it('normaliseWorkId gives the stored spelling', () => {
    expect(normaliseWorkId('w99')).toBe('W99');
    expect(normaliseWorkId('PmId:5')).toBe('pmid:5');
  });
});

describe('cursor', () => {
  const row = rowOf(WORK, { title: 'Ünïcödé “quoted” title, with commas', year: 2012 });

  it.each(LIBRARY_SORTS.map((s) => [s]))('reads back exactly for sort %s', (sort: LibrarySort) => {
    const c = cursorFor(row, sort);
    const raw = encodeCursor(c);
    expect(raw).toMatch(/^[A-Za-z0-9_-]+$/);
    expect(decodeCursor(raw, sort)).toEqual(c);
  });

  it('keeps millisecond timestamps, so ties are settled by the id and not lost to rounding', () => {
    const c = decodeCursor(encodeCursor(cursorFor(row, 'added')), 'added');
    expect(c?.value).toBe('2026-12-01T10:00:00.123Z');
  });

  it('carries an undated paper as null', () => {
    const c = cursorFor(rowOf(WORK, { year: null }), 'year');
    expect(decodeCursor(encodeCursor(c), 'year')).toEqual({ sort: 'year', value: null, id: row.id });
  });

  it('refuses a cursor made for another sort', () => {
    expect(decodeCursor(encodeCursor(cursorFor(row, 'added')), 'updated')).toBeNull();
    expect(decodeCursor(encodeCursor(cursorFor(row, 'title')), 'year')).toBeNull();
  });

  it('refuses garbage and tampering', () => {
    expect(decodeCursor('not a cursor!', 'added')).toBeNull();
    expect(decodeCursor('', 'added')).toBeNull();
    const forge = (v: unknown) => btoa(JSON.stringify(v)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
    expect(decodeCursor(forge(['added', 'yesterday', 'abc']), 'added')).toBeNull();
    expect(decodeCursor(forge(['year', '2012', 'abc']), 'year')).toBeNull();
    expect(decodeCursor(forge(['year', 2012.5, 'abc']), 'year')).toBeNull();
    expect(decodeCursor(forge(['title', 'x', "abc' OR 1=1"]), 'title')).toBeNull();
    expect(decodeCursor(forge(['title', 'x']), 'title')).toBeNull();
    expect(decodeCursor(forge({ sort: 'title' }), 'title')).toBeNull();
  });

  it('starts the next page strictly after the cursor, undated papers last', () => {
    expect(keysetWhere({ sort: 'year', value: 2012, id: 'b' })).toEqual({
      OR: [{ year: { lt: 2012 } }, { year: null }, { year: 2012, id: { lt: 'b' } }],
    });
    expect(keysetWhere({ sort: 'year', value: null, id: 'b' })).toEqual({ year: null, id: { lt: 'b' } });
    expect(keysetWhere({ sort: 'title', value: 'M', id: 'b' })).toEqual({
      OR: [{ title: { gt: 'M' } }, { title: 'M', id: { gt: 'b' } }],
    });
    const at = new Date('2026-12-01T10:00:00.123Z');
    expect(keysetWhere({ sort: 'added', value: at.toISOString(), id: 'b' })).toEqual({
      OR: [{ createdAt: { lt: at } }, { createdAt: at, id: { lt: 'b' } }],
    });
  });
});

describe('snapshot and view', () => {
  it('cuts the byline: three names in full, past that two and et al.', () => {
    expect(bylineOf(['Jennifer A. Doudna', 'Emmanuelle Charpentier'], false)).toBe('J. Doudna, E. Charpentier');
    expect(bylineOf(['A Bee', 'C Dee', 'E Eff'], false)).toBe('A. Bee, C. Dee, E. Eff');
    expect(bylineOf(WORK.authors.map((a) => a.name), false)).toBe('M. Jinek, K. Chylinski et al.');
    expect(bylineOf(['Jennifer A. Doudna'], true)).toBe('J. Doudna et al.');
    expect(bylineOf([], false)).toBe('');
    expect(shortName('CRISPR Consortium')).toBe('CRISPR Consortium');
    expect(shortName('Doudna JA')).toBe('J. Doudna');
  });

  it('snapshots what the sources gave, sized to the columns', () => {
    const snap = snapshotOf(WORK);
    expect(snap).toMatchObject({
      title: WORK.title,
      authors: 'M. Jinek, K. Chylinski et al.',
      year: 2012,
      venue: 'Science',
      doi: '10.1126/science.1225829',
      fieldId: 13,
    });
    expect(snap.citation.id).toBe('W2045435533');
    expect(snap.citation.authors).toHaveLength(4);

    const long = snapshotOf({ ...WORK, title: 'T'.repeat(900), venue: 'V'.repeat(400), ids: { ...WORK.ids, doi: `10.1/${'x'.repeat(220)}` } });
    expect(long.title).toHaveLength(600);
    expect(long.title.endsWith('…')).toBe(true);
    expect(long.venue).toHaveLength(300);
    // A cut DOI would be a wrong DOI, so the column is left empty and the citation keeps it whole.
    expect(long.doi).toBeNull();
    expect(long.citation.ids.doi).toHaveLength(225);
  });

  it('clip never splits a surrogate pair', () => {
    const cut = clip(`${'a'.repeat(8)}😀😀`, 10);
    expect(cut).toBe(`${'a'.repeat(8)}…`);
  });

  it('maps a row to the view with ISO dates and the stored citation', () => {
    const view = toSavedWorkView(rowOf(WORK));
    expect(view).toEqual({
      workId: 'W2045435533',
      title: WORK.title,
      authors: 'M. Jinek, K. Chylinski et al.',
      year: 2012,
      venue: 'Science',
      doi: '10.1126/science.1225829',
      fieldId: 13,
      tags: ['CRISPR'],
      note: 'Read the methods.',
      status: 'reading',
      lastPage: 4,
      highlights: 0,
      createdAt: '2026-12-01T10:00:00.123Z',
      updatedAt: '2026-12-02T11:30:00.456Z',
      citation: snapshotOf(WORK).citation,
    });
    // The view is plain JSON: it survives the wire unchanged.
    expect(JSON.parse(JSON.stringify(view))).toEqual(view);
  });

  it('carries the highlight count a library query includes', () => {
    expect(toSavedWorkView({ ...rowOf(WORK), _count: { highlights: 7 } }).highlights).toBe(7);
  });

  it('cites a row whose stored citation is unreadable from its own columns', () => {
    const rec: CiteRecord = citationOf(rowOf(WORK, { workId: 'pmid:22745249', citation: { broken: true } }));
    expect(rec).toMatchObject({
      id: 'pmid:22745249',
      title: WORK.title,
      year: 2012,
      venue: 'Science',
      ids: { openalex: null, pmid: '22745249', doi: '10.1126/science.1225829' },
      url: 'https://doi.org/10.1126/science.1225829',
    });
  });
});
