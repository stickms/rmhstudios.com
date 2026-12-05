import type { WorldBlock } from './page';

/**
 * Ask the flat page under the world for its next page (docs/world.md): find the feed's `[data-world-more]` control in
 * the column and press it (a button is clicked; a scroll sentinel is scrolled into view so its observer fires). It
 * resolves `true` once the column has grown, `false` at once when there is nothing to press (no control, or a button
 * that is disabled or busy), and `false` after `timeoutMs` without growth.
 */
export function requestMore(doc: Document, column: Element, timeoutMs = 8000): Promise<boolean> {
  void doc;
  const control = column.querySelector('[data-world-more]');
  if (!control) return Promise.resolve(false);
  const isButton = control.tagName === 'BUTTON';
  if (isButton && ((control as HTMLButtonElement).disabled || control.getAttribute('aria-busy') === 'true')) {
    return Promise.resolve(false);
  }
  const before = column.scrollHeight;
  return new Promise<boolean>((resolve) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const ro = new ResizeObserver(() => {
      if (column.scrollHeight > before) done(true);
    });
    const done = (grew: boolean) => {
      clearTimeout(timer);
      ro.disconnect();
      resolve(grew);
    };
    ro.observe(column);
    timer = setTimeout(() => done(false), timeoutMs);
    if (isButton) (control as HTMLButtonElement).click();
    else window.scrollTo({ top: (window.scrollY || 0) + control.getBoundingClientRect().top - window.innerHeight / 2 });
  });
}

/**
 * The blocks of a later collect that the world does not hold yet: a row that scrolled out of a virtual list and back
 * is a new element with the same link, so a link already `taken` is dropped (blocks without one pass). The rest are
 * renumbered to continue the page's ids from `next`.
 */
export function newOnly(blocks: WorldBlock[], taken: Set<string>, next: number): WorldBlock[] {
  const out: WorldBlock[] = [];
  for (const b of blocks) {
    if (b.href) {
      if (taken.has(b.href)) continue;
      taken.add(b.href);
    }
    out.push({ ...b, id: next + out.length });
  }
  return out;
}
