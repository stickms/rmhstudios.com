/**
 * A list of references as cited: authors, year, title, venue, linked to the DOI or report. It carries no look of its
 * own: each page styles the list through `className` and the `data-part` hooks (authors, title, venue, note).
 */
import type { ReactNode } from 'react';
import { REFERENCES } from './references';
import type { RefId } from './references';

export function RefList({
  ids,
  notes,
  className,
  dimmed,
  marks,
}: {
  ids: readonly RefId[];
  notes?: Partial<Record<RefId, ReactNode>>;
  className?: string;
  /** Entries to set back (kept in the list, drawn quieter). */
  dimmed?: ReadonlySet<RefId>;
  /** A short word shown before an entry, for state that must not rest on colour or opacity alone. */
  marks?: Partial<Record<RefId, ReactNode>>;
}) {
  return (
    <ol className={className}>
      {ids.map((id) => {
        const r = REFERENCES[id];
        return (
          <li key={id} id={`ref-${id}`} data-ref={id} data-dim={dimmed?.has(id) ? "" : undefined}>
            {marks?.[id] ? <span data-part="mark">{marks[id]}</span> : null}
            <span data-part="authors">{r.authors}</span> ({r.year}).{' '}
            <a data-part="title" href={r.url} rel="noopener noreferrer" target="_blank">
              {r.title}
            </a>
            . <span data-part="venue">{r.venue}</span>.
            {notes?.[id] ? <span data-part="note">{notes[id]}</span> : null}
          </li>
        );
      })}
    </ol>
  );
}
