/**
 * The sidebar as one list to drag (Settings → Layout, `components/site/SidebarEditMode.tsx`): each group's header and
 * its places, in order, and then the places that are not in the sidebar. Every edit is a move in this list, by
 * pointer or by keyboard, and {@link prefFromRows} turns the list back into the saved preference. Pure, so the rules
 * are tested (lib/__tests__/sidebar-arrange.test.ts).
 *
 * One switch says whether a place is in the sidebar: pinned or not (owner, 2026-12-18: "combine the show/hide and
 * pin/unpin system to just be pin/unpin"). Underneath, a place the sidebar shows by default is unpinned by hiding it,
 * and a place it shows only when asked (the Toolbox, `SIDEBAR_PINNABLE`) is pinned by adding it; the stored shape is
 * unchanged. Feed is always in the sidebar ({@link ALWAYS_PINNED}).
 */
import type { SidebarPref, SidebarSegment } from './home-widgets';
import { SIDEBAR_PINNABLE, arrangeableLeaves, isPinnablePlace, sidebarSegments } from './sidebar-nav';

/** Places that cannot leave the sidebar: Feed, the way home (owner, 2026-12-18). */
export const ALWAYS_PINNED: ReadonlySet<string> = new Set(['/']);

export type ArrangeRow =
  | { kind: 'group'; id: string; name: string }
  | { kind: 'place'; id: string }
  /** The divider before the places that are not in the sidebar; always the last header. */
  | { kind: 'off' };

export const rowKey = (row: ArrangeRow): string => (row.kind === 'group' ? `g:${row.id}` : row.kind === 'off' ? 'off' : `p:${row.id}`);

/** Every place that could be in the sidebar, in the default order, pinnables last. */
function allPlaces(): string[] {
  const pinnable = SIDEBAR_PINNABLE.map((p) => p.id);
  return [...arrangeableLeaves(pinnable).keys()];
}

/** The preference as one list: the groups with the places in them, then the divider, then the places left out. */
export function arrangeRows(pref: SidebarPref): ArrangeRow[] {
  const hidden = new Set(pref.hidden);
  const rows: ArrangeRow[] = [];
  const inside = new Set<string>();
  for (const group of sidebarSegments(pref, { includeHidden: true })) {
    rows.push({ kind: 'group', id: group.id, name: group.name });
    for (const leaf of group.items) {
      if (hidden.has(leaf.id)) continue;
      inside.add(leaf.id);
      rows.push({ kind: 'place', id: leaf.id });
    }
  }
  rows.push({ kind: 'off' });
  for (const id of allPlaces()) if (!inside.has(id)) rows.push({ kind: 'place', id });
  return rows;
}

/**
 * The list back as a preference. A place after the divider is out of the sidebar: a default place is hidden, a pinnable
 * one is not pinned. `order` is kept as it was (it only orders the default groups, which saved groups replace).
 */
export function prefFromRows(rows: readonly ArrangeRow[], pref: SidebarPref): SidebarPref {
  const segments: SidebarSegment[] = [];
  const pinned: string[] = [];
  const hidden: string[] = [];
  let off = false;
  for (const row of rows) {
    if (row.kind === 'off') off = true;
    else if (row.kind === 'group') segments.push({ id: row.id, name: row.name, items: [] });
    else if (off && !ALWAYS_PINNED.has(row.id)) {
      if (!isPinnablePlace(row.id)) hidden.push(row.id);
    } else {
      if (isPinnablePlace(row.id)) pinned.push(row.id);
      segments[segments.length - 1]?.items.push(row.id);
    }
  }
  return { pinned, hidden, order: pref.order, segments };
}

/** Where the divider is, and so where the groups end. */
const offIndex = (rows: readonly ArrangeRow[]) => rows.findIndex((r) => r.kind === 'off');

/**
 * Move the place at `from` so it lands at `to` in the list without it. A place stays after the first group's header;
 * Feed stays before the divider; a place dropped among the places left out goes to the end of them.
 */
export function movePlace(rows: readonly ArrangeRow[], from: number, to: number): ArrangeRow[] {
  const row = rows[from];
  if (!row || row.kind !== 'place') return rows.slice();
  const rest = rows.filter((_, i) => i !== from);
  const divider = offIndex(rest);
  let at = Math.max(1, Math.min(to, rest.length));
  if (at > divider) {
    if (ALWAYS_PINNED.has(row.id)) at = divider;
    else at = rest.length;
  }
  rest.splice(at, 0, row);
  return rest;
}

/** The rows of the group whose header is at `start`: the header and its places. */
function blockEnd(rows: readonly ArrangeRow[], start: number): number {
  let end = start + 1;
  while (end < rows.length && rows[end]!.kind === 'place') end++;
  return end;
}

/** The group headers before the divider, as indexes. */
export function groupStarts(rows: readonly ArrangeRow[]): number[] {
  const out: number[] = [];
  rows.forEach((r, i) => {
    if (r.kind === 'group') out.push(i);
  });
  return out;
}

/** Move the group at position `from` (0 for the first) to position `to`, its places with it. */
export function moveGroup(rows: readonly ArrangeRow[], from: number, to: number): ArrangeRow[] {
  const starts = groupStarts(rows);
  if (from === to || from < 0 || from >= starts.length) return rows.slice();
  const target = Math.max(0, Math.min(to, starts.length - 1));
  const blocks = starts.map((s) => rows.slice(s, blockEnd(rows, s)));
  const [moved] = blocks.splice(from, 1);
  blocks.splice(target, 0, moved!);
  const tail = rows.slice(offIndex(rows));
  return [...blocks.flat(), ...tail];
}

/**
 * One step for the keyboard: a place moves past its neighbour, so past a group's header into the group before or
 * after it, and past the divider out of the sidebar or back in. Returns the list unchanged where it cannot go.
 */
export function stepPlace(rows: readonly ArrangeRow[], index: number, by: -1 | 1): ArrangeRow[] {
  const row = rows[index];
  if (!row || row.kind !== 'place') return rows.slice();
  const divider = offIndex(rows);
  if (index > divider) {
    // Out of the sidebar: up brings it back, to the end of the last group; down does nothing (that list has no order).
    return by === -1 ? movePlace(rows, index, divider) : rows.slice();
  }
  if (by === -1 && index <= 1) return rows.slice();
  if (by === 1 && index + 1 === divider) return movePlace(rows, index, rows.length);
  return movePlace(rows, index, index + by);
}

/** Pin or unpin one place: unpinning sends it after the divider, pinning brings it to the end of the last group. */
export function setPinned(rows: readonly ArrangeRow[], id: string, pinned: boolean): ArrangeRow[] {
  const index = rows.findIndex((r) => r.kind === 'place' && r.id === id);
  if (index < 0 || (!pinned && ALWAYS_PINNED.has(id))) return rows.slice();
  const out = index > offIndex(rows);
  if (pinned === !out) return rows.slice();
  return movePlace(rows, index, pinned ? offIndex(rows) : rows.length);
}

/** A new, empty group at the end of the groups. */
export function addGroup(rows: readonly ArrangeRow[], id: string): ArrangeRow[] {
  const out = rows.slice();
  out.splice(offIndex(rows), 0, { kind: 'group', id, name: '' });
  return out;
}

/** Remove the group at position `at`; its places join the group before it (the one after, for the first). */
export function removeGroup(rows: readonly ArrangeRow[], at: number): ArrangeRow[] {
  const starts = groupStarts(rows);
  if (starts.length <= 1 || at < 0 || at >= starts.length) return rows.slice();
  const start = starts[at]!;
  if (at > 0) return rows.filter((_, i) => i !== start);
  // The first group: its places go to the top of the next one, under that group's header.
  const end = blockEnd(rows, start);
  const places = rows.slice(start + 1, end);
  const rest = rows.slice(end);
  return [rest[0]!, ...places, ...rest.slice(1)];
}

/** Rename the group with `id`. */
export function renameGroup(rows: readonly ArrangeRow[], id: string, name: string): ArrangeRow[] {
  return rows.map((r) => (r.kind === 'group' && r.id === id ? { ...r, name } : r));
}
