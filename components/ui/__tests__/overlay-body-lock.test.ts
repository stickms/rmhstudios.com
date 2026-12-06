/**
 * The scroll lock behind a modal (components/ui/overlay-layers.ts, `lockBody`). The scrollbar's width is padded back
 * onto the body so the page does not shift when its scrollbar goes, except where the root keeps its gutter
 * (`scrollbar-gutter: stable`, every site page): there the gutter stays with the scroll locked, and padding it back
 * would push the page sideways by as much.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { lockBody } from '@/components/ui/overlay-layers';

function page({ gutter, scrollbar }: { gutter: string; scrollbar: number }) {
  const body = { style: { overflow: '', paddingRight: '', pointerEvents: '' } };
  const documentElement = { clientWidth: 1280 - scrollbar };
  vi.stubGlobal('document', {
    body,
    documentElement,
    addEventListener: () => {},
    removeEventListener: () => {},
  });
  vi.stubGlobal('window', { innerWidth: 1280 });
  vi.stubGlobal('getComputedStyle', (el: unknown) =>
    el === documentElement ? { scrollbarGutter: gutter } : { paddingRight: '0px' },
  );
  return body;
}

afterEach(() => vi.unstubAllGlobals());

describe('the scroll lock behind a modal', () => {
  it('pads the scrollbar back where the root does not keep its gutter (a full-screen app)', () => {
    const body = page({ gutter: 'auto', scrollbar: 15 });
    const unlock = lockBody();
    expect(body.style.paddingRight).toBe('15px');
    expect(body.style.overflow).toBe('hidden');
    unlock();
    expect(body.style.paddingRight).toBe('');
    expect(body.style.overflow).toBe('');
  });

  it('adds nothing where the root keeps its gutter, so the page does not move sideways', () => {
    for (const gutter of ['stable', 'stable both-edges']) {
      const body = page({ gutter, scrollbar: 15 });
      const unlock = lockBody();
      expect(body.style.paddingRight).toBe('');
      expect(body.style.overflow).toBe('hidden');
      expect(body.style.pointerEvents).toBe('none');
      unlock();
    }
  });

  it('adds nothing when there is no scrollbar (overlay scrollbars, a phone)', () => {
    const body = page({ gutter: 'auto', scrollbar: 0 });
    const unlock = lockBody();
    expect(body.style.paddingRight).toBe('');
    unlock();
  });
});
