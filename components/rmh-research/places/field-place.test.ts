import { describe, expect, it } from 'vitest';
import { placeIdOf, rankOf } from '../silo/place';
import type { SiloEntry } from '../silo/silo-data';
import { placeCapacity, PLACE_ROWS, PLACE_ROWS_LITE } from '../silo/silo-math';
import { fieldPlace, FIELD_PAPERS_MAX, FIELD_TOPICS_MAX, topicHref, type FieldPlaceWords } from './field-place';

const words: FieldPlaceWords = {
  title: 'Chemistry',
  line: 'Physical sciences',
  fields: 'Fields',
  lobby: 'RMH Research',
  topic: 'Topic',
  researcher: 'Researcher',
  researchers: 'Researchers in Chemistry',
  works: (n) => `${n} works`,
  failed: 'The feed did not answer.',
  none: 'Nothing counted yet.',
};
const field = { id: 16, slug: 'chemistry' };
const paper = (i: number): SiloEntry => ({
  record: { id: `fields:paper:W${i}`, kind: 'Paper', title: `Paper ${i}`, meta: '', open: 'go' },
  target: { kind: 'paper', workId: `W${i}` },
});
const many = (n: number) => Array.from({ length: n }, (_, i) => paper(i));
const topics = (n: number) => Array.from({ length: n }, (_, i) => ({ name: `topic ${i}`, count: 100 - i }));

describe('the field place', () => {
  it('is the address the router calls the place, one level under Fields', () => {
    const p = fieldPlace(field, { status: 'loading' }, words);
    expect(p.id).toBe(placeIdOf('/rmh-research/fields/chemistry'));
    expect(p.rank).toEqual(rankOf(p.id));
    expect(p.back.map((b) => b.href)).toEqual(['/rmh-research/fields', '/rmh-research']);
    expect(p.prev).toBeUndefined();
    expect(p.next).toBeUndefined();
  });

  it('hangs papers, then topics, then the researchers, within a phone wall', () => {
    const p = fieldPlace(field, { status: 'ready', papers: many(30), topics: topics(30) }, words);
    expect(p.state).toBe('ready');
    const roles = p.sheets.map((s) => s.role);
    expect(roles.filter((r) => r === 'leaf')).toHaveLength(FIELD_PAPERS_MAX);
    expect(roles.filter((r) => r === 'place')).toHaveLength(FIELD_TOPICS_MAX + 1);
    expect(roles.indexOf('place')).toBe(FIELD_PAPERS_MAX);
    expect(p.sheets.length).toBeLessThanOrEqual(placeCapacity(PLACE_ROWS_LITE));
    expect(p.sheets.length).toBeLessThanOrEqual(placeCapacity(PLACE_ROWS));
    expect(new Set(p.sheets.map((s) => s.record.id)).size).toBe(p.sheets.length);
    expect(p.sheets.some((s) => s.role === 'choice')).toBe(false);
  });

  it('sends a topic to a search inside the field and the last sheet to its researchers', () => {
    const p = fieldPlace(field, { status: 'ready', papers: many(1), topics: [{ name: 'Organic & green', count: 7 }] }, words);
    const tp = p.sheets[1]!;
    expect(tp.target).toEqual({ kind: 'href', href: topicHref('Organic & green', 16) });
    expect(tp.target).toEqual({ kind: 'href', href: '/rmh-research/search?q=Organic+%26+green&field=16&sort=cited' });
    expect(tp.record.meta).toBe('7 works');
    expect(p.sheets.at(-1)?.target).toEqual({ kind: 'href', href: '/rmh-research/authors?field=16' });
    expect(p.sheets.at(-1)?.record.title).toBe('Researchers in Chemistry');
  });

  it('drops a repeated paper and a repeated or empty topic', () => {
    const p = fieldPlace(field, { status: 'ready', papers: [paper(1), paper(1), paper(2)], topics: [{ name: 'a', count: 1 }, { name: ' a ', count: 2 }, { name: ' ', count: 3 }] }, words);
    expect(p.sheets).toHaveLength(2 + 1 + 1);
  });

  it('is blanks while loading and one sheet when failed or empty', () => {
    expect(fieldPlace(field, { status: 'loading' }, words)).toMatchObject({ state: 'loading', sheets: [] });
    const failed = fieldPlace(field, { status: 'failed' }, words);
    expect(failed.state).toBe('failed');
    expect(failed.sheets).toHaveLength(1);
    expect(failed.sheets[0]?.record.title).toBe(words.failed);
    expect(failed.sheets[0]?.target).toEqual({ kind: 'retry' });
    const none = fieldPlace(field, { status: 'ready', papers: [], topics: [] }, words);
    expect(none.state).toBe('empty');
    expect(none.sheets).toHaveLength(1);
    expect(none.sheets[0]?.record.title).toBe(words.none);
  });
});
