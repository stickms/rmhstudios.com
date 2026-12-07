/**
 * A numbered reference list for the foot of a page, with each entry's citation id as its anchor. The look is the page's
 * (`styles/refs.css` binds it to the page tokens); the data is `data/citations.ts`.
 */
import { citation } from './data/citations';
import type { CitationId } from './data/citations';

export function RefList({ ids, title, className = '' }: { ids: readonly CitationId[]; title: string; className?: string }) {
  return (
    <aside className={`dl-rl ${className}`.trim()} aria-label={title}>
      <h2 className="dl-rl-title">{title}</h2>
      <ol className="dl-rl-list">
        {ids.map((id) => {
          const c = citation(id);
          return (
            <li key={id}>
              <span className="dl-rl-authors">{c.authors}</span> ({c.year}). <cite>{c.title}</cite>. <span className="dl-rl-venue">{c.venue}</span>
              {c.where ? ` ${c.where}` : ''}.
            </li>
          );
        })}
      </ol>
    </aside>
  );
}
