/**
 * /rmh-research: the bench. The search instrument first (a co-scientist is a utility before it is a brochure), then
 * the index lately (the most cited articles of the last three months, live from OpenAlex), the four domains as
 * folders with each field's count, and the r-index.
 */
import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { Folders } from './Folders';
import { ArrowIcon } from './icons';
import { LedgerSkeleton, SourceError, WorkRow } from './rows';
import { useArrival } from './arrive';
import { SearchBox } from './SearchBox';
import { useNumber } from './shared';

function Headline({ lines }: { lines: { text: string; tone?: boolean }[] }) {
  return (
    <h1 className="rr-display rr-lines">
      {lines.map((l, i) => (
        <span key={i} className={l.tone ? 'rr-tone' : undefined}>
          <span style={{ ['--l' as string]: i }}>{l.text}</span>
        </span>
      ))}
    </h1>
  );
}

export default function HomePage() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const num = useNumber();
  const pulse = useQuery(pulseQueryOptions());
  const arrive = useArrival(!pulse.isPending);
  const counts = new Map((pulse.data?.fields ?? []).map((f) => [f.id, f.count]));
  const max = Math.max(...(pulse.data?.results ?? []).map((w) => w.citedBy), 1);
  const since = pulse.data?.since
    ? new Intl.DateTimeFormat(i18n.language, { month: 'long', year: 'numeric', timeZone: 'UTC' }).format(new Date(pulse.data.since))
    : '';

  return (
    <>
      <section className="rr-wrap hm-hero">
        <p className="rr-label hm-kicker">{t('rr-home-kicker', { defaultValue: 'A research co-scientist for any field' })}</p>
        <Headline
          lines={[
            { text: t('rr-home-line-1', { defaultValue: 'Every paper.' }) },
            { text: t('rr-home-line-2', { defaultValue: 'Every field.' }) },
            { text: t('rr-home-line-3', { defaultValue: 'One bench.' }), tone: true },
          ]}
        />
        <div className="hm-hero-side">
          <p className="rr-lede">
            {t('rr-home-lede', {
              defaultValue:
                'Look up any paper or researcher across 250 million works, open what is free to read, and see how far a result travelled.',
            })}
          </p>
        </div>
        <div className="hm-search">
          <SearchBox examples />
        </div>
        <dl className="rr-stats hm-stats" style={{ ['--cols' as string]: 3 }}>
          <div className="rr-stat">
            <dt className="rr-label">{t('rr-home-stat-works', { defaultValue: 'Works indexed' })}</dt>
            <dd className="rr-stat-n">{t('rr-home-stat-works-n', { defaultValue: '250M+' })}</dd>
          </div>
          <div className="rr-stat">
            <dt className="rr-label">{t('rr-home-stat-fields', { defaultValue: 'Fields' })}</dt>
            <dd className="rr-stat-n">26</dd>
          </div>
          <div className="rr-stat">
            <dt className="rr-label">{t('rr-home-stat-new', { defaultValue: 'New articles since {{since}}', since })}</dt>
            {/* The pulse has no short form: when it could not be fetched today the figure is left out. */}
            <dd className="rr-stat-n">{pulse.data ? (pulse.data.mode === 'top' ? '–' : num(pulse.data.total)) : '…'}</dd>
          </div>
        </dl>
      </section>

      {pulse.data?.mode === 'top' ? null : (
        <section className="rr-section rr-rule-top" aria-labelledby="hm-lately">
          <div className="rr-wrap">
            <header className="rr-sechead">
              <p className="rr-label">{t('rr-home-lately-label', { defaultValue: 'Fig. 1 · The index lately' })}</p>
              <h2 id="hm-lately" className="rr-h2">
                {t('rr-home-lately', { defaultValue: 'Cited most, published in the last three months' })}
              </h2>
            </header>
            {pulse.isPending ? (
              <LedgerSkeleton rows={5} />
            ) : pulse.isError ? (
              <SourceError onRetry={() => void pulse.refetch()} />
            ) : (
              <ol className={`rr-ledger ${arrive}`}>
                {pulse.data.results.map((w, i) => (
                  <WorkRow key={w.id} work={w} n={i + 1} max={max} i={i} />
                ))}
              </ol>
            )}
          </div>
        </section>
      )}

      <section className="rr-section rr-rule-top" aria-labelledby="hm-fields">
        <div className="rr-wrap">
          <header className="rr-sechead">
            <p className="rr-label">{t('rr-home-fields-label', { defaultValue: 'Fig. 2 · Filed by domain' })}</p>
            <h2 id="hm-fields" className="rr-h2">
              {t('rr-home-fields', { defaultValue: 'Four domains, 26 fields, one search' })}
            </h2>
            <Link to="/rmh-research/fields" className="rr-btn rr-btn--quiet">
              {t('rr-home-fields-all', { defaultValue: 'All fields' })}
              <ArrowIcon />
            </Link>
          </header>
          <Folders counts={counts} />
        </div>
      </section>

      <section className="rr-section rr-rule-top" aria-labelledby="hm-r">
        <div className="rr-wrap hm-r">
          <div className="hm-r-mark" aria-hidden="true">
            r
          </div>
          <div className="hm-r-copy">
            <p className="rr-label">{t('rr-home-r-label', { defaultValue: 'Fig. 3 · The r‑index' })}</p>
            <h2 id="hm-r" className="rr-h2">
              {t('rr-home-r-title', { defaultValue: 'How far did the work travel?' })}
            </h2>
            <p className="rr-prose">
              {t('rr-home-r-body', {
                defaultValue:
                  'The h-index counts citations. The r-index counts the ones that resonate: from people who are not the authors, from papers that were built on in turn, and twice over when they cross into another field. Measure any researcher from live data.',
              })}
            </p>
            <div className="hm-r-actions">
              <Link to="/rmh-research/r-index" className="rr-btn rr-btn--primary">
                {t('rr-home-r-cta', { defaultValue: 'Measure someone' })}
              </Link>
              <Link to="/rmh-research/authors" className="rr-btn">
                {t('rr-home-r-register', { defaultValue: 'The register' })}
              </Link>
            </div>
          </div>
        </div>
      </section>
    </>
  );
}
