/** The room kept between the margin and the window's top and bottom edges (the iOS edge contract's 16px). */
const EDGE = 16;

/**
 * The margin scrolls with the page and holds once its end is in view (owner, 2026-12-14: "make the right sidebar scroll
 * with the page so it can be longer"). It is `position: sticky` (site-shell.css); this writes the offset it sticks at,
 * `--margin-stick`: 16px while it fits the window, and otherwise as far above the top as it is taller than the window,
 * so it rides up with the page until its foot is 16px off the bottom and stays there. Nothing is ever cut off.
 *
 * Cost: a ResizeObserver on the margin and a `resize` listener; nothing runs per frame or per scroll.
 */
export function stickMargin(el: HTMLElement | null): (() => void) | undefined {
  if (!el) return undefined;
  // On the frame, so the globe's box reads it too while it is laid over the margin (globe-home.ts).
  const frame = el.parentElement ?? el;
  const update = () => {
    const room = window.innerHeight - el.offsetHeight - EDGE;
    frame.style.setProperty('--margin-stick', `${Math.min(EDGE, Math.round(room))}px`);
  };
  update();
  const resized = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(update) : null;
  resized?.observe(el);
  window.addEventListener('resize', update, { passive: true });
  return () => {
    resized?.disconnect();
    window.removeEventListener('resize', update);
    frame.style.removeProperty('--margin-stick');
  };
}
