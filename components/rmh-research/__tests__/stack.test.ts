// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { herePath, hrefOf, itemOf, stackOf, type StackEntry } from '../paper/stack';

const paper = (id: string): StackEntry => ({ record: { title: `Paper ${id}`, kind: 'Paper' }, target: { kind: 'paper', workId: id }, role: 'leaf' });
const ext: StackEntry = { record: { title: 'Elsewhere', kind: 'Link' }, target: { kind: 'external', href: 'https://example.org' }, role: 'leaf' };
const door: StackEntry = { record: { title: 'Fields', kind: '' }, target: { kind: 'page', page: 'fields' }, role: 'place' };
const here = (path: string, search = '') => herePath(path, search);

describe('the stack', () => {
  it('gives a researcher, a field and a page their addresses and leaves external targets out', () => {
    expect(itemOf({ record: { title: 'A', kind: 'Researcher' }, target: { kind: 'researcher', id: 'A1' } })?.path).toBe('/rmh-research/authors/A1');
    expect(itemOf({ record: { title: 'F', kind: 'Field' }, target: { kind: 'field', slug: 'physics' } })?.path).toBe('/rmh-research/fields/physics');
    expect(itemOf({ record: { title: 'S', kind: 'Page' }, target: { kind: 'page', page: 'sources' } })?.path).toBe('/rmh-research/sources');
    expect(itemOf({ record: { title: 'R', kind: 'Report' }, target: { kind: 'page', page: 'feature-leak' } })?.path).toBe('/rmh-research/reports/feature-leak');
    expect(itemOf(ext)).toBeNull();
    expect(hrefOf({ kind: 'href', href: 'https://example.org/x' })).toBeNull();
    expect(hrefOf({ kind: 'retry' })).toBeNull();
  });

  it('places a sheet among the leaves of its place with its neighbours, skipping what leaves the site', () => {
    const list = [paper('W1111'), ext, paper('W2222'), paper('W3333')];
    const place = stackOf(list, here('/rmh-research/paper/W2222'));
    expect(place).toMatchObject({ index: 2, count: 3 });
    expect(place?.prev?.title).toBe('Paper W1111');
    expect(place?.next?.title).toBe('Paper W3333');
    expect(place?.next?.href).toBe('/rmh-research/paper/W3333');
  });

  it('counts only leaves: a place or a choice is not a sheet among sheets', () => {
    const list = [door, { ...paper('W1001'), role: 'choice' as const }, paper('W2222'), paper('W3333')];
    expect(stackOf(list, here('/rmh-research/paper/W3333'))).toMatchObject({ index: 2, count: 2, prev: { title: 'Paper W2222' }, next: null });
    expect(stackOf(list, here('/rmh-research/fields'))).toBeNull();
  });

  it('has no place for a sheet the place does not hold, or no place at all', () => {
    expect(stackOf([paper('W1111')], here('/rmh-research/paper/W9999'))).toBeNull();
    expect(stackOf([], here('/rmh-research/paper/W1111'))).toBeNull();
  });

  it('tells two views of one path apart by their search', () => {
    const view = (v: string): StackEntry => ({ record: { title: v, kind: 'Page' }, target: { kind: 'href', href: `/rmh-research/library?view=${v}` }, role: 'leaf' });
    const list = [paper('W1001'), view('connections'), view('map')];
    expect(stackOf(list, here('/rmh-research/library', '?view=map'))).toMatchObject({ index: 3, count: 3 });
    expect(stackOf(list, here('/rmh-research/library'))).toBeNull();
  });

  it('writes the address being shown as the stack writes it', () => {
    expect(herePath('/rmh-research/paper/W1/')).toEqual({ path: '/rmh-research/paper/W1', full: '/rmh-research/paper/W1' });
    expect(herePath('/rmh-research/library', '?view=map').full).toBe('/rmh-research/library?view=map');
  });
});
