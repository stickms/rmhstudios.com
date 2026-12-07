/**
 * The world's layer beside the shell (docs/world.md "Beside the sidebar"). On a window 1024px or wider the shell shows
 * its left sidebar of sections (`.site-sidebar`, with the globe's box over the same cell, globe-nav.css "DESKTOP"): the
 * layer starts at that column's inline-end edge and fills the rest of the window, so the sidebar stays beside the world,
 * usable, and a link in it is followed out of the world. Narrower, the layer fills the window's width.
 */

/** The shell's navigation that stays beside the world: the sidebar, the globe's box and the editions bar. */
export const SHELL_NAV = '.site-sidebar, .globe-nav, .ed-bar';

/** The boxes the layer starts beside: the sidebar's cell and the globe's box over it. */
export const SIDEBAR_BOXES = '.site-sidebar, .globe-nav';

/**
 * Where the layer is mounted: in the shell, so the shell's sidebar can stand over the world's floor at a higher z-index
 * of the same stacking context (`.site-shell` isolates one; world.css), and the canvases run on under it. Outside a
 * shell, the body.
 */
export const SHELL = '.site-shell';

/** The sidebar that hovers over the world's floor while it is shown (`--world-hover`, world.css). */
export const SIDEBAR = '.site-sidebar';

/**
 * Where the shell shows its sidebar (site-shell.css): from 1024px. Narrower (a phone, a tablet held upright) the shell is
 * one column and the layer takes the window's full width; the docked globe floats over it.
 */
export const SIDEBAR_SHOWN = '(min-width: 1024px)';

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

/** What a key press looks like to `keyScroll`. */
export interface ScrollKey {
  key: string;
  shiftKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  defaultPrevented: boolean;
  target: EventTarget | null;
}

/** Elements a key types into or works, which never scroll the page with it. */
const KEYS_OWN = 'input, textarea, select, [contenteditable=""], [contenteditable="true"], [role="textbox"], [role="searchbox"], [role="combobox"], [role="slider"], [role="listbox"], [role="menu"], [role="tablist"], [role="radiogroup"]';

/** Whether a key pressed on `el` is its own: typing in a field, or working a control that takes the arrows or Space. */
const ownsKeys = (el: Element | null): boolean => typeof el?.closest === 'function' && el.closest(KEYS_OWN) !== null;

/**
 * Whether a key moves the world that is shown in `layer` (the engine's own key handler): one nothing else has handled
 * (an armed page's first key took the page over with it, `keyScroll`), pressed on the layer (Back, the canvas) or on
 * the page's body or root, never on a control in the layer that owns it. Never in the sidebar, the editions bar, a
 * dialog or a field beside the world, which stay usable while it is shown: there Space types a space and the arrows
 * work the menu.
 */
export function keyInWorld(ev: Pick<ScrollKey, 'target' | 'defaultPrevented'>, layer: Element | null): boolean {
  if (ev.defaultPrevented) return false;
  const el = ev.target as Element | null;
  if (!el || typeof el.closest !== 'function') return false;
  const doc = el.ownerDocument;
  if (doc && (el === doc.body || el === doc.documentElement)) return true;
  return !!layer?.contains(el) && !ownsKeys(el);
}

/**
 * How far down a key asks the flat page to scroll, in px, for a layer `height` px tall: Arrow Down 40, Page Down and
 * Space 0.875 of it, End the whole bend; 0 for anything else, a key with a modifier, one pressed in a field or a
 * control that owns it, and Space on a button or link, which presses it. The world takes the page over from these
 * (docs/world.md "Scroll bends the page"), as it does from the wheel.
 */
export function keyScroll(ev: ScrollKey, height: number, bendRange: number): number {
  if (ev.defaultPrevented || ev.ctrlKey || ev.metaKey || ev.altKey) return 0;
  const el = ev.target as Element | null;
  if (ownsKeys(el)) return 0;
  switch (ev.key) {
    case 'ArrowDown':
      return ev.shiftKey ? 0 : 40;
    case 'PageDown':
      return 0.875 * height;
    case ' ':
      if (ev.shiftKey || (typeof el?.closest === 'function' && el.closest('button, a[href], summary, [role="button"]'))) return 0;
      return 0.875 * height;
    case 'End':
      return bendRange;
    default:
      return 0;
  }
}

/** What a wheel turn looks like to `wheelDown`. */
export interface ScrollWheel {
  deltaX: number;
  deltaY: number;
  deltaMode: number;
  ctrlKey: boolean;
  defaultPrevented: boolean;
}

/**
 * How far down a wheel or trackpad turn asks the page to scroll, in px (a line is 40px, a page `height`), or 0 for a
 * turn that is mostly sideways, goes up, or is a pinch (Ctrl, the browser's zoom).
 */
export function wheelDown(ev: ScrollWheel, height: number): number {
  if (ev.defaultPrevented || ev.ctrlKey || ev.deltaY <= 0 || Math.abs(ev.deltaX) > Math.abs(ev.deltaY)) return 0;
  return ev.deltaY * (ev.deltaMode === 1 ? 40 : ev.deltaMode === 2 ? height : 1);
}

/**
 * iOS (WorldOverlay): how far the editions bar stands over the layer's top once `--world-top` is the window's scroll
 * `y`, read from the layer's top on screen now (`rectTop`, with `--world-top` still `was`) and the bar's bottom
 * (`barBottom`, NaN with no bar shown). The layer moves on screen by as much as `--world-top` moves less the scroll, so
 * at `--world-top = y` its top is `rectTop - was + y`, whatever the window scrolled since `was` was set.
 */
export function worldClear(rectTop: number, was: number, y: number, barBottom: number): number {
  return Number.isNaN(barBottom) ? 0 : Math.max(0, Math.round(barBottom - (rectTop - was + y)));
}

/** Whether the page's column is still the height it was read at (within a pixel): the world built from it still fits. */
export function columnFresh(height: number, built: number): boolean {
  return Math.abs(height - built) <= 1;
}

/** The parts of an element `inRail` reads. */
export interface RailNode {
  parentElement: RailNode | null;
  scrollWidth: number;
  clientWidth: number;
}

/**
 * Whether `target` is inside a box that scrolls across (a rail of cards, filter chips): a touch there is the rail's to
 * pan, never claimed for the world (WorldOverlay). `style` reads an element's overflow (getComputedStyle in a browser).
 */
export function inRail(target: unknown, style: (el: RailNode) => { overflowX: string } = (el) => getComputedStyle(el as unknown as Element)): boolean {
  for (let n = (target ?? null) as RailNode | null; n && typeof n === 'object' && 'scrollWidth' in n; n = n.parentElement) {
    const ox = style(n).overflowX;
    if ((ox === 'auto' || ox === 'scroll') && n.scrollWidth > n.clientWidth + 1) return true;
  }
  return false;
}
