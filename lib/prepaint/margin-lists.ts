import type { PrepaintCtx } from './types';

/** How many rows each of the margin's sections held when it last landed on this device, in this order, joined by ":". */
export const MARGIN_LISTS_KEY = 'rmh-margin-lists';
/** The margin's own sections (components/shell/MarginLists.tsx), in the order they stand, and the most rows each shows. */
export const MARGIN_ROWS = { today: 4, tags: 5, posts: 3, people: 3, communities: 3, library: 3 } as const;
export type MarginSectionId = keyof typeof MARGIN_ROWS;
export const MARGIN_IDS = Object.keys(MARGIN_ROWS) as MarginSectionId[];

/**
 * The margin's sections load in their own chunk once the browser is idle, a moment after the page; mounting into
 * nothing they pushed what is under them down. The server draws a reserve of their shape at the most rows each can have
 * (components/shell/MarginListsReserve.tsx); this sets how many of those rows show, as `--margin-<id>`, from what this
 * device last saw, so from the first frame the reserve is exactly as tall as the sections will be. Nothing stored (a
 * first visit) reserves nothing, and the sections arrive with their own fade.
 */
export function marginListsStep({ html }: PrepaintCtx): void {
  // Home's unfinished things, which the server draws and this device may have hidden (components/feed/ResumeRail.tsx).
  if (localStorage.getItem('rmh-resume-hidden') === 'true') html.setAttribute('data-resume-off', '');
  const held = (localStorage.getItem(MARGIN_LISTS_KEY) || '').split(':');
  if (held.length !== MARGIN_IDS.length) return;
  MARGIN_IDS.forEach((id, i) => {
    if (/^[0-5]$/.test(held[i]!)) html.style.setProperty(`--margin-${id}`, held[i]!);
  });
}
