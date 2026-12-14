/**
 * The pieces the library's flights share (book-flight.ts, album-flight.ts): a flight is a body-level layer that carries
 * an object from the shelf into its viewer across the route change, timed with the Web Animations API on the site's
 * own curves.
 */

/** Reads a timing token (an `--ease-*` custom property) so the motion stays on the site's curves. */
export function ease(name: string, fallback = 'ease-out'): string {
  const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  return v || fallback;
}

/** Animation options that hold the first and last frames. */
export function timing(duration: number, delay: number, easing: string): KeyframeAnimationOptions {
  return { duration, delay, easing, fill: 'both' };
}

/** Resolves once every animation has finished or been cancelled (a cancelled one rejecting is expected). */
export async function settled(animations: readonly Animation[]): Promise<void> {
  await Promise.allSettled(animations.map((a) => a.finished));
}
