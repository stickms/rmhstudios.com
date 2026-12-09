import type { PrepaintCtx } from './types';

/** How many rows the margin's two lists held when they last landed on this device: `tags:people` (MarginLists). */
export const MARGIN_LISTS_KEY = 'rmh-margin-lists';
/** Rows each list shows at most (MarginLists slices the Explore data to these). */
export const MARGIN_TAG_ROWS = 5;
export const MARGIN_PEOPLE_ROWS = 3;

/**
 * The margin's lists (Trending, Who to follow) load in their own chunk once the browser is idle, a moment after the
 * page; mounting into nothing they pushed "Write a post" and the foot links down. The server draws a reserve of their
 * shape at the most rows each can have, hidden; this marks how many rows of each this device last saw, so from the
 * first frame the reserve shows exactly those (components/shell/site-shell.css) and nothing moves when the lists land.
 * Nothing stored (a first visit) reserves nothing, and the lists arrive with their own fade.
 */
export function marginListsStep({ html }: PrepaintCtx): void {
  const m = /^([0-5]):([0-3])$/.exec(localStorage.getItem(MARGIN_LISTS_KEY) || '');
  if (!m) return;
  html.setAttribute('data-margin-tags', m[1]);
  html.setAttribute('data-margin-people', m[2]);
}
