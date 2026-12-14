/**
 * Papers kept in this browser without an account (user data): the list is versioned and capped, a bad entry is
 * dropped without losing the rest, and the merge on sign-in saves each paper once, carries its shelf over, clears only
 * what landed and loses nothing when the account does not answer.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  dropKeep,
  findKeep,
  KEPT_KEY,
  KEPT_MAX,
  keepInBrowser,
  mergeKeeps,
  mergePatch,
  readKeeps,
  resetKeepsCache,
  updateKeep,
  type BrowserKeep,
  type MergeCalls,
} from '../browser-keeps';
import type { CiteRecord } from '../cite-record';
import type { SavedWorkView } from '../library.contract';

function fakeStorage(): Storage {
  const m = new Map<string, string>();
  return {
    get length() {
      return m.size;
    },
    clear: () => m.clear(),
    getItem: (k: string) => m.get(k) ?? null,
    key: (i: number) => [...m.keys()][i] ?? null,
    removeItem: (k: string) => void m.delete(k),
    setItem: (k: string, v: string) => void m.set(k, v),
  };
}

function rec(id: string, title = `Paper ${id}`): CiteRecord {
  return {
    id,
    title,
    authors: ['Jennifer A. Doudna', 'Emmanuelle Charpentier'],
    moreAuthors: false,
    year: 2014,
    date: '2014-11-28',
    type: 'article',
    venue: 'Science',
    publisher: null,
    biblio: { volume: '346', issue: '6213', firstPage: '1258096', lastPage: null },
    ids: { openalex: id, doi: '10.1126/science.1258096', pmid: null, pmcid: null, arxiv: null },
    url: 'https://doi.org/10.1126/science.1258096',
  };
}

function view(workId: string, over: Partial<SavedWorkView> = {}): SavedWorkView {
  return {
    workId,
    title: `Paper ${workId}`,
    authors: 'J. A. Doudna, E. Charpentier',
    year: 2014,
    venue: 'Science',
    doi: null,
    fieldId: null,
    tags: [],
    note: '',
    status: 'to_read',
    lastPage: null,
    highlights: 0,
    createdAt: '2026-12-14T00:00:00.000Z',
    updatedAt: '2026-12-14T00:00:00.000Z',
    citation: rec(workId),
    ...over,
  };
}

let storage: Storage;

beforeEach(() => {
  storage = fakeStorage();
  vi.stubGlobal('localStorage', storage);
  resetKeepsCache();
});
afterEach(() => {
  vi.unstubAllGlobals();
  resetKeepsCache();
});

describe('browser keeps', () => {
  it('stores a keep under rr-kept at version 1 and reads it back after a reload', () => {
    const out = keepInBrowser(rec('W1'), new Date('2026-12-14T10:00:00Z'));
    expect(out.ok).toBe(true);
    const raw = JSON.parse(storage.getItem(KEPT_KEY) ?? 'null') as { v: number; d: BrowserKeep[] };
    expect(raw.v).toBe(1);
    expect(raw.d[0]).toMatchObject({ id: 'W1', status: 'to_read', note: '', tags: [], page: null, addedAt: '2026-12-14T10:00:00.000Z' });
    resetKeepsCache();
    expect(readKeeps().map((k) => k.id)).toEqual(['W1']);
    expect(findKeep('W1')?.rec.title).toBe('Paper W1');
  });

  it('keeping a paper twice leaves one keep and its shelf as it was', () => {
    keepInBrowser(rec('W1'));
    updateKeep('W1', { status: 'reading', note: 'check figure 3' });
    keepInBrowser(rec('W1'));
    expect(readKeeps()).toHaveLength(1);
    expect(findKeep('W1')).toMatchObject({ status: 'reading', note: 'check figure 3' });
  });

  it('refuses a keep past the cap and says so', () => {
    for (let i = 0; i < KEPT_MAX; i++) expect(keepInBrowser(rec(`W${i + 1}`)).ok).toBe(true);
    expect(keepInBrowser(rec('W999999'))).toEqual({ ok: false, reason: 'full' });
    expect(readKeeps()).toHaveLength(KEPT_MAX);
  });

  it('reads a list written by a newer build as empty, and drops only the bad entries of a damaged one', () => {
    storage.setItem(KEPT_KEY, JSON.stringify({ v: 2, d: [{ id: 'W1', rec: rec('W1') }] }));
    expect(readKeeps()).toEqual([]);
    resetKeepsCache();
    storage.setItem(
      KEPT_KEY,
      JSON.stringify({
        v: 1,
        d: [
          { id: 'W1', rec: rec('W1'), status: 'nonsense', tags: ['  a  b ', 'A B', 42], page: -3 },
          { id: 'W2' },
          { id: 'W3', rec: rec('W9') },
          'junk',
        ],
      }),
    );
    const list = readKeeps();
    expect(list.map((k) => k.id)).toEqual(['W1']);
    expect(list[0]).toMatchObject({ status: 'to_read', tags: ['a b'], page: null, note: '' });
  });

  it('tidies the shelf on change and forgets a dropped keep', () => {
    keepInBrowser(rec('W1'));
    updateKeep('W1', { tags: ['ML', 'ml', ' crispr '], page: 12 });
    expect(findKeep('W1')).toMatchObject({ tags: ['ML', 'crispr'], page: 12 });
    expect(updateKeep('W404', { page: 3 })).toBeUndefined();
    dropKeep('W1');
    expect(readKeeps()).toEqual([]);
  });
});

describe('the merge into an account', () => {
  it('joins the shelf without losing anything the member wrote in either place', () => {
    const keep = { ...keepFixture('W1'), tags: ['ml', 'crispr'], note: 'mine', status: 'reading' as const, page: 7 };
    expect(mergePatch(view('W1', { tags: ['ML'], note: 'theirs', status: 'to_read' }), keep)).toEqual({
      tags: ['ML', 'crispr'],
      note: 'theirs\n\nmine',
      status: 'reading',
      page: 7,
    });
    // Already there: nothing to change.
    expect(mergePatch(view('W1', { tags: ['ML', 'crispr'], note: 'theirs\n\nmine', status: 'done', lastPage: 3 }), keep)).toBeNull();
  });

  it('saves each kept paper once, carries the shelf, and clears this browser after success', async () => {
    keepInBrowser(rec('W1'));
    keepInBrowser(rec('W2'));
    updateKeep('W2', { tags: ['to cite'], page: 4 });
    const save = vi.fn(async (id: string) => ({ item: view(id) }));
    const update = vi.fn(async (p: { id: string }) => ({ item: view(p.id) }));
    const calls: MergeCalls = { save, update };
    const [a, b] = await Promise.all([mergeKeeps(calls), mergeKeeps(calls)]);
    expect(a).toBe(b);
    expect(a).toEqual({ merged: ['W1', 'W2'], failed: [] });
    expect(save.mock.calls.map((c) => c[0])).toEqual(['W1', 'W2']);
    expect(update).toHaveBeenCalledTimes(1);
    expect(update).toHaveBeenCalledWith({ id: 'W2', tags: ['to cite'], lastPage: 4 });
    expect(readKeeps()).toEqual([]);
    resetKeepsCache();
    expect(readKeeps()).toEqual([]);
  });

  it('keeps every paper whose save or shelf change failed, and drops the rest', async () => {
    keepInBrowser(rec('W1'));
    keepInBrowser(rec('W2'));
    keepInBrowser(rec('W3'));
    updateKeep('W3', { note: 'a note' });
    const save = vi.fn(async (id: string) => {
      if (id === 'W2') throw new Error('502');
      return { item: view(id) };
    });
    const update = vi.fn(async () => {
      throw new Error('offline');
    });
    const out = await mergeKeeps({ save, update });
    expect(out).toEqual({ merged: ['W1'], failed: ['W2', 'W3'] });
    expect(readKeeps().map((k) => k.id).sort()).toEqual(['W2', 'W3']);
    expect(findKeep('W3')?.note).toBe('a note');
  });
});

function keepFixture(id: string): BrowserKeep {
  return { id, rec: rec(id), status: 'to_read', note: '', tags: [], page: null, addedAt: '2026-12-14T00:00:00.000Z' };
}
