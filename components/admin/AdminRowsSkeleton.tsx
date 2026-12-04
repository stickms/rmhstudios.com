import { Skeleton, SkeletonText, type SkeletonTextRole } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';

/** The inline sizes successive lines of a row take: a title, then shorter detail lines. */
const LINE_WIDTHS = ['42%', '68%', '54%', '60%'];

/**
 * An admin list before it arrives: the same ruled rows the list draws, so nothing moves when the rows land. Every
 * admin queue is one recipe (docs: components/admin/AdminRows.tsx): a `ul` on 1px rules, rows of `py-3` holding a
 * `t-heading` or `t-body` line, one or two `t-meta` lines and often a row of `sm` buttons. Pass the real list's own
 * classes (`listClassName`, `rowClassName`) and the real row's type roles (`lines`) so the placeholder cannot drift
 * from it.
 *
 * It replaced two stand-ins that looked like nothing on the page: stacks of solid `h-16` blocks (cards, where the
 * content is rules) and a centred spinner over a list whose rows have a known shape.
 *
 * The wrapper is the live region (`role="status"` with the accessible name); the rows are `aria-hidden`.
 */
export function AdminRowsSkeleton({
  label,
  rows = 3,
  lines = ['t-heading', 't-meta'],
  widths = LINE_WIDTHS,
  actions = 0,
  trailing = false,
  avatar,
  listClassName = 'border-t border-site-border',
  rowClassName = 'border-b border-site-border py-3',
  lineClassName,
  className,
}: {
  /** Already translated: what is loading ("Loading webhooks"). */
  label: string;
  /** How many rows a typical first page shows. */
  rows?: number;
  /** Each line of the real row, top to bottom: a type role, or `'button'` for an `sm` button that leads a row (an id
   * that opens the item). */
  lines?: Array<SkeletonTextRole | 'button'>;
  /** Inline size per line (any CSS length); the last entry repeats. */
  widths?: string[];
  /** How many `sm` buttons the real row's action row holds (0 = no action row). */
  actions?: number;
  /** The real row ends in one `sm` button on the text's line (`flex justify-between`), not an action row below. */
  trailing?: boolean;
  /** Side of a leading avatar in px, when the real row starts with one. */
  avatar?: number;
  /** The real list's classes (its rules). */
  listClassName?: string;
  /** The real row's classes (padding and rule). */
  rowClassName?: string;
  /** Extra classes on every line after the first (the real row's `mt-1`, say). */
  lineClassName?: string;
  className?: string;
}) {
  return (
    <div role="status" aria-label={label} data-slot="admin-rows-skeleton" className={className}>
      <ul aria-hidden className={listClassName}>
        {Array.from({ length: rows }, (_, i) => {
          const text = lines.map((role, j) =>
            role === 'button' ? (
              <Skeleton key={j} className={cn('h-9 w-40 pointer-coarse:h-11', j > 0 && lineClassName)} />
            ) : (
              <SkeletonText
                key={j}
                variant={role}
                widths={[widths[Math.min(j, widths.length - 1)] ?? '60%']}
                className={j > 0 ? lineClassName : undefined}
              />
            ),
          );
          return (
            <li key={i} className={rowClassName}>
              {avatar || trailing ? (
                <div className={trailing ? 'flex flex-wrap items-center justify-between gap-3' : 'flex items-start gap-3'}>
                  {avatar ? (
                    <Skeleton className="shrink-0 rounded-full" style={{ inlineSize: avatar, blockSize: avatar }} />
                  ) : null}
                  <div className="min-w-0 flex-1">{text}</div>
                  {trailing ? <Skeleton className="h-9 w-20 shrink-0 pointer-coarse:h-11" /> : null}
                </div>
              ) : (
                text
              )}
              {actions > 0 ? (
                <div className="mt-2 flex flex-wrap items-center gap-2">
                  {Array.from({ length: actions }, (_, k) => (
                    <Skeleton key={k} className="h-9 w-20 pointer-coarse:h-11" />
                  ))}
                </div>
              ) : null}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/**
 * Body rows for a hand-written admin table before its data arrives: the table keeps its real `<thead>` and these
 * rows take the real rows' rule and cell padding, one line of `t-meta` per cell. Put `aria-busy` on the table (or a
 * `role="status"` wrapper around it) where it is used; the rows are `aria-hidden`.
 */
export function TableSkeletonRows({
  columns,
  rows = 3,
  rowClassName = 'border-t border-site-border',
  cellClassName = 'py-3 pe-3',
  variant = 't-meta',
}: {
  columns: number;
  rows?: number;
  rowClassName?: string;
  cellClassName?: string;
  variant?: SkeletonTextRole;
}) {
  return (
    <>
      {Array.from({ length: rows }, (_, i) => (
        <tr key={i} aria-hidden className={rowClassName}>
          {Array.from({ length: columns }, (_, j) => (
            <td key={j} className={cellClassName}>
              <SkeletonText variant={variant} widths={[j === 0 ? '10ch' : '6ch']} />
            </td>
          ))}
        </tr>
      ))}
    </>
  );
}
