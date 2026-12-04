/**
 * The page toggle's keyboard guard (Sprint 16, 03; REF-F02). `Shift + ~` is declared in `lib/shortcuts/registry.ts`,
 * which is on every page's critical path, so its handler only raises `toggle-page` with the keystroke; the guard lives
 * here, in the engine's lazy chunk, and the engine applies it before it toggles. The site's dispatcher has already
 * dropped typing targets, IME composition and other modifiers; this repeats those cheaply and adds the rest: a held
 * key, and a press inside a dialog, menu, listbox, combobox, `[aria-modal=true]` or `[popover]`, where the key belongs
 * to that widget. The dock button raises the event with no keystroke, which is always allowed.
 */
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

/** Whether a `toggle-page` event may toggle: always for the dock button, for a keystroke only past the guard. */
export function pageToggleAllowed(detail: unknown, doc: Document): boolean {
  if (!isKeystroke(detail)) return true;
  if (detail.repeat || detail.isComposing || detail.metaKey || detail.ctrlKey || detail.altKey) return false;
  return !insideOpenLayer(detail.target, doc);
}
