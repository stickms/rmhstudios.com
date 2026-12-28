/** The reader's theme and surroundings names are literal `t()` calls, so `pnpm i18n:extract` sees every one. */
import { describe, expect, it } from 'vitest';
import { englishByKey, recordingT } from '@/lib/__tests__/i18n-label-recorder';
import { aroundLabels, readerThemeLabels } from '@/components/library/reader-look-labels';
import { AROUNDS, READER_THEME_IDS } from '@/lib/library/reader-look';

describe('reader appearance names', () => {
  it('names every theme and every surrounding once, in the library catalog', () => {
    const { t, calls } = recordingT();
    expect(Object.keys(readerThemeLabels(t)).sort()).toEqual([...READER_THEME_IDS, 'custom'].sort());
    expect(Object.keys(aroundLabels(t)).sort()).toEqual([...AROUNDS].sort());
    expect(Object.keys(englishByKey(calls))).toHaveLength(READER_THEME_IDS.length + 1 + AROUNDS.length);
    expect(new Set(Object.values(englishByKey(calls))).size).toBe(calls.length);
    expect(new Set(calls.map((c) => c.ns))).toEqual(new Set(['c-library']));
  });
});
