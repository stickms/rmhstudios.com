/** One place in the stem, in the order it is drawn. */
export interface StemRow {
  /** The row's own height, without the page's index that may hang under it. */
  size: number;
  /** Which group it is in: an index into `heads`. */
  group: number;
  /** Feed, and the place on screen: these never give way. */
  keep: boolean;
}

export interface StemFit {
  shown: boolean[];
  /** The groups with a place in view, whose heads are drawn. */
  groups: ReadonlySet<number>;
  /** The height the page's index is given. Under its own height, it scrolls. */
  local: number;
}

/** What a page's index under its place keeps however short the window is: its margins and two 28px rows. */
const LOCAL_FLOOR = 64;

/** The height of every place, every group's head and the page's index. */
export function stemHeight(rows: readonly StemRow[], heads: readonly number[], local = 0): number {
  const groups = new Set(rows.map((row) => row.group));
  let sum = local;
  for (const row of rows) sum += row.size;
  for (const group of groups) sum += heads[group] ?? 0;
  return sum;
}

/**
 * Which places the stem shows in `room` pixels (owner, 2026-12-27: with many tools pinned "the sidebar goes blank"; the
 * rest should "resize above it to focus on the opened tab", and "always keep the feed visible"). When they do not all
 * fit, a "More" row (`more` pixels) holds the ones that give way. Feed and the place on screen, with its page's index
 * under it (`local` pixels), are paid for first; the others then take what is left in order, so they give way from the
 * last one up. A group's head (`heads`: its hairline and name) goes with its last place. An index taller than what Feed
 * and its own row leave is given that much, and scrolls.
 */
export function fitStem(
  rows: readonly StemRow[],
  heads: readonly number[],
  room: number,
  local = 0,
  more = 0,
): StemFit {
  if (stemHeight(rows, heads, local) <= room) {
    return { shown: rows.map(() => true), groups: new Set(rows.map((row) => row.group)), local };
  }
  const shown = rows.map((row) => row.keep);
  const groups = new Set<number>();
  const cost = (row: StemRow) => row.size + (groups.has(row.group) ? 0 : (heads[row.group] ?? 0));
  // Nothing gives way when only Feed and the open place are listed, so there is nothing for "More" to hold.
  let used = rows.every((row) => row.keep) ? 0 : more;
  for (const row of rows) {
    if (!row.keep) continue;
    used += cost(row);
    groups.add(row.group);
  }
  const given = Math.min(local, Math.max(LOCAL_FLOOR, room - used));
  used += given;
  for (const [i, row] of rows.entries()) {
    if (row.keep) continue;
    used += cost(row);
    if (used > room) break;
    shown[i] = true;
    groups.add(row.group);
  }
  return { shown, groups, local: given };
}
