import type { PrepaintCtx } from './types';

/** How long after a page is left the next one may still pick the water up, ms (lib/planet/planet.ts writes the key). */
const FRESH_MS = 5000;
/** A planet that was there this fast, ms, is worth waiting for: about three frames. */
export const QUICK_MS = 50;

/**
 * The water goes on across a page load (docs/design/navigation.md): this page is first seen as the last one was left.
 *
 *  - Where the planet was quick to draw on the last page, this one's first paint waits for it (`blocking="render"`), and
 *    its first frame is the one the last page would have drawn next.
 *  - Anywhere else, and in a browser that does not know `blocking`, the first paint shows the still planet with the ember
 *    where it was, and not already at the place it is running to.
 */
export function planetStep({ doc, html }: PrepaintCtx): void {
  const kept = JSON.parse(sessionStorage.getItem('rmh-planet') || '{}') as {
    at?: number;
    ember?: string;
    cost?: number;
  };
  if (!(Date.now() - kept.at! < FRESH_MS)) return;
  const file = doc.querySelector<HTMLLinkElement>('link[data-planet]');
  // Written into the document, so it runs once the page is read and before it is shown. A script made by hand would run
  // before the planet's markup is there. Never once the document is read: `write` would then empty it.
  if (file && kept.cost! <= QUICK_MS && doc.readyState === 'loading')
    doc.write(`<script type="module" blocking="render" src="${file.href}"></script>`);
  const at = /^(-?\d+) (-?\d+) (\d+)$/.exec(kept.ember || '');
  if (!at) return;
  html.setAttribute('data-ember-kept', '');
  ['x', 'y', 'r'].forEach((name, i) => html.style.setProperty(`--ember-${name}`, `${at[i + 1]}px`));
}
