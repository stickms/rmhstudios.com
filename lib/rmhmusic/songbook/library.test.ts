import { describe, expect, it } from 'vitest';
import { blankScore } from '@/lib/rmhmusic/score/blank';
import { scoreDocSchema } from '@/lib/rmhmusic/score/schema';
import { folderLines, searchText } from './library';

const f = (id: string, name: string, parentId: string | null = null) => ({ id, name, parentId, songCount: 0 });

describe('folderLines', () => {
  it('puts each folder before the folders inside it, siblings by name', () => {
    const lines = folderLines([f('c', 'Zeta'), f('b', 'Beta', 'a'), f('a', 'Alpha'), f('d', 'Aardvark', 'a')]);
    expect(lines.map((l) => [l.name, l.depth])).toEqual([
      ['Alpha', 0],
      ['Aardvark', 1],
      ['Beta', 1],
      ['Zeta', 0],
    ]);
  });

  it('shows a folder with a missing parent at the top', () => {
    expect(folderLines([f('x', 'Orphan', 'gone')]).map((l) => l.depth)).toEqual([0]);
  });

  it('does not loop on a cycle', () => {
    expect(folderLines([f('a', 'A', 'b'), f('b', 'B', 'a')])).toEqual([]);
  });
});

describe('searchText', () => {
  it('trims and drops an empty search', () => {
    expect(searchText('  moon  ')).toBe('moon');
    expect(searchText('   ')).toBeUndefined();
  });

  it('keeps within the endpoint’s 80 characters', () => {
    expect(searchText('x'.repeat(200))).toHaveLength(80);
  });
});

describe('blankScore', () => {
  it.each(['guitar', 'bass', 'piano', 'voice', 'ukulele', 'other'] as const)('is a valid score for %s', (i) => {
    expect(scoreDocSchema.safeParse(blankScore(i)).success).toBe(true);
  });

  it('shows tab for strings and staff only otherwise', () => {
    expect(blankScore('guitar').meta.display).toBe('both');
    expect(blankScore('piano').meta.display).toBe('staff');
    expect(blankScore('bass').meta.clef).toBe('bass');
  });
});
