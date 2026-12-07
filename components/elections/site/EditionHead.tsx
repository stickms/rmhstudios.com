/**
 * The edition head every RMH Elections page opens with: a 3px ink rule across the measure, a Space Mono caps line (the
 * cycle and the page name on the highlighter band, the cycle date at the far end), then the page's own headline.
 * It is what makes nine pages read as pages of one edition (docs/superpowers/specs/2026-12-07-elections-site-scheme.md).
 * Each part is its own bidi isolate, so a right-to-left page keeps "cycle · page" in reading order and the digits whole.
 */
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useElectionsLive } from './context';

export function EditionHead({ page }: { page: string }) {
  const { cycle } = useElectionsLive();
  const { date } = useLocaleFormat();
  return (
    <p className="pg-ed">
      <span data-lbl>
        <bdi>{cycle.title}</bdi>
        {' · '}
        <bdi>{page}</bdi>
      </span>
      <bdi className="pg-num">{date(`${cycle.date}T12:00:00Z`, { timeZone: 'UTC', year: 'numeric', month: 'short', day: 'numeric' })}</bdi>
    </p>
  );
}
