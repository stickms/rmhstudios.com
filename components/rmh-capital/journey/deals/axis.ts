/**
 * Where the Transactions chapter's axis breaks: the five empty decades from $100 to $10 million are one decade of
 * track. The rail's readout runs linearly in x across the break, so inside it the same linear map is the honest one.
 *
 * The track is the decade stretches from $1 (x = 0) to $100 (x = 2), then the break (one decade of track standing for
 * x = 2 to 7), then the stretches from $10 million (x = 7) to $10 trillion (x = 13).
 */

/** The empty span: the axis value where the break begins and where it ends. */
export const BREAK_FROM = 2;
export const BREAK_TO = 7;

/** From a stop's place on the axis, how far back and forward (in decades) a ticket still counts as on its screen. */
export const SEEN_BEHIND = 0.7;
export const SEEN_AHEAD = 1.4;

/**
 * The transactions on screen when the rail reads place `x` on the axis: those whose amount (`logs`, in decades) lies
 * within a window around `x` (a wide screen shows two tickets at once), or only the nearest one when `wide` is false
 * (a phone shows one ticket). The rail names their clients; it is empty between tickets, where the rail prints the
 * amount at that place instead.
 */
export function seenAt<T extends string>(x: number, logs: Record<T, number>, wide: boolean): T[] {
  const ids = (Object.keys(logs) as T[]).filter((id) => logs[id] >= x - SEEN_BEHIND && logs[id] <= x + SEEN_AHEAD);
  ids.sort((a, b) => logs[a] - logs[b]);
  return wide ? ids : ids.sort((a, b) => Math.abs(logs[a] - x) - Math.abs(logs[b] - x)).slice(0, 1);
}
