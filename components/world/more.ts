import type { WorldBlock } from './page';

/** What asking the page for more came to: it grew, it is working on it (ask again shortly), or there is no more. */
export type MoreResult = 'grew' | 'busy' | 'done';

const busy = (control: Element): boolean =>
  control.isConnected !== false &&
  ((control as HTMLButtonElement).disabled === true || control.getAttribute('aria-busy') === 'true');

/**
 * Ask the flat page under the world for its next page (docs/world.md): find the feed's `[data-world-more]` control in
 * the column and press it (a button is clicked; a scroll sentinel is scrolled into view so its observer fires).
 * - no control: `'done'`.
 * - a button that is disabled or busy: `'busy'` at once (a request is in flight: ask again later).
 * - the column grew and the control is no longer busy: `'grew'` (a spinner that grows the column waits for its data).
 * - `timeoutMs` without growth: `'busy'` if the control is still busy, else `'done'`; with growth, `'grew'`.
 * `signal` abandons the wait (resolving `'done'`) and releases the observer and timers.
 */
export function requestMore(column: Element, timeoutMs = 8000, signal?: AbortSignal): Promise<MoreResult> {
  const control = column.querySelector('[data-world-more]');
  if (!control) return Promise.resolve('done');
  const isButton = control.tagName === 'BUTTON';
  if (isButton && busy(control)) return Promise.resolve('busy');
  const before = column.scrollHeight;
  return new Promise<MoreResult>((resolve) => {
    let grew = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let poll: ReturnType<typeof setInterval> | undefined;
    const ro = new ResizeObserver(() => check());
    const done = (r: MoreResult) => {
      clearTimeout(timer);
      clearInterval(poll);
      ro.disconnect();
      signal?.removeEventListener('abort', onAbort);
      resolve(r);
    };
    const onAbort = () => done('done');
    // Growth is seen by the observer; a busy flag clearing afterwards is not a resize, so it is polled.
    const check = () => {
      if (column.scrollHeight > before) grew = true;
      if (grew && !busy(control)) done('grew');
    };
    if (signal?.aborted) return resolve('done');
    signal?.addEventListener('abort', onAbort);
    ro.observe(column);
    poll = setInterval(check, 150);
    timer = setTimeout(() => done(grew ? 'grew' : busy(control) ? 'busy' : 'done'), timeoutMs);
    if (isButton) (control as HTMLButtonElement).click();
    else window.scrollTo({ top: (window.scrollY || 0) + control.getBoundingClientRect().top - window.innerHeight / 2 });
  });
}

/**
 * The blocks of a later collect that the world does not hold yet: a row that scrolled out of a virtual list and back
 * is a new element for the same post, so a post `key` already `taken` is dropped (blocks without one pass). The rest
 * are renumbered to continue the page's ids from `next`.
 */
export function newOnly(blocks: WorldBlock[], taken: Set<string>, next: number): WorldBlock[] {
  const out: WorldBlock[] = [];
  for (const b of blocks) {
    if (b.key) {
      if (taken.has(b.key)) continue;
      taken.add(b.key);
    }
    out.push({ ...b, id: next + out.length });
  }
  return out;
}
