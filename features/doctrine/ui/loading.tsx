/**
 * Doctrine's placeholders: still wells on the Doctrine panel colour (`--doctrine-bg-secondary`), never a pulse (Steel
 * M6), inside a status region with a name so a screen reader hears that something is loading. The blocks stand in for
 * content only; the page's heading, tabs and table heads render for real around them.
 */
import type { CSSProperties, ReactNode } from 'react';
import { cn } from '@/lib/utils';

const WELL: CSSProperties = { background: 'var(--doctrine-bg-secondary)' };

/** One still block at the content's size. */
export function DoctrineBlock({ className }: { className?: string }) {
  return <div aria-hidden className={cn('rounded-lg', className)} style={WELL} />;
}

/** A status region around placeholder blocks: a visually hidden label, and the blocks hidden from assistive tech. */
export function DoctrineLoading({
  label,
  className,
  children,
}: {
  label: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <div role="status" aria-busy="true" className={className}>
      <span className="sr-only">{label}</span>
      {children}
    </div>
  );
}

/**
 * A table's rows while it loads, under its real `<thead>`: one bar per cell, in the cells' own padding, so the head
 * stays put and the rows land where these were. `cells` gives each column's padding classes and alignment.
 */
export function DoctrineTableRows({
  label,
  cells,
  rows = 8,
}: {
  label: string;
  cells: readonly { pad: string; end?: boolean; width: string }[];
  rows?: number;
}) {
  return (
    <tbody aria-busy="true">
      {Array.from({ length: rows }, (_, r) => (
        <tr key={r} className="border-t border-white/[0.04]" aria-hidden={r > 0 || undefined}>
          {cells.map((c, i) => (
            <td key={i} className={c.pad}>
              {r === 0 && i === 0 ? <span className="sr-only" role="status">{label}</span> : null}
              <span aria-hidden className={cn('flex h-[1lh] items-center', c.end && 'justify-end')}>
                <span className="block h-[0.72em] rounded-sm" style={{ ...WELL, inlineSize: c.width }} />
              </span>
            </td>
          ))}
        </tr>
      ))}
    </tbody>
  );
}
