import { useEffect, type RefObject } from 'react';

/**
 * THE GLIDE (Orbit, owner 2026-12-14: "play with the sidebars a lot"). One hover pool per list of the stem that slides
 * from row to row under the pointer, instead of a pool that blinks on in each row: the stem reads as one instrument
 * being played, the way a segmented control's thumb moves. The pool is the list's `::after` (site-shell.css "THE
 * GLIDE"); this writes where it is (`--glide-y`, `--glide-x`, `--glide-h`, `--glide-w`) and whether it shows
 * (`data-glide`: `enter` for the first row, drawn in place, then `on`, which slides).
 *
 * COST: a pointerover on the stem reads one row's box (layout is clean between frames) and writes four custom
 * properties on its list. No frame loop. Without scripting each row keeps its own hover pool.
 */
export function useStemGlide(root: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    let current: HTMLElement | null = null;
    const show = (e: Event) => {
      const link = (e.target as Element | null)?.closest?.<HTMLElement>('.site-sidebar__link');
      const list = link?.closest<HTMLElement>('.site-sidebar__list');
      if (!link || !list) return;
      if (current && current !== list) current.removeAttribute('data-glide');
      const a = link.getBoundingClientRect();
      const b = list.getBoundingClientRect();
      list.style.setProperty('--glide-y', `${a.top - b.top}px`);
      list.style.setProperty('--glide-x', `${a.left - b.left}px`);
      list.style.setProperty('--glide-h', `${a.height}px`);
      list.style.setProperty('--glide-w', `${a.width}px`);
      list.setAttribute('data-glide', list.hasAttribute('data-glide') ? 'on' : 'enter');
      current = list;
    };
    const hide = (e: Event) => {
      const list = (e.target as Element | null)?.closest?.<HTMLElement>('.site-sidebar__list');
      if (list && e.target === list) {
        list.removeAttribute('data-glide');
        if (current === list) current = null;
      }
    };
    el.addEventListener('pointerover', show, { passive: true });
    el.addEventListener('pointerleave', hide, { passive: true, capture: true });
    return () => {
      el.removeEventListener('pointerover', show);
      el.removeEventListener('pointerleave', hide, { capture: true });
    };
  }, [root]);
}
