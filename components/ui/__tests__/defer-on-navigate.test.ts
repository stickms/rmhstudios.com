/**
 * `isPageSwitch` (components/ui/defer-on-navigate.tsx): the one arrival a page defers its lower half on, and the one a
 * deep link (Explore's `#explore-<hub>`) has to bring into view itself. Never during the first load, never on Back,
 * Forward or Go.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { isPageSwitch, markDocumentHydrated, trackHistoryActions } from '../defer-on-navigate';

afterEach(() => vi.unstubAllGlobals());

describe('isPageSwitch', () => {
  it('is false until the document has hydrated, then true for a push, false for a history move', () => {
    vi.stubGlobal('document', {});
    let emit: (event: { action: { type: string } }) => void = () => undefined;
    const stop = trackHistoryActions({
      subscribe: (cb) => {
        emit = cb;
        return () => undefined;
      },
    });
    expect(isPageSwitch()).toBe(false);
    markDocumentHydrated();
    emit({ action: { type: 'PUSH' } });
    expect(isPageSwitch()).toBe(true);
    for (const type of ['BACK', 'FORWARD', 'GO']) {
      emit({ action: { type } });
      expect(isPageSwitch()).toBe(false);
    }
    emit({ action: { type: 'REPLACE' } });
    expect(isPageSwitch()).toBe(true);
    stop();
  });
});
