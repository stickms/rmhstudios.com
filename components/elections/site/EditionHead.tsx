/**
 * The edition head every RMH Elections page opens with: a 3px ink rule across the measure, a Space Mono caps line (the
 * cycle and the page name on the highlighter band, the cycle date at the far end), then the page's own headline.
 * It is what makes nine pages read as pages of one edition (docs/superpowers/specs/2026-12-07-elections-site-scheme.md).
 */
import { useElectionsLive } from './context';

export function EditionHead({ page }: { page: string }) {
  const { cycle } = useElectionsLive();
  return (
    <p className="pg-ed">
      <span data-lbl>
        {cycle.title}
        {' · '}
        {page}
      </span>
      <span className="pg-num">{cycle.date}</span>
    </p>
  );
}
