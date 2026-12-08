import type { YearSection } from './roadmap-types';
import { eraKindFor } from './roadmap-model';

/** One milestone: an ink title at 15/600 over its muted line. */
function MilestoneCard({ title, body }: { title: string; body: string }) {
  return (
    <div data-slot="card" className="roadmap-card py-3">
      <h3 className="mb-1 text-body leading-[22px] font-semibold text-site-text">{title}</h3>
      <p className="t-body text-site-text-muted">{body}</p>
    </div>
  );
}

/** One chronological era: a node on the rail, the year in ink, a quiet tagline, and its milestones. */
export function EraSection({ section }: { section: YearSection }) {
  return (
    <section className="roadmap-era relative ps-10" data-era={eraKindFor(section.year)}>
      {/* The rail, a hairline running the full height of the era, with the era's node on it. */}
      <span aria-hidden className="roadmap-spine" />
      <span aria-hidden className="roadmap-node" />

      {/* Era header — big display year + quiet tagline. */}
      <header className="mb-4">
        <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
          <span className="roadmap-year text-2xl sm:text-3xl">{section.year}</span>
          <span className="t-meta">{section.tagline}</span>
        </div>
      </header>

      {/* Milestone grid — staggered into view via the shared motion primitives. */}
      <div className="grid grid-cols-1 gap-x-8 gap-y-2 sm:grid-cols-2">
        {section.milestones.map((milestone, i) => (
          <div key={`${section.year}-${i}`} className="flex">
            <MilestoneCard title={milestone.title} body={milestone.body} />
          </div>
        ))}
      </div>
    </section>
  );
}
