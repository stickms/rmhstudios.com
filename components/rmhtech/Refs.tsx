/** A list of references as cited: authors, year, title, venue, linked to the DOI or report. */
import type { ReactNode } from 'react';
import { REFERENCES } from './references';
import type { RefId } from './references';

export function RefList({ ids, notes }: { ids: readonly RefId[]; notes?: Partial<Record<RefId, ReactNode>> }) {
  return (
    <ol className="k-refs" data-stagger="">
      {ids.map((id) => {
        const r = REFERENCES[id];
        return (
          <li key={id} className="k-ref" id={`ref-${id}`}>
            <span className="k-ref-authors">{r.authors}</span> ({r.year}).{' '}
            <a className="k-link" href={r.url} rel="noopener noreferrer" target="_blank">
              {r.title}
            </a>
            . <span className="k-ref-venue">{r.venue}</span>.
            {notes?.[id] ? <span className="k-ref-note">{notes[id]}</span> : null}
          </li>
        );
      })}
    </ol>
  );
}
