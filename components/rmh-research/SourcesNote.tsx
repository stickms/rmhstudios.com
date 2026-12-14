/**
 * Under a list of search results: one line per index that was asked, with what it did (its count, still answering,
 * left out this time), then the notices the sources' terms ask for, then how the joined list is ordered. The state is
 * always words, never a colour.
 */
import { useTranslation } from 'react-i18next';
import { requiredCredits, SOURCES } from '@/lib/rmh-research/scholar/sources';
import type { SourceRun, WorkSearchResult } from '@/lib/rmh-research/scholar/types';
import { RequiredCredits } from './SourceCredits';
import { useNumber } from './shared';

function useRunText() {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  return (run: SourceRun): string => {
    switch (run.state) {
      case 'ok':
        return run.total != null
          ? t('rr-st-ok', { defaultValue: '{{n}} found', n: num(run.total) })
          : t('rr-st-answered', { defaultValue: 'Answered' });
      case 'empty':
        return t('rr-st-empty', { defaultValue: 'Nothing found' });
      case 'pending':
        return t('rr-st-pending', { defaultValue: 'Still answering' });
      case 'timeout':
        return t('rr-st-timeout', { defaultValue: 'Did not answer in time' });
      case 'skipped':
        return run.skip === 'cooling'
          ? t('rr-st-cooling', { defaultValue: 'Resting after errors' })
          : run.skip === 'allowance'
            ? t('rr-st-allowance', { defaultValue: 'Resting until tomorrow' })
            : t('rr-st-busy', { defaultValue: 'Busy, left out this time' });
      default:
        return t('rr-st-error', { defaultValue: 'Did not answer' });
    }
  };
}

export function SourcesNote({ result }: { result: WorkSearchResult }) {
  const { t } = useTranslation('c-rmh-research');
  const text = useRunText();
  const asked = result.sources.map((r) => r.source);
  const need = requiredCredits(asked);
  if (!result.sources.length) return null;
  return (
    <aside className="sr-sources" aria-label={t('rr-foot-sources', { defaultValue: 'Sources' })}>
      <ul className="sr-runs">
        {result.sources.map((run) => (
          <li key={run.source} className="rr-meta" data-state={run.state}>
            <span className="sr-run-name">{SOURCES[run.source].name}</span>
            <span aria-hidden="true"> · </span>
            <span className="rr-vh">, </span>
            {text(run)}
          </li>
        ))}
      </ul>
      {need.ncbi || need.arxiv ? (
        <div className="rr-credits">
          <RequiredCredits ncbi={need.ncbi} arxiv={need.arxiv} />
        </div>
      ) : null}
      {/* The order explained is the joined list's; one index alone keeps that index's own order. */}
      {result.source === 'all' ? (
        <details className="sr-how">
          <summary className="rr-btn rr-btn--quiet rr-btn--sm">{t('rr-sr-how', { defaultValue: 'How this list is ordered' })}</summary>
          <p className="rr-prose">
            {t('rr-sr-how-body', {
              defaultValue:
                'Each paper scores on how many of your words its title holds, how high each index ranked it, and its citations per year. Errata and retracted papers sink, and records that hold few of your words drop out.',
            })}
          </p>
        </details>
      ) : null}
    </aside>
  );
}
