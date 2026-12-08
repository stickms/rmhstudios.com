import { useMemo, useState, type ReactNode } from 'react';
import { ArrowDown, ArrowUp } from 'lucide-react';
import { AdminScroll } from '@/components/admin/AdminRows';
import { useArrival } from '@/components/ui/arrive';
import { SkeletonText } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';

export interface Column<T> {
  id: string;
  /** Already-translated header text. */
  header: string;
  render: (row: T) => ReactNode;
  /** Present => the column is sortable by this value. */
  sortValue?: (row: T) => number | string;
  align?: 'left' | 'right';
  /** Extra classes for the body cell, per row (tone colouring). */
  cellClass?: (row: T) => string | undefined;
}

interface DataTableProps<T> {
  rows: T[];
  columns: Column<T>[];
  rowKey: (row: T) => string;
  initialSort?: {
    id: string;
    dir: 'asc' | 'desc';
  };
  /** Cap on rendered rows (sorting still sees all of them). */
  limit?: number;
  empty: string;
  /** Already-translated names for the sort buttons' accessible label. */
  sortLabel: (header: string) => string;
  /**
   * The rows have not arrived. The header row draws for real (it is chrome) and the body holds `skeletonRows` rows on
   * the real rows' rules and padding, so the table is its loaded shape from the first frame.
   */
  loading?: boolean;
  /** Placeholder rows while loading: a typical first screen of this table. */
  skeletonRows?: number;
  /** Already translated: the accessible name of the loading table ("Loading slow queries"). */
  loadingLabel?: string;
  /**
   * Already translated: what the table lists, the name of its scrolling region. Without one the region is named by
   * its column headers.
   */
  label?: string;
}

/**
 * A sortable table inside a horizontal scroller (`AdminScroll`), so a wide
 * table scrolls in the column instead of widening the page. Headers of sortable columns are buttons
 * carrying `aria-sort` on the `<th>`.
 */
export function DataTable<T>({
  rows,
  columns,
  rowKey,
  initialSort,
  limit = 200,
  empty,
  sortLabel,
  loading = false,
  skeletonRows = 5,
  loadingLabel,
  label,
}: DataTableProps<T>) {
  const [sort, setSort] = useState(initialSort ?? null);
  // The rows replace the placeholder rows the reader saw: they fade in (M9); the header never moved.
  const arrival = useArrival(!loading);

  const sorted = useMemo(() => {
    if (!sort) return rows;
    const col = columns.find((c) => c.id === sort.id);
    if (!col?.sortValue) return rows;
    const get = col.sortValue;
    const dir = sort.dir === 'asc' ? 1 : -1;
    return [...rows].sort((a, b) => {
      const av = get(a);
      const bv = get(b);
      return (av < bv ? -1 : av > bv ? 1 : 0) * dir;
    });
  }, [rows, columns, sort]);

  if (!loading && rows.length === 0) {
    return <p className="t-body py-4 text-site-text-muted">{empty}</p>;
  }

  return (
    <AdminScroll
      role={loading ? 'status' : 'region'}
      tabIndex={loading ? undefined : 0}
      label={(loading ? loadingLabel : label) ?? columns.map((c) => c.header).join(', ')}
    >
      <table className="t-body w-full min-w-max">
        <thead>
          <tr>
            {columns.map((c) => {
              const active = sort?.id === c.id;
              return (
                <th
                  key={c.id}
                  scope="col"
                  aria-sort={active ? (sort.dir === 'asc' ? 'ascending' : 'descending') : undefined}
                  className={cn('py-2 pe-4 last:pe-0 t-label', c.align === 'right' ? 'text-end' : 'text-start')}
                >
                  {c.sortValue && !loading ? (
                    <button
                      type="button"
                      aria-label={sortLabel(c.header)}
                      onClick={() =>
                        setSort(
                          active && sort.dir === 'desc'
                            ? {
                                id: c.id,
                                dir: 'asc',
                              }
                            : {
                                id: c.id,
                                dir: 'desc',
                              },
                        )
                      }
                      className={cn(
                        'inline-flex items-center gap-1 rounded-site hover:text-site-text',
                        active && 'text-site-text',
                      )}
                    >
                      {c.header}
                      {active &&
                        (sort.dir === 'asc' ? (
                          <ArrowUp className="size-3" aria-hidden />
                        ) : (
                          <ArrowDown className="size-3" aria-hidden />
                        ))}
                    </button>
                  ) : (
                    c.header
                  )}
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody className={arrival}>
          {loading
            ? Array.from({ length: skeletonRows }, (_, i) => (
                <tr key={i} aria-hidden className="border-t border-site-border">
                  {columns.map((c, j) => (
                    <td key={c.id} className="py-2 pe-4 last:pe-0">
                      <SkeletonText
                        variant="t-body"
                        widths={[j === 0 ? '12ch' : '6ch']}
                        lineClassName={c.align === 'right' ? 'justify-end' : undefined}
                      />
                    </td>
                  ))}
                </tr>
              ))
            : null}
          {sorted.slice(0, loading ? 0 : limit).map((row) => (
            <tr key={rowKey(row)} className="border-t border-site-border">
              {columns.map((c) => (
                <td
                  key={c.id}
                  className={cn(
                    'py-2 pe-4 last:pe-0 tabular-nums text-site-text',
                    c.align === 'right' ? 'text-end' : 'text-start',
                    c.cellClass?.(row),
                  )}
                >
                  {c.render(row)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </AdminScroll>
  );
}
