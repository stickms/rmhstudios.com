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

  it('over a post open over the world, asks the world to close the post first, and opens nothing yet', () => {
    const sent: Array<[string, unknown]> = [];
    const attrs: Record<string, string> = { 'data-world': 'open', 'data-world-post': 'open' };
    vi.stubGlobal('document', {
      documentElement: { getAttribute: (a: string) => attrs[a] ?? null, classList: { contains: () => false } },
      querySelector: () => ({}),
    });
    vi.stubGlobal('window', { dispatchEvent: (e: CustomEvent) => void sent.push([e.type, e.detail]) });
    const inPanel = { closest: (sel: string) => (sel === '.world-post' ? {} : null) };
    runExploreShortcut({ repeat: false, target: inPanel } as unknown as KeyboardEvent);
    // The world's overlay closes the post, then yields and opens Explore once its entries are stepped back off.
    expect(sent).toEqual([[WORLD_EVENT, 'explore']]);
  });

  it('leaves the post alone for a press in a dialog over it (a delete’s confirm, a likes list)', () => {
    const sent: Array<[string, unknown]> = [];
    const attrs: Record<string, string> = { 'data-world': 'open', 'data-world-post': 'open' };
    vi.stubGlobal('document', {
      documentElement: { getAttribute: (a: string) => attrs[a] ?? null, classList: { contains: () => false } },
      querySelector: () => ({}),
    });
    vi.stubGlobal('window', { dispatchEvent: (e: CustomEvent) => void sent.push([e.type, e.detail]) });
    const inConfirm = { closest: () => null };
    runExploreShortcut({ repeat: false, target: inConfirm } as unknown as KeyboardEvent);
    expect(sent).toEqual([]);
  });
});

