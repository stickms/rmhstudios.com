import { describe, expect, it } from 'vitest';
import type { SidebarPref } from '@/lib/home-widgets';
import { addGroup, arrangeRows, groupStarts, removeGroup, moveGroup, movePlace, prefFromRows, rowKey, setPinned, stepPlace, type ArrangeRow } from '@/lib/sidebar-arrange';

const pref = (patch: Partial<SidebarPref> = {}): SidebarPref => ({ pinned: [], hidden: [], order: [], ...patch });
const SMALL: SidebarPref = pref({
  segments: [
    { id: 'a', name: 'Top', items: ['/', '/messages'] },
    { id: 'b', name: '', items: ['/news'] },
  ],
});
const keys = (rows: readonly ArrangeRow[]) => rows.map(rowKey);
const index = (rows: readonly ArrangeRow[], id: string) => rows.findIndex((r) => r.kind === 'place' && r.id === id);

describe('sidebar arrangement as one list', () => {
  it('lists the groups and their places, then everything left out, with the Toolbox out until pinned', () => {
    const rows = arrangeRows(SMALL);
    // Places a saved arrangement leaves out join the last group, as the sidebar draws them.
    expect(keys(rows).slice(0, 6)).toEqual(['g:a', 'p:/', 'p:/messages', 'g:b', 'p:/news', 'p:/search']);
    const off = keys(rows).indexOf('off');
    expect(keys(rows).slice(off)).toEqual(['off', 'p:/tools']);
  });

  it('reads hidden places as out of the sidebar, and writes them back as hidden', () => {
    const rows = arrangeRows(pref({ ...SMALL, hidden: ['/news'] }));
    expect(index(rows, '/news')).toBeGreaterThan(keys(rows).indexOf('off'));
    expect(prefFromRows(rows, SMALL).hidden).toEqual(['/news']);
  });

  it('pins and unpins a default place and the Toolbox through the same switch', () => {
    let rows = arrangeRows(SMALL);
    rows = setPinned(rows, '/tools', true);
    rows = setPinned(rows, '/messages', false);
    const next = prefFromRows(rows, SMALL);
    expect(next.pinned).toEqual(['/tools']);
    expect(next.hidden).toEqual(['/messages']);
    expect(next.segments!.at(-1)!.items.at(-1)).toBe('/tools');
    expect(next.segments![0]!.items).toEqual(['/']);
  });

  it('never takes Feed out of the sidebar, by drag, by key or by switch', () => {
    const rows = arrangeRows(SMALL);
    const off = keys(rows).indexOf('off');
    expect(index(movePlace(rows, index(rows, '/'), rows.length), '/')).toBeLessThan(off);
    expect(index(setPinned(rows, '/', false), '/')).toBe(1);
    expect(prefFromRows(rows, SMALL).hidden).not.toContain('/');
  });

  it('steps a place across a group header and back, and never above the first header', () => {
    const rows = arrangeRows(SMALL);
    const down = stepPlace(rows, index(rows, '/messages'), 1);
    expect(keys(down).slice(0, 5)).toEqual(['g:a', 'p:/', 'g:b', 'p:/messages', 'p:/news']);
    const back = stepPlace(down, index(down, '/messages'), -1);
    expect(keys(back).slice(0, 4)).toEqual(['g:a', 'p:/', 'p:/messages', 'g:b']);
    expect(keys(stepPlace(rows, 1, -1))).toEqual(keys(rows));
  });

  it('drops a place into another group, or into an empty group', () => {
    // Not the last group: places a saved arrangement leaves out join the last one.
    const withEmpty = arrangeRows(pref({ segments: [SMALL.segments![0]!, { id: 'c', name: 'Empty', items: [] }, SMALL.segments![1]!] }));
    // Move /news to just after group c's header.
    const c = keys(withEmpty).indexOf('g:c');
    const moved = movePlace(withEmpty, index(withEmpty, '/news'), c + 1);
    const next = prefFromRows(moved, SMALL);
    expect(next.segments!.find((s) => s.id === 'c')!.items).toEqual(['/news']);
    expect(next.segments!.find((s) => s.id === 'b')!.items).not.toContain('/news');
  });

  it('moves a whole group with its places, and keeps the places left out at the end', () => {
    const rows = arrangeRows(SMALL);
    const moved = moveGroup(rows, 1, 0);
    expect(groupStarts(moved).map((i) => rowKey(moved[i]!))).toEqual(['g:b', 'g:a']);
    expect(keys(moved)[1]).toBe('p:/news');
    expect(keys(moved).slice(keys(moved).indexOf('off'))).toEqual(['off', 'p:/tools']);
    expect(prefFromRows(moved, SMALL).segments!.map((s) => s.id)).toEqual(['b', 'a']);
  });

  it('adds a group before the places left out, and removing one keeps its places in the sidebar', () => {
    const rows = addGroup(arrangeRows(SMALL), 'n');
    expect(keys(rows)[keys(rows).indexOf('off') - 1]).toBe('g:n');
    const first = removeGroup(arrangeRows(SMALL), 0);
    expect(keys(first).slice(0, 4)).toEqual(['g:b', 'p:/', 'p:/messages', 'p:/news']);
    const second = removeGroup(arrangeRows(SMALL), 1);
    expect(keys(second).slice(0, 4)).toEqual(['g:a', 'p:/', 'p:/messages', 'p:/news']);
    expect(keys(removeGroup(arrangeRows(pref({ segments: [SMALL.segments![0]!] })), 0))[0]).toBe('g:a');
  });
});
