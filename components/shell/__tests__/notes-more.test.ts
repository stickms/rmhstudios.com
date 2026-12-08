/**
 * The margin's notes say when they are cut off (site-shell.css draws a hairline at the cut while `data-more` is on them):
 * marked while there is more below, cleared when they fit or are scrolled to the end, and on unmount.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { trackNotesMore } from '../notes-more';

afterEach(() => vi.unstubAllGlobals());

function notes(scrollHeight: number, clientHeight: number) {
  const listeners: Record<string, () => void> = {};
  return {
    scrollHeight,
    clientHeight,
    scrollTop: 0,
    dataset: {} as Record<string, string>,
    addEventListener: (type: string, fn: () => void) => (listeners[type] = fn),
    removeEventListener: (type: string) => delete listeners[type],
    scroll(to: number) {
      this.scrollTop = to;
      listeners.scroll?.();
    },
  };
}

describe('the notes’ cut (trackNotesMore)', () => {
  it('marks notes with more below, clears the mark at the end and on unmount', () => {
    let changed: () => void = () => {};
    vi.stubGlobal(
      'ResizeObserver',
      class {
        observe() {}
        disconnect() {}
      },
    );
    vi.stubGlobal(
      'MutationObserver',
      class {
        constructor(cb: () => void) {
          changed = cb;
        }
        observe() {}
        disconnect() {}
      },
    );
    const el = notes(1190, 510);
    const stop = trackNotesMore(el as unknown as HTMLElement)!;
    expect('more' in el.dataset).toBe(true);
    el.scroll(680);
    expect('more' in el.dataset).toBe(false);
    el.scroll(100);
    expect('more' in el.dataset).toBe(true);
    stop();
    expect('more' in el.dataset).toBe(false);

    // Notes that fit carry no mark, until a list arrives and makes them taller.
    const fits = notes(400, 510);
    trackNotesMore(fits as unknown as HTMLElement);
    expect('more' in fits.dataset).toBe(false);
    fits.scrollHeight = 900;
    changed();
    expect('more' in fits.dataset).toBe(true);
  });

  it('is drawn by site-shell.css from the mark, with no keyframes', () => {
    const css = readFileSync(join(__dirname, '../site-shell.css'), 'utf8');
    expect(css).toContain('.site-margin__notes[data-more] + .site-margin__dock::before');
    const src = readFileSync(join(__dirname, '../MarginColumn.tsx'), 'utf8');
    expect(src.match(/ref=\{trackNotesMore\} className="site-margin__notes"/g)).toHaveLength(2);
  });
});
