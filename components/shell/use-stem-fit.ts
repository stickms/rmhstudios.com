import { useEffect, useLayoutEffect, type RefObject } from 'react';
import { marginBox, setGlobeHome } from './globe-home';
import { fitStem, stemHeight, type StemRow } from './stem-fit';

// useLayoutEffect warns during SSR; there is nothing to measure there.
const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

/** How far a capped index's current row stays from the edges, clear of the fade there (site-shell.css). */
const EDGE = 20;
/** The room kept under the last row once the globe has left the stem; site-shell.css gives the foot the same. */
const FOOT = 12;

/** A length custom property of the stem's, which site-shell.css sets in px. */
const px = (style: CSSStyleDeclaration, name: string) => Number.parseFloat(style.getPropertyValue(name)) || 0;

/** Marks which ends of a capped index have more rows past them, for the fade there. */
function markEdges(slot: HTMLElement): void {
  slot.toggleAttribute('data-above', slot.scrollTop > 1);
  slot.toggleAttribute('data-below', slot.scrollTop + slot.clientHeight < slot.scrollHeight - 1);
}

/** Brings a capped index's current row into view, moving only as far as it must. */
function followCurrent(slot: HTMLElement): void {
  const row = slot.querySelector('[aria-current]')?.getBoundingClientRect();
  if (!row) return;
  const box = slot.getBoundingClientRect();
  if (row.top < box.top + EDGE) slot.scrollTop -= box.top + EDGE - row.top;
  else if (row.bottom > box.bottom - EDGE) slot.scrollTop += row.bottom - box.bottom + EDGE;
}

/** Closes a row to nothing, out of the tab order and the accessibility tree, or opens it. Says whether that changed it. */
function setYield(item: HTMLElement, gone: boolean): boolean {
  const changed = item.hasAttribute('data-yield') !== gone;
  item.toggleAttribute('data-yield', gone);
  item.inert = gone;
  return changed;
}

/**
 * FITTING THE STEM, in this order:
 *   1. Everything fits above the globe's bulb: nothing changes.
 *   2. It does not, and the page has a margin: the globe moves there (./globe-home.ts) and the places take its room.
 *   3. It still does not: places give way from the last one up into the "More" row (./stem-fit.ts), Feed and the place
 *      on screen excepted, and a page's index that is still too tall is capped and scrolls in place.
 *
 * A place that gives way is marked `data-yield`, which site-shell.css closes to nothing, and `inert`. The heights come
 * from the stylesheet's own numbers (`--stem-*`), not from the rows' boxes, so a fit made while rows are still closing
 * gets the same answer. Without scripting the lists wrap and clip instead (site-shell.css).
 *
 * COST: one pass of about 15 rows when the stem's height, its places, the margin or the page's index change. No frame
 * loop.
 */
export function useStemFit(root: RefObject<HTMLElement | null>, deps: readonly unknown[]): void {
  useIsoLayoutEffect(() => {
    const inner = root.current;
    const frame = inner?.closest<HTMLElement>('.site-shell__frame');
    const brand = inner?.querySelector<HTMLElement>('.site-sidebar__brand');
    if (!inner || !frame || !brand) return;
    const slot = inner.querySelector<HTMLElement>('.site-sidebar__local');
    const more = inner.querySelector<HTMLElement>('.site-sidebar__overflow');
    const margin = frame.querySelector<HTMLElement>('.site-margin');
    const items = Array.from(inner.querySelectorAll<HTMLElement>('.site-sidebar__list > li')).filter((li) => li !== more);

    /** The rows move under the pointer: the glide's pool would stay behind, so each row shows its own. */
    const dropGlide = () => {
      for (const list of inner.querySelectorAll('.site-sidebar__list[data-glide]')) list.removeAttribute('data-glide');
    };

    const fit = () => {
      // Not displayed below 1024px, where the globe is the phone's dock.
      if (inner.clientHeight === 0) {
        setGlobeHome(frame, 'stem', false);
        return;
      }
      const style = getComputedStyle(inner);
      const row = px(style, '--stem-row');
      const lineBreak = px(style, '--stem-break');
      const name = px(style, '--stem-name');
      const tuck = px(style, '--stem-tuck');

      // The index at its own height: uncapped for the read, in the same task, so nothing is painted in between.
      const at = slot?.scrollTop ?? 0;
      slot?.style.removeProperty('min-block-size');
      slot?.style.removeProperty('max-block-size');
      slot?.removeAttribute('data-capped');
      const local = slot?.offsetHeight ?? 0;

      const open =
        local > 0
          ? slot!.closest('li')
          : inner.querySelector('.site-sidebar__link[aria-current="page"]')?.closest('li');
      const heads: number[] = [0];
      const headOf: (HTMLElement | null)[] = [null];
      const rows: StemRow[] = [];
      const places: HTMLElement[] = [];
      for (const item of items) {
        if (item.classList.contains('site-sidebar__group')) {
          heads.push((item.hasAttribute('data-break') ? 2 * lineBreak : 0) + (item.firstElementChild ? name : 0));
          headOf.push(item);
        } else {
          rows.push({ size: row, group: heads.length - 1, keep: item === open || item.dataset.place === '/' });
          places.push(item);
        }
      }

      const live = inner.dataset.fit === 'live';
      const room = inner.clientHeight - brand.offsetHeight;
      // The bulb is as tall as the stem is wide; on a short window it is tucked up behind the last places.
      const bulb = tuck > 0 ? inner.clientWidth / 2 + tuck : inner.clientWidth;
      const away = stemHeight(rows, heads, local) > room - bulb && marginBox(frame) !== null;
      setGlobeHome(frame, away ? 'margin' : 'stem', live);

      const next = fitStem(rows, heads, room - (away ? FOOT : bulb), local, row);
      let moved = false;
      places.forEach((item, i) => (moved = setYield(item, !next.shown[i]) || moved));
      headOf.forEach((item, group) => item && setYield(item, !next.groups.has(group)));
      if (more) setYield(more, next.shown.every(Boolean));
      if (moved) dropGlide();

      if (slot && next.local < local) {
        // Inline, over the height the stylesheet reserves for the index before it arrives.
        slot.style.minBlockSize = '0';
        slot.style.maxBlockSize = `${next.local}px`;
        slot.setAttribute('data-capped', '');
        slot.scrollTop = at;
        followCurrent(slot);
      }
      if (slot) markEdges(slot);
      inner.dataset.fit ??= 'first';
    };

    fit();
    // The first fit is made in place; later ones move (site-shell.css reads `live`).
    const frameId = requestAnimationFrame(() => {
      if (inner.dataset.fit) inner.dataset.fit = 'live';
    });

    const onScroll = () => slot && markEdges(slot);
    const onEnd = (e: TransitionEvent) => {
      if (e.propertyName === 'block-size' || e.propertyName === 'height') dropGlide();
    };
    slot?.addEventListener('scroll', onScroll, { passive: true });
    inner.addEventListener('transitionend', onEnd);
    const resized = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(fit);
    for (const el of [inner, slot, margin]) if (el) resized?.observe(el);
    // The page's index arrives by portal, gains and loses rows, and moves its current row.
    const changed = slot && typeof MutationObserver !== 'undefined' ? new MutationObserver(fit) : null;
    if (slot) changed?.observe(slot, { childList: true, subtree: true, attributeFilter: ['aria-current'] });
    return () => {
      cancelAnimationFrame(frameId);
      slot?.removeEventListener('scroll', onScroll);
      inner.removeEventListener('transitionend', onEnd);
      resized?.disconnect();
      changed?.disconnect();
    };
    // The caller names what the rows depend on.
  }, [root, ...deps]);
}
