// @vitest-environment node
/**
 * `~` while the world is open (lib/shortcuts/registry.ts `runExploreShortcut`, docs/world.md): Explore opens over the
 * page, and the world closes for it as a `yield`, which marks nothing, never as Back, which reads the page flat.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { runExploreShortcut } from '@/lib/shortcuts/registry';
import { WORLD_EVENT } from '../open';

afterEach(() => vi.unstubAllGlobals());

describe('~ over the open world', () => {
  it('closes the world as a yield, then opens Explore', () => {
    const sent: Array<[string, unknown]> = [];
    vi.stubGlobal('document', {
      documentElement: { getAttribute: (a: string) => (a === 'data-world' ? 'open' : null), classList: { contains: () => false } },
      querySelector: () => ({}),
    });
    vi.stubGlobal('window', { dispatchEvent: (e: CustomEvent) => void sent.push([e.type, e.detail]) });
    runExploreShortcut({ repeat: false } as KeyboardEvent);
    expect(sent[0]).toEqual([WORLD_EVENT, 'yield']);
    expect(sent.some(([, d]) => d === 'close')).toBe(false);
    expect(sent.length).toBe(2);
  });
});
