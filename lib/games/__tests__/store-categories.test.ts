import { describe, expect, it } from 'vitest';
import { storeCategories } from '@/lib/games/store-categories';
import type { StoreItem } from '@/lib/games/store';

const item = (id: string, tags: string[]): StoreItem => ({ id, title: id, description: '', tags, kind: 'game' });

describe('storeCategories', () => {
  it('orders by how many titles carry the tag and skips release labels', () => {
    const got = storeCategories([item('a', ['Beta', 'Puzzle']), item('b', ['Beta', 'Puzzle', 'Racing'])]);
    expect(got.map((c) => [c.tag, c.count])).toEqual([
      ['Puzzle', 2],
      ['Racing', 1],
    ]);
  });

  it('gives each tile its own art while a free title has the tag, and shares only when none is left', () => {
    const got = storeCategories([item('a', ['Puzzle', 'Racing', 'Solo']), item('b', ['Puzzle', 'Racing'])]);
    expect(got.map((c) => c.artId)).toEqual(['a', 'b', 'a']);
  });

  it('stops at the limit', () => {
    expect(storeCategories([item('a', ['One', 'Two', 'Three'])], 2)).toHaveLength(2);
  });
});
