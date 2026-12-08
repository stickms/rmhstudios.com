/**
 * The margin's notes scroll inside themselves when they are taller than the room left above the dock (site-shell.css).
 * `trackNotesMore` is the notes' ref callback: while they are cut off with more below it writes `data-more` on them,
 * and site-shell.css draws a hairline at the cut. It listens to the notes' own scroll, their size and their contents
 * (lists that arrive change the height without resizing the box); nothing runs per frame.
 */
export function trackNotesMore(el: HTMLElement | null): (() => void) | undefined {
  if (!el) return undefined;
  const update = () => {
    if (el.scrollHeight - el.scrollTop - el.clientHeight > 1) el.dataset.more = '';
    else delete el.dataset.more;
  };
  update();
  el.addEventListener('scroll', update, { passive: true });
  const resized = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(update) : null;
  resized?.observe(el);
  const changed = typeof MutationObserver !== 'undefined' ? new MutationObserver(update) : null;
  changed?.observe(el, { childList: true, subtree: true });
  return () => {
    el.removeEventListener('scroll', update);
    resized?.disconnect();
    changed?.disconnect();
    delete el.dataset.more;
  };
}
