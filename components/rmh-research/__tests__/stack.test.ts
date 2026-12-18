// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { herePath, itemOf, placeAmong, placeIn, type StackEntry } from '../paper/stack';

const paper = (id: string): StackEntry => ({ record: { title: `Paper ${id}`, kind: 'Paper' }, target: { kind: 'paper', workId: id } });
const ext: StackEntry = { record: { title: 'Elsewhere', kind: 'Link' }, target: { kind: 'external', href: 'https://example.org' } };

describe('the stack', () => {
  it('gives a researcher, a field and a page their addresses and leaves external targets out', () => {
    expect(itemOf({ record: { title: 'A', kind: 'Researcher' }, target: { kind: 'researcher', id: 'A1' } })?.path).toBe('/rmh-research/authors/A1');
    expect(itemOf({ record: { title: 'F', kind: 'Field' }, target: { kind: 'field', slug: 'physics' } })?.path).toBe('/rmh-research/fields/physics');
    expect(itemOf({ record: { title: 'S', kind: 'Page' }, target: { kind: 'page', page: 'sources' } })?.path).toBe('/rmh-research/sources');
    expect(itemOf(ext)).toBeNull();
  });

  it('places a sheet in its list with its neighbours, skipping what leaves the site', () => {
    const first = itemOf(paper('W1111'));
    expect(first).not.toBeNull();
    const list = [paper('W1111'), ext, paper('W2222'), paper('W3333')];
    const place = placeIn(list, itemOf(paper('W2222'))!.path);
    expect(place).toMatchObject({ index: 2, count: 3 });
    expect(place?.prev?.title).toBe('Paper W1111');
    expect(place?.next?.title).toBe('Paper W3333');
  });

  it('has no place for a sheet in no list', () => {
    expect(placeIn([paper('W1111')], '/rmh-research/paper/W9999')).toBeNull();
    expect(placeAmong([[], []], '/rmh-research/paper/W1111', 0)).toBeNull();
  });

  it('looks in the page own section first, then the others', () => {
    const here = itemOf(paper('W1111'))!.path;
    const lists = [[paper('W1111')], [paper('W1010'), paper('W1111')], [], [], [], []];
    expect(placeAmong(lists, here, 1)?.count).toBe(2);
    expect(placeAmong(lists, here, 0)?.count).toBe(1);
  });

  it('writes the address being shown as the list writes it', () => {
    expect(herePath('/rmh-research/paper/W1/')).toBe('/rmh-research/paper/W1');
    expect(herePath('/rmh-research/search', 'a b')).toBe('/rmh-research/search?q=a b');
  });
});
