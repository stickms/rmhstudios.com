/**
 * Overlay layers — the behaviour every modal surface shares, with no React in it.
 *
 * This is the part of a dialog that is not markup: which of several stacked layers owns Escape and an outside press,
 * the scroll lock and `aria-hidden` that make a modal modal, the focus-scope "branch" registry that lets a menu
 * portaled out of a dialog keep focus, and the tabbable-element walk the focus trap uses. `dialog-primitive.tsx` wires
 * it to React. It replaces `@radix-ui/react-dismissable-layer`, `react-focus-scope`, `react-remove-scroll` and
 * `aria-hidden`, whose general-purpose surface nothing here uses.
 */

/** A surface that can be dismissed. The top layer of the stack is the only one that hears Escape or an outside press. */
export interface OverlayLayer {
  /** The surface's root element. A press inside it, or inside a registered branch, is not "outside". */
  getNode(): HTMLElement | null;
  /** Set by the surface's React `onPointerDownCapture`: a press inside its React tree (a portaled child) is inside. */
  pointerInside: boolean;
  /** Set by the surface's React `onFocusCapture`, likewise for focus. */
  focusInside: boolean;
  /** `performance.now()` when the layer mounted: a press that began before it cannot dismiss it. */
  since: number;
  escape(event: KeyboardEvent): void;
  pointerOutside(event: PointerEvent): void;
  /** Only a non-modal surface dismisses on focus leaving it; a modal one traps focus instead. */
  focusOutside?(event: FocusEvent): void;
}

const layers: OverlayLayer[] = [];
const branches = new Set<HTMLElement>();

export function isTopLayer(layer: OverlayLayer): boolean {
  return layers[layers.length - 1] === layer;
}

/** Whether the node sits in a registered branch (a menu or picker portaled out of the surface that owns it). */
export function isInBranch(node: Node | null): boolean {
  if (!node) return false;
  for (const branch of branches) if (branch.contains(node)) return true;
  return false;
}

/** Registers an element as part of the enclosing surface for focus, outside-press and scroll purposes. */
export function registerBranch(node: HTMLElement): () => void {
  branches.add(node);
  return () => {
    branches.delete(node);
  };
}

let pendingTouchClick: (() => void) | null = null;

function clearPendingTouch() {
  if (!pendingTouchClick) return;
  document.removeEventListener('click', pendingTouchClick, true);
  pendingTouchClick = null;
}

function onKeyDown(event: KeyboardEvent) {
  if (event.key !== 'Escape') return;
  layers[layers.length - 1]?.escape(event);
}

function onPointerDown(event: PointerEvent) {
  const top = layers[layers.length - 1];
  if (!top) return;
  const inside = top.pointerInside;
  for (const layer of layers) layer.pointerInside = false;
  clearPendingTouch();
  if (inside || event.timeStamp < top.since) return;
  const target = event.target as Node | null;
  if (target && (top.getNode()?.contains(target) || isInBranch(target))) return;
  if (event.pointerType === 'touch') {
    // A touch that starts a scroll or a swipe on the page behind must not dismiss: wait for the click it becomes.
    pendingTouchClick = () => {
      pendingTouchClick = null;
      if (isTopLayer(top)) top.pointerOutside(event);
    };
    document.addEventListener('click', pendingTouchClick, { once: true, capture: true });
    return;
  }
  top.pointerOutside(event);
}

function onFocusIn(event: FocusEvent) {
  const top = layers[layers.length - 1];
  if (!top?.focusOutside) return;
  const inside = top.focusInside;
  for (const layer of layers) layer.focusInside = false;
  const target = event.target as Node | null;
  if (inside || !target || top.getNode()?.contains(target) || isInBranch(target)) return;
  top.focusOutside(event);
}

/** Adds a layer to the stack; the returned function removes it. */
export function pushLayer(layer: OverlayLayer): () => void {
  if (layers.length === 0) {
    document.addEventListener('keydown', onKeyDown, true);
    document.addEventListener('pointerdown', onPointerDown);
    document.addEventListener('focusin', onFocusIn);
  }
  layers.push(layer);
  return () => {
    const index = layers.indexOf(layer);
    if (index >= 0) layers.splice(index, 1);
    if (layers.length === 0) {
      document.removeEventListener('keydown', onKeyDown, true);
      document.removeEventListener('pointerdown', onPointerDown);
      document.removeEventListener('focusin', onFocusIn);
      clearPendingTouch();
    }
  };
}

// --- Modal side effects -----------------------------------------------------------------------------------------

let bodyLocks = 0;
let savedBody: { overflow: string; paddingRight: string; pointerEvents: string } | null = null;

function onTouchMove(event: TouchEvent) {
  const target = event.target as Node | null;
  for (const layer of layers) if (layer.getNode()?.contains(target)) return;
  if (isInBranch(target)) return;
  if (event.touches.length > 1) return; // pinch zoom
  event.preventDefault();
}

/** Whether the root reserves the scrollbar's gutter whether it scrolls or not. */
export function rootKeepsGutter(root: Element): boolean {
  return getComputedStyle(root).scrollbarGutter.startsWith('stable');
}

/**
 * Locks the page behind a modal: no scroll (the scrollbar's width is padded back so the layout does not jump, unless the root keeps its gutter), no
 * pointer events on `<body>` (the surface itself sets `pointer-events: auto`), and no touch-scroll outside it.
 * Reference counted, so stacked modals share one lock.
 */
export function lockBody(): () => void {
  if (bodyLocks++ === 0) {
    const { body, documentElement } = document;
    savedBody = {
      overflow: body.style.overflow,
      paddingRight: body.style.paddingRight,
      pointerEvents: body.style.pointerEvents,
    };
    // A root that keeps its gutter (`scrollbar-gutter: stable`, every site page: base-interaction.css) keeps it with
    // the scroll locked, so the layout already holds still; padding the gutter back would push it sideways by as much.
    const scrollbar = rootKeepsGutter(documentElement) ? 0 : window.innerWidth - documentElement.clientWidth;
    if (scrollbar > 0) {
      const current = parseFloat(getComputedStyle(body).paddingRight) || 0;
      body.style.paddingRight = `${current + scrollbar}px`;
    }
    body.style.overflow = 'hidden';
    body.style.pointerEvents = 'none';
    document.addEventListener('touchmove', onTouchMove, { passive: false });
  }
  return () => {
    if (--bodyLocks > 0) return;
    const saved = savedBody;
    savedBody = null;
    document.removeEventListener('touchmove', onTouchMove);
    if (!saved) return;
    document.body.style.overflow = saved.overflow;
    document.body.style.paddingRight = saved.paddingRight;
    document.body.style.pointerEvents = saved.pointerEvents;
  };
}

/** Marks everything outside `target` (siblings of it and of each ancestor) `aria-hidden`; the result undoes it. */
export function hideOutside(target: HTMLElement): () => void {
  const hidden: Element[] = [];
  let node: HTMLElement | null = target;
  while (node && node !== document.documentElement) {
    const parent: HTMLElement | null = node.parentElement;
    if (!parent) break;
    for (const sibling of Array.from(parent.children)) {
      if (sibling === node || sibling.tagName === 'SCRIPT' || sibling.hasAttribute('aria-live')) continue;
      if (sibling.getAttribute('aria-hidden') === 'true') continue;
      sibling.setAttribute('aria-hidden', 'true');
      hidden.push(sibling);
    }
    if (parent === document.body) break;
    node = parent;
  }
  return () => {
    for (const el of hidden) el.removeAttribute('aria-hidden');
  };
}

// --- Tabbable elements ------------------------------------------------------------------------------------------

const TABBABLE =
  'a[href],area[href],button,input:not([type="hidden"]),select,textarea,iframe,audio[controls],video[controls],summary,[contenteditable]:not([contenteditable="false"]),[tabindex]';

function isTabbable(el: HTMLElement): boolean {
  if (el.tabIndex < 0 || el.hidden) return false;
  if ((el as HTMLButtonElement).disabled) return false;
  if (el.closest('[inert]')) return false;
  if (el.getClientRects().length === 0) return false;
  return getComputedStyle(el).visibility !== 'hidden';
}

/** The elements Tab can land on inside `root`, in document order. */
export function tabbablesIn(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(TABBABLE)).filter(isTabbable);
}

/** Focus the first tabbable, preferring controls over links (a dialog's first link is rarely what it wants first). */
export function focusFirstIn(root: HTMLElement): boolean {
  const all = tabbablesIn(root);
  const target = all.find((el) => el.tagName !== 'A') ?? all[0];
  if (!target) return false;
  target.focus();
  return true;
}
