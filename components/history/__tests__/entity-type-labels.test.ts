/**
 * Every history entity type has its filter name written out as a literal `t()`
 * call (so `pnpm i18n:extract` sees it), keyed `kind-<type>`, with a reader's word
 * as its English rather than the raw id. A type added to `HISTORY_ENTITY_TYPES`
 * without an entry here fails to compile.
 */
import { describe, expect, it } from 'vitest';
import { englishByKey, recordingT } from '@/lib/__tests__/i18n-label-recorder';
import { historyEntityTypeLabels } from '@/components/history/entity-type-labels';
import { HISTORY_ENTITY_TYPES } from '@/lib/history/constants';

describe('history entity type labels', () => {
  it('covers every type, keyed kind-<type>, with a word (never the raw id) as English', () => {
    const { t, calls } = recordingT();
    const labels = historyEntityTypeLabels(t);
    expect(Object.keys(labels).sort()).toEqual([...HISTORY_ENTITY_TYPES].sort());
    for (const type of HISTORY_ENTITY_TYPES) expect(labels[type]).not.toMatch(/_|^[a-z]/);
    expect(Object.keys(englishByKey(calls)).sort()).toEqual(HISTORY_ENTITY_TYPES.map((type) => `kind-${type}`).sort());
    expect(new Set(calls.map((c) => c.ns))).toEqual(new Set(['c-history']));
  });
});
