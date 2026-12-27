import { useEffect, useLayoutEffect, useRef, type RefObject } from 'react';
import { motionStill } from '@/lib/appearance/prefs';
import { hasMargin, setGlobeHome } from './globe-home';
import { comeIn, footFrom, goOut, slideFrom, slidOffset, unfold } from './slide';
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

/** Takes a row's room, its tab stop and its place in the accessibility tree away, or gives them back. */
function setYield(item: HTMLElement, gone: boolean): void {
  item.toggleAttribute('data-yield', gone);
  item.inert = gone;
}

/** Where a row was laid out at the last fit, px from the stem's top, and whether it showed. */
type Placed = Map<HTMLElement, { top: number; shown: boolean }>;

/**
 * Slides every row from where it was at the last fit to where it is now; a row given room comes up in its place, one
 * that gave it up fades where it stood. A row whose place has not changed is left alone, still moving or not. Says
 * whether any row changed its place. `still` only notes the places.
 */
function moveRows(inner: HTMLElement, rows: HTMLElement[], placed: Placed, still: boolean): boolean {
  const origin = inner.getBoundingClientRect().top;
  let moved = false;
  const next = rows.map((row) => {
    const slid = slidOffset(row);
    const top = row.getBoundingClientRect().top - origin - slid;
    const shown = !row.hasAttribute('data-yield');
    return { row, slid, top, shown, was: placed.get(row) };
  });
  placed.clear();
  for (const { row, slid, top, shown, was } of next) {
    placed.set(row, { top, shown });
    if (was && was.shown === shown && Math.abs(was.top - top) < 0.5) continue;
    moved = true;
    if (still) continue;
    const dy = was ? was.top + slid - top : 0;
    if (shown) {
      if (was?.shown) slideFrom(row, dy);
      else comeIn(row);
    } else if (was?.shown) goOut(row, dy);
  }
  return moved;
}

/**
 * FITTING THE STEM, in this order:
 *   1. Everything fits above the globe's bulb: nothing changes.
 *   2. It does not, and the page has a margin: the globe moves there (./globe-home.ts) and the places take its room.
 *   3. It still does not: places give way from the last one up into the "More" row (./stem-fit.ts), Feed and the place
 *      on screen excepted, and a page's index that is still too tall is capped and scrolls in place.
 *
 * While the globe is away the stem's surface ends under the last row (owner, 2026-12-27); the box it is measured by stays
 * as tall as the window.
 *
 * A place that gives way is marked `data-yield`, which site-shell.css closes to nothing, and `inert`. The heights come
 * from the stylesheet's own numbers (`--stem-*`), not from the rows' boxes. The rows are in their new places at once and
 * then slide there from their old ones (`moveRows`), as the globe crosses. Without scripting the lists wrap and clip
 * instead (site-shell.css).
 *
 * COST: one pass of about 15 rows when the stem's height, its places, the margin or the page's index change, and up to
 * as many transforms for the length of a move. No frame loop.
 */
export function useStemFit(root: RefObject<HTMLElement | null>, deps: readonly unknown[]): void {
  const placed = useRef<Placed>(new Map());
  // How tall the open page's index was, by the slot it stands in.
  const index = useRef<{ slot: HTMLElement | null; height: number }>({ slot: null, height: 0 });
  useIsoLayoutEffect(() => {
    const inner = root.current;
    const frame = inner?.closest<HTMLElement>('.site-shell__frame');
    const brand = inner?.querySelector<HTMLElement>('.site-sidebar__brand');
    if (!inner || !frame || !brand) return;
    const slot = inner.querySelector<HTMLElement>('.site-sidebar__local');
    const more = inner.querySelector<HTMLElement>('.site-sidebar__overflow');
    const surface = inner.querySelector<HTMLElement>('.site-sidebar__surface');
    const pin = frame.querySelector<HTMLElement>('.site-margin__pin');
    const items = Array.from(inner.querySelectorAll<HTMLElement>('.site-sidebar__list > li')).filter(
      (li) => li !== more,
    );

    /** The rows move under the pointer: the glide's pool would stay behind, so each row shows its own. */
    const dropGlide = () => {
      for (const list of inner.querySelectorAll('.site-sidebar__list[data-glide]')) list.removeAttribute('data-glide');
    };

    const fit = () => {
      // Not displayed below 1024px, where the globe is the phone's dock.
      if (inner.clientHeight === 0) {
        setGlobeHome(frame, 'stem', false);
        surface?.style.removeProperty('inset-block-end');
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
      const away = stemHeight(rows, heads, local) > room - bulb && hasMargin(frame);
      setGlobeHome(frame, away ? 'margin' : 'stem', live);

      const next = fitStem(rows, heads, room - (away ? FOOT : bulb), local, row);
      places.forEach((item, i) => setYield(item, !next.shown[i]));
      headOf.forEach((item, group) => item && setYield(item, !next.groups.has(group)));
      if (more) setYield(more, next.shown.every(Boolean));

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

      const still = !live || motionStill();
      if (surface) {
        const all = next.shown.every(Boolean);
        const used =
          stemHeight(
            rows.filter((_, i) => next.shown[i]),
            heads,
            next.local,
          ) + (all ? 0 : row);
        const spare = away ? Math.max(0, room - FOOT - used) : 0;
        const was = Number.parseFloat(surface.style.insetBlockEnd) || 0;
        if (Math.abs(was - spare) > 0.5) {
          const drawn = Number.parseFloat(getComputedStyle(surface).insetBlockEnd) || 0;
          surface.style.insetBlockEnd = `${spare}px`;
          if (!motionStill()) footFrom(surface, drawn, spare);
        }
      }
      if (moveRows(inner, more ? [...items, more] : items, placed.current, still)) dropGlide();
      const height = slot?.offsetHeight ?? 0;
      const before = index.current.slot === slot ? index.current.height : 0;
      if (slot && !still && height > before + 0.5) unfold(slot, height - before);
      index.current = { slot, height };
    };

    fit();
    // The first fit is made in place; later ones move (site-shell.css reads `live`).
    const frameId = requestAnimationFrame(() => {
      if (inner.dataset.fit) inner.dataset.fit = 'live';
    });

    const onScroll = () => slot && markEdges(slot);
    slot?.addEventListener('scroll', onScroll, { passive: true });
    const resized = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(fit);
    for (const el of [inner, slot, pin]) if (el) resized?.observe(el);
    // The page's index arrives by portal, gains and loses rows, and moves its current row.
    const changed = slot && typeof MutationObserver !== 'undefined' ? new MutationObserver(fit) : null;
    if (slot) changed?.observe(slot, { childList: true, subtree: true, attributeFilter: ['aria-current'] });
    return () => {
      cancelAnimationFrame(frameId);
      slot?.removeEventListener('scroll', onScroll);
      resized?.disconnect();
      changed?.disconnect();
    };
    // The caller names what the rows depend on.
  }, [root, ...deps]);
}
