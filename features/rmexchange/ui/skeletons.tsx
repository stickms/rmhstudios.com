/**
 * Placeholders for the exchange's data cells. Each one is the real row's own geometry (the ladder's 24px rows, the
 * tape's three columns, a table row's paddings), so nothing moves when the first snapshot replaces it. Only data is
 * drawn as a skeleton: the column heads, tab strips and controls around these stay real.
 */
import { Skeleton } from '@/components/ui/skeleton';

/** Ladder rows: the same `h-6 grid-cols-2 px-3` as `LevelRow`, a price bar and a size bar. */
export function BookRowsSkeleton({ count }: { count: number }) {
  return (
    <ul aria-hidden>
      {Array.from({ length: count }, (_, i) => (
        <li key={i} className="grid h-6 grid-cols-2 items-center px-3 pointer-coarse:h-11">
          <Skeleton className="h-3 w-12" />
          <Skeleton className="h-3 justify-self-end" style={{ inlineSize: `${2 + ((i * 7) % 3)}rem` }} />
        </li>
      ))}
    </ul>
  );
}

/** Tape rows: the same `h-6 grid-cols-[1fr_auto_4.5rem]` as a printed trade. */
export function TapeRowsSkeleton({ count }: { count: number }) {
  return (
    <ul aria-hidden>
      {Array.from({ length: count }, (_, i) => (
        <li key={i} className="grid h-6 grid-cols-[1fr_auto_4.5rem] items-center gap-2 px-3">
          <Skeleton className="h-3 w-12" />
          <Skeleton className="h-3 w-8" />
          <Skeleton className="h-2.5 w-14 justify-self-end" />
        </li>
      ))}
    </ul>
  );
}

/**
 * Body rows for a panel table: one cell per column at the panels' `px-3 py-1.5` with the row rule. `cols` is the extra
 * class of each column's cell (`''` for none), so a column the head hides on phones (`hidden sm:table-cell`) hides here
 * too.
 */
export function TableRowsSkeleton({
  cols,
  rows = 3,
  pad = 'px-3 py-1.5',
}: {
  cols: readonly string[];
  rows?: number;
  /** The real cells' padding (the views' tables use `py-2`). */
  pad?: string;
}) {
  return (
    <tbody aria-hidden>
      {Array.from({ length: rows }, (_, r) => (
        <tr key={r} className="border-b border-site-border">
          {cols.map((extra, c) => (
            <td key={c} className={`t-body ${pad} ${extra}`}>
              <span className="flex h-[1lh] items-center">
                <Skeleton className="h-[0.72em] w-full max-w-16" />
              </span>
            </td>
          ))}
        </tr>
      ))}
    </tbody>
  );
}

/** News rows: the time and the headline of `News`, on the same rules. */
export function NewsRowsSkeleton({ rows = 3 }: { rows?: number }) {
  return (
    <ul aria-hidden>
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} className="flex items-baseline gap-3 border-b border-site-border px-3 py-1.5">
          <span className="t-meta flex h-[1lh] items-center">
            <Skeleton className="h-[0.72em] w-14" />
          </span>
          <span className="t-body flex h-[1lh] flex-1 items-center">
            <Skeleton className="h-[0.72em]" style={{ inlineSize: `${58 + ((i * 17) % 30)}%` }} />
          </span>
        </li>
      ))}
    </ul>
  );
}
