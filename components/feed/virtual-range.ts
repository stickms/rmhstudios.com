/**
 * The pure half of `VirtualPostList`'s flyover widening (Sprint 16, 21; plan §How a surface opts in, step 3).
 *
 * While the flyover is active the scene is posed over a window of `WINDOW_ABOVE` viewport heights above the reader, so a
 * windowed list mounts the rows whose extent reaches into that band as well as the ones it already mounts. Off, the
 * extra is 0 and the range is the library's own, so the list renders exactly as it did before.
 */
import { defaultRangeExtractor, type Range } from '@tanstack/react-virtual';

/** A row's extent in document px (the virtualizer's own `start` and `end`, which include its scroll margin). */
export interface RowExtent {
  start: number;
  end: number;
}

/**
 * The indexes to mount: the default range, plus every row above it whose extent reaches `extraPx` above the top of the
 * viewport (`scrollOffset`, document px). Rows are walked upward from the range's first row and the walk stops at the
 * first row that ends above the limit, so it costs only the rows it adds. `extent` is undefined for an index the
 * virtualizer has not measured or estimated; the walk stops there too.
 */
export function flyoverRange(
  range: Range,
  extraPx: number,
  scrollOffset: number,
  extent: (index: number) => RowExtent | undefined,
): number[] {
  const base = defaultRangeExtractor(range);
  const first = base[0];
  if (!(extraPx > 0) || first === undefined) return base;
  const limit = scrollOffset - extraPx;
  const above: number[] = [];
  for (let i = first - 1; i >= 0; i -= 1) {
    const row = extent(i);
    if (!row || row.end <= limit) break;
    above.push(i);
  }
  return above.length === 0 ? base : [...above.reverse(), ...base];
}

/**
 * Whether the mounted rows changed: the virtualizer mounting a row inside the list's fixed-height box changes no size
 * 01's `ResizeObserver` watches (V-8), so the list tells the engine itself. `prev` is null before the first report.
 */
export function rowsChanged(prev: readonly (string | number)[] | null, next: readonly (string | number)[]): boolean {
  if (prev === null) return true;
  if (prev.length !== next.length) return true;
  for (let i = 0; i < next.length; i += 1) if (prev[i] !== next[i]) return true;
  return false;
}
