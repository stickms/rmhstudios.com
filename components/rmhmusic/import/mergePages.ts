/** Joining the approved pages of an import into one score: the first page's key, meter and tempo, all measures in page order. */
import { MAX_MEASURES, type ScoreDoc } from '@/lib/rmhmusic/score/schema';

export function mergePages(docs: readonly ScoreDoc[]): { doc: ScoreDoc; truncated: boolean } | null {
  const first = docs[0];
  if (!first) return null;
  const all = docs.flatMap((d) => d.measures);
  return { doc: { ...first, measures: all.slice(0, MAX_MEASURES) }, truncated: all.length > MAX_MEASURES };
}
