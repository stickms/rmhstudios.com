/** True while `html[data-jelly-motion='still']`: the visitor stopped ambient motion (WCAG 2.2.2). */
export function motionStill(
  doc: Document | undefined = typeof document === 'undefined' ? undefined : document,
): boolean {
  return doc?.documentElement.getAttribute('data-jelly-motion') === 'still';
}
