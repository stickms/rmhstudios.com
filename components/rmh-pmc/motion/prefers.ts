/** True when the visitor asked for reduced motion. Always false on the server. */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** True for a mouse-like primary pointer (hover and precision). False on the server. */
export function hasFinePointer(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(pointer: fine)').matches;
}

/** Where a pinned scene may pin: room for a full step on one screen, and motion allowed. */
export const PIN_QUERY = '(min-width: 768px) and (min-height: 700px) and (prefers-reduced-motion: no-preference)';

/** The complement of `PIN_QUERY` for motion-allowed visitors: the stacked layout. */
export const STACK_QUERY = '(max-width: 767px), (max-height: 699px)';

/** Dispatched on a `.pin-step` when scrolling makes it the current step. */
export const STEP_CURRENT_EVENT = 'pmc:step-current';

/**
 * Start a muted decorative video. The browser may refuse (autoplay blocked, or a
 * `NotAllowedError`/`AbortError` when the element is paused or removed first):
 * that is expected, and the poster simply stays. Any other failure is re-thrown,
 * so it reaches the global error report instead of vanishing.
 */
export function playMuted(video: HTMLVideoElement): void {
  void video.play().catch((error: unknown) => {
    if (error instanceof DOMException && (error.name === 'NotAllowedError' || error.name === 'AbortError')) return;
    throw error;
  });
}
