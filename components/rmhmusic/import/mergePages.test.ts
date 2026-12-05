import { describe, expect, it } from 'vitest';
import { blankScore } from '@/lib/rmhmusic/score/blank';
import { MAX_MEASURES, type ScoreDoc } from '@/lib/rmhmusic/score/schema';
import { mergePages } from './mergePages';

const doc = (n: number, bpm = 90): ScoreDoc => {
  const d = blankScore('guitar');
  return { ...d, meta: { ...d.meta, bpm }, measures: Array.from({ length: n }, () => ({ events: [] })) };
};

describe('mergePages', () => {
  it('has nothing to merge from no pages', () => expect(mergePages([])).toBeNull());
  it('keeps the first page meta and all measures in order', () => {
    const r = mergePages([doc(2, 100), doc(3, 60)])!;
    expect(r.doc.meta.bpm).toBe(100);
    expect(r.doc.measures).toHaveLength(5);
    expect(r.truncated).toBe(false);
  });
  it('stops at the song cap and says so', () => {
    const r = mergePages([doc(MAX_MEASURES), doc(5)])!;
    expect(r.doc.measures).toHaveLength(MAX_MEASURES);
    expect(r.truncated).toBe(true);
  });
});
