/**
 * The world's layer beside the shell (docs/world.md "Beside the sidebar"). The world opens only on a window 1024px or
 * wider, where the shell shows its left sidebar of sections (`.site-sidebar`, with the globe's box over the same cell,
 * globe-nav.css "DESKTOP"). The layer starts at that column's inline-end edge and fills the rest of the window, so the
 * sidebar stays beside the world, usable, and a link in it is followed out of the world.
 */

/** The shell's navigation that stays beside the world: the sidebar, the globe's box and the editions bar. */
export const SHELL_NAV = '.site-sidebar, .globe-nav, .ed-bar';

/** The boxes the layer starts beside: the sidebar's cell and the globe's box over it. */
export const SIDEBAR_BOXES = '.site-sidebar, .globe-nav';

export interface Span {
  left: number;
  right: number;
  width: number;
}

/**
 * The layer's `inset-inline-start`, in px: the farthest inline-end edge of the sidebar's boxes, measured from the
 * window's inline-start edge (its left, or its right in RTL, where the sidebar sits on the right). The frame is capped
 * and centred (editions.css `--ed-inset`), so the edge is measured, never assumed. A box that is not shown (no width)
 * counts for nothing, and the layer never gives up more than half the window.
 */
export function worldStart(boxes: readonly Span[], rtl: boolean, innerWidth: number): number {
  let start = 0;
  for (const b of boxes) {
    if (!(b.width > 0)) continue;
    start = Math.max(start, rtl ? innerWidth - b.left : b.right);
  }
  return Math.round(Math.min(Math.max(0, start), innerWidth / 2));
}

/** What a click outside the world looks like to `followsOut`: its target and the keys and button it was made with. */
export interface NavClick {
  target: EventTarget | null;
  button: number;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  defaultPrevented: boolean;
}

/**
 * Whether a click leaves the world for the shell's navigation: a plain primary click on a link in the sidebar, the
 * globe's box or the editions bar, or on the globe itself (open, it would sit under the world). The world then closes
 * as a follow: it marks nothing flat, and the new page's arrival rule decides whether the world opens there. A click
 * that opens a new tab or window (a modifier, `target="_blank"`) leaves the world where it is.
 */
export function followsOut(ev: NavClick): boolean {
  if (ev.defaultPrevented || ev.button !== 0 || ev.metaKey || ev.ctrlKey || ev.shiftKey || ev.altKey) return false;
  const el = ev.target as Element | null;
  if (typeof el?.closest !== 'function' || !el.closest(SHELL_NAV)) return false;
  const hit = el.closest('a[href], .globe-nav__globe');
  if (!hit) return false;
  return hit.getAttribute('target') !== '_blank';
}
