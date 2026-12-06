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
