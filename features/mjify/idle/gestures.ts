/**
 * Which inputs scroll the page, for the datamosh (spec 8.4): while a takeover shows, these mosh it instead of returning
 * the page. Pure over the event and the document it is given, so it is tested without a browser. Rides in the shell
 * mounts chunk with the mount: no imports.
 */

/** Keys that scroll the document. The scroll they cause moshes the takeover. */
const SCROLL_KEYS = new Set([
  'ArrowUp',
  'ArrowDown',
  'ArrowLeft',
  'ArrowRight',
  'PageUp',
  'PageDown',
  'Home',
  'End',
  ' ',
]);

/** A key reaches the page's scroll only when nothing that takes keys has focus (a button takes Space, a slider arrows). */
function keyScrollsPage(target: EventTarget | null, doc: Document): boolean {
  return target === doc.body || target === doc.documentElement || target === doc;
}

/**
 * Whether this input may be the start of a scroll of the page: a wheel; a finger or a pen going down or moving (each
 * can pan a touch screen, and a tap still returns the page on `pointerup`, which a pan cancels); a scroll key with no
 * modifier while nothing that takes keys has focus. A mouse moving or pressed is not.
 */
export function scrollGesture(e: Event, doc: Document): boolean {
  switch (e.type) {
    case 'wheel':
    case 'touchstart':
    case 'touchmove':
      return true;
    case 'pointerdown':
    case 'pointermove':
      return (e as PointerEvent).pointerType !== 'mouse';
    case 'keydown':
    case 'keyup': {
      const k = e as KeyboardEvent;
      return SCROLL_KEYS.has(k.key) && !k.ctrlKey && !k.metaKey && !k.altKey && keyScrollsPage(k.target, doc);
    }
    default:
      return false;
  }
}

/**
 * A scroll of the document itself, not of a box inside it. A page whose body is its scroller scrolls a box: the
 * window's offsets, which the mosh reads, stay put, so that scroll returns the page like any other.
 */
export function documentScroll(e: Event, doc: Document): boolean {
  return e.target === doc;
}

/**
 * The layout viewport the takeover's square is cut from (FR-I2), at the screen's density. A phone's browser resizes
 * the window and the visual viewport as its toolbars show and hide on scroll, and a pinch zoom moves the visual
 * viewport: neither changes this, so neither tears the takeover down. A rotation, a window resize or a browser zoom
 * does.
 */
export function layoutKey(doc: Document = document, dpr: number = window.devicePixelRatio): string {
  const root = doc.documentElement;
  return `${root.clientWidth}x${root.clientHeight}@${dpr}`;
}
