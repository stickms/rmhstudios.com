/**
 * Under a list of search results: how many were found, one plain sentence for the indexes that did not answer or were
 * left out, then the notices the sources' terms ask for, then how the joined list is ordered. The state is always words,
 * never a colour.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { requiredCredits, SOURCES } from '@/lib/rmh-research/scholar/sources';
import type { SourceRun, WorkSearchResult } from '@/lib/rmh-research/scholar/types';
import { RequiredCredits } from './SourceCredits';
import { Act } from './paper/controls';
import { useNumber } from './shared';

const NAMES = (runs: SourceRun[]) => runs.map((r) => SOURCES[r.source].name).join(', ');

export function SourcesNote({ result }: { result: WorkSearchResult }) {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  const [how, setHow] = useState(false);
  const asked = result.sources.map((r) => r.source);
  const missed = result.sources.filter((r) => r.state === 'error' || r.state === 'timeout');
  const left = result.sources.filter((r) => r.state === 'skipped');
  const need = requiredCredits(asked);
  if (!result.sources.length) return null;
  return (
    <aside className="pp-sr-sources" aria-label={t('rr-foot-sources', { defaultValue: 'Sources' })}>
      <ul className="pp-sr-runs" hidden={!(result.total > 0 || missed.length || left.length)}>
        {result.total > 0 ? <li>{t('rr-st-ok', { defaultValue: '{{n}} found', n: num(result.total) })}</li> : null}
        {missed.length ? <li>{t('pp-sr-missed', { defaultValue: '{{names}} did not answer.', names: NAMES(missed) })}</li> : null}
        {left.length ? <li>{t('pp-sr-left-out', { defaultValue: '{{names}} left out this time.', names: NAMES(left) })}</li> : null}
      </ul>
      {need.ncbi || need.arxiv ? (
        <div className="pp-sr-credits">
          <RequiredCredits ncbi={need.ncbi} arxiv={need.arxiv} />
        </div>
      ) : null}
      {/* The order explained is the joined list's; one index alone keeps that index's own order. */}
      {result.source === 'all' ? (
        <div>
          <Act onClick={() => setHow((v) => !v)} aria-expanded={how} aria-controls="pp-sr-how">
            {t('rr-sr-how', { defaultValue: 'How this list is ordered' })}
          </Act>
          <p id="pp-sr-how" className="pp-sr-note" hidden={!how}>
            {t('rr-sr-how-body', {
              defaultValue:
                'Each paper scores on how many of your words its title holds, how high each index ranked it, and its citations per year. Errata and retracted papers sink, and records that hold few of your words drop out.',
            })}
          </p>
        </div>
      ) : null}
    </aside>
  );
}
