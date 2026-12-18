/**
 * Keeps `animationiteration` listeners off the document, so infinite CSS animations stay on the compositor.
 *
 * Blink fires `animationiteration` only when someone listens for it. While a document has such a listener, every CSS
 * animation that loops has to come back to the main thread at each of its iteration boundaries, so the event can be
 * dispatched. React's root registers a listener for every event it can delegate, this one included, on the container
 * it hydrates, and this site hydrates the document. So every looping animation woke the main thread once per loop, and
 * each wake restyled every running animation on the page. That was measured on the Rebar & Rutabaga pages in Chromium
 * 158, at rest with their scripts stopped: Menu and Reservations spent 33 and 38 ms a second on the main thread and
 * ran 6-11 main frames a second. With the listener gone, both spent 0.
 *
 * Nothing on the site uses `onAnimationIteration` (`lib/__tests__/animation-iteration-guard.test.ts` keeps it that
 * way), so this drops that one registration on `document` and nothing else. A listener on any element still works:
 * code that needs the event listens on the element that animates.
 */
const GUARDED = 'animationiteration';

export function installAnimationIterationGuard(doc: Document = document): void {
  const marker = doc as Document & { __rmhIterationGuard?: true };
  if (marker.__rmhIterationGuard) return;
  marker.__rmhIterationGuard = true;
  const add = doc.addEventListener;
  doc.addEventListener = function (
    this: Document,
    type: string,
    listener: EventListenerOrEventListenerObject | null,
    options?: boolean | AddEventListenerOptions,
  ) {
    if (type === GUARDED || !listener) return;
    return add.call(this, type, listener, options);
  } as Document['addEventListener'];
}
