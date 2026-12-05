/**
 * The flyover's page toggle (docs/flyover.md): `Shift + ~` (`lib/shortcuts/registry.ts`) and the desktop dock button
 * switch the flyover off or on for the page being read, never the stored setting. It is one attribute,
 * `html[data-flyover-page='off']`, which the stylesheet reads; a navigation to another page clears it
 * (`installFlyover`, `components/flyover/install.ts`).
 *
 * The keystroke's guard: the site's dispatcher has already dropped typing targets, IME composition and other
 * modifiers; this repeats those cheaply and adds a held key, and a press inside a dialog, menu, listbox, combobox,
 * `[aria-modal=true]` or `[popover]`, where the key belongs to that widget. The dock button calls with no keystroke,
 * which is always allowed.
 */
const ATTR = 'data-flyover-page';

const OPEN_LAYER =
  '[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"], [role="combobox"], [aria-modal="true"], [popover]';

interface Keystroke {
  key: string;
  repeat?: boolean;
  isComposing?: boolean;
  metaKey?: boolean;
  ctrlKey?: boolean;
  altKey?: boolean;
  target?: unknown;
}

function isKeystroke(detail: unknown): detail is Keystroke {
  return typeof detail === 'object' && detail !== null && typeof (detail as { key?: unknown }).key === 'string';
}

/** True when `target` sits in an open widget, or a modal is open even though the focus has not reached it yet. */
export function insideOpenLayer(target: unknown, doc: Document): boolean {
  const el = target as { closest?: (sel: string) => unknown } | null | undefined;
  if (el && typeof el.closest === 'function' && el.closest(OPEN_LAYER)) return true;
  try {
    return doc.querySelector('[aria-modal="true"], dialog[open], [popover]:popover-open') !== null;
  } catch {
    // A browser without `:popover-open` has no popovers to be inside.
    return doc.querySelector('[aria-modal="true"], dialog[open]') !== null;
  }
}

/** Whether a toggle may happen: always for the dock button, for a keystroke only past the guard. */
export function pageToggleAllowed(detail: unknown, doc: Document): boolean {
  if (!isKeystroke(detail)) return true;
  if (detail.repeat || detail.isComposing || detail.metaKey || detail.ctrlKey || detail.altKey) return false;
  return !insideOpenLayer(detail.target, doc);
}

type Listener = (off: boolean) => void;
const listeners = new Set<Listener>();

/** True while this page view has the flyover switched off by the toggle. */
export function flyoverPageOff(doc: Document = document): boolean {
  return doc.documentElement.getAttribute(ATTR) === 'off';
}

/** Set this page view's override; listeners hear the change. */
export function setFlyoverPageOff(off: boolean, doc: Document = document): void {
  if (flyoverPageOff(doc) === off) return;
  if (off) doc.documentElement.setAttribute(ATTR, 'off');
  else doc.documentElement.removeAttribute(ATTR);
  for (const fn of [...listeners]) fn(off);
}

/**
 * Toggle this page view's flyover when the guard allows it. Returns the new state (`true` for off), or `null` when the
 * press was refused.
 */
export function toggleFlyoverPage(detail?: unknown, doc: Document = document): boolean | null {
  if (!pageToggleAllowed(detail, doc)) return null;
  const off = !flyoverPageOff(doc);
  setFlyoverPageOff(off, doc);
  return off;
}

/** Hear the page override change; returns the function that stops listening. */
export function onFlyoverPage(fn: Listener): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}
