import { useEffect, useLayoutEffect, type RefObject } from 'react';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export interface PopperOptions {
  /** Preferred side; flips when the other side has more room and this one cannot hold the panel. */
  side?: 'top' | 'bottom';
  align?: 'start' | 'center' | 'end';
  /** Gap between the anchor and the panel. */
  offset?: number;
  /** Space kept between the panel and the viewport edge. */
  margin?: number;
}

/**
 * Places a `position: fixed` panel against an anchor element, collision-aware, and keeps it there while the page
 * scrolls or resizes. It replaces Radix's popper for the hover card and the select list.
 *
 * It writes the placement straight onto the panel (no React state, so no extra render), and publishes the same facts
 * Radix did as custom properties for the panel's CSS:
 *  - `--popper-anchor-width` / `--popper-available-height`: the anchor's width, and the room on the chosen side;
 *  - `--popper-transform-origin`: the corner the panel hangs off, which `[data-motion='pop']` blooms from;
 *  - `data-side` / `data-align` attributes.
 */
export function usePopper(
  open: boolean,
  anchorRef: RefObject<HTMLElement | null>,
  panelRef: RefObject<HTMLElement | null>,
  { side = 'bottom', align = 'start', offset = 4, margin = 8 }: PopperOptions = {},
): void {
  useIsoLayoutEffect(() => {
    if (!open) return;
    let frame = 0;

    const place = () => {
      const anchor = anchorRef.current;
      const panel = panelRef.current;
      if (!anchor || !panel) return;
      const a = anchor.getBoundingClientRect();
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      panel.style.setProperty('--popper-anchor-width', `${Math.round(a.width)}px`);

      const roomAbove = a.top - offset - margin;
      const roomBelow = vh - a.bottom - offset - margin;
      // Natural height: free of the cap a previous pass applied. A length, not `none`: inside the panel's `min()` a
      // keyword is invalid and drops the panel's own cap too, so a long list was measured whole and, opening upwards,
      // placed as if it were that tall, far from its field.
      panel.style.setProperty('--popper-available-height', '100vh');
      const panelH = panel.offsetHeight;
      const panelW = panel.offsetWidth;
      const preferredRoom = side === 'top' ? roomAbove : roomBelow;
      const resolved = preferredRoom >= panelH ? side : roomAbove > roomBelow ? 'top' : 'bottom';
      const room = Math.max(0, resolved === 'top' ? roomAbove : roomBelow);
      panel.style.setProperty('--popper-available-height', `${Math.floor(room)}px`);
      const height = Math.min(panelH, room);

      const top = resolved === 'top' ? a.top - offset - height : a.bottom + offset;
      const preferredLeft =
        align === 'end' ? a.right - panelW : align === 'center' ? a.left + a.width / 2 - panelW / 2 : a.left;
      const left = Math.max(margin, Math.min(preferredLeft, vw - panelW - margin));

      panel.style.position = 'fixed';
      panel.style.top = `${Math.round(top)}px`;
      panel.style.left = `${Math.round(left)}px`;
      panel.dataset.side = resolved;
      panel.dataset.align = align;
      const originX = Math.max(0, Math.min(panelW, a.left + a.width / 2 - left));
      panel.style.setProperty('--popper-transform-origin', `${Math.round(originX)}px ${resolved === 'top' ? '100%' : '0'}`);
    };

    const schedule = (event?: Event) => {
      if (event?.target instanceof Node && panelRef.current?.contains(event.target)) return;
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        place();
      });
    };

    place();
    window.addEventListener('scroll', schedule, { passive: true, capture: true });
    window.addEventListener('resize', schedule);
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => schedule());
    if (panelRef.current) observer?.observe(panelRef.current);
    if (anchorRef.current) observer?.observe(anchorRef.current);
    return () => {
      if (frame) cancelAnimationFrame(frame);
      window.removeEventListener('scroll', schedule, true);
      window.removeEventListener('resize', schedule);
      observer?.disconnect();
    };
  }, [open, anchorRef, panelRef, side, align, offset, margin]);
}
