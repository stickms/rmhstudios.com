/**
 * 5 Its time (FINAL.md section 8.3 and 9): the works that cite a paper and the works it cites, per publication year,
 * on one linear scale. The paper's year is the judgement bar. References hang to the inline start of each year,
 * citing works to its inline end, and anything on the wrong side of the bar (a reference dated after the paper, a
 * citing work dated before it) is dotted and counted. The counts come from two `group_by=publication_year` calls
 * (`/api/research/work/time`), kept 24 hours and admitted by the credit gate's page lane; refused, the figure is the
 * uncounted stub and the time the day's allowance returns. The strokes are decorative: the summary and the table twin
 * carry every number.
 */
import { useTranslation } from 'react-i18next';
import type { Work } from '@/lib/rmh-research/scholar/types';
import { timeRows, type TimeRow } from '@/lib/rmh-research/worked-out';
import { useArrival } from './arrive';
import { useFig } from './fig';
import { Address, Legend, Measure, sectionId, Siglum } from './notation';
import { nextUtcMidnight, useLocalTime } from './shared';
import { useWorkTime } from './work-data';

/** The rows to draw: every year with a count, and the paper's own year, always, because it is the bar. */
function rowsFor(citing: readonly { year: number; count: number }[], references: readonly { year: number; count: number }[], paperYear: number | null): TimeRow[] {
  const rows = timeRows(citing, references);
  if (paperYear != null && !rows.some((r) => r.year === paperYear)) {
    rows.push({ year: paperYear, references: 0, citing: 0 });
    rows.sort((a, b) => a.year - b.year);
  }
  return rows;
}

export function ItsTime({ work, hasB }: { work: Work; hasB: boolean }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const fig = useFig();
  const local = useLocalTime();
  const time = useWorkTime(work);
  const arrive = useArrival(!time.q.isPending || !time.open);
  if (!time.open) return null;
  const title = t('rr-wk-time', { defaultValue: 'Its time' });
  const data = time.q.data;
  const full = data?.mode === 'full' ? data : null;
  const thisYear = new Date().getUTCFullYear();
  const paperYear = work.year;
  const rows = full ? rowsFor(full.citing, full.references, paperYear) : [];
  // References and citing works differ by orders of magnitude, so each side is on its own linear scale (the caption says so).
  const baseRefs = Math.max(1, ...rows.map((r) => r.references));
  const baseCites = Math.max(1, ...rows.map((r) => r.citing));
  const sum = (xs: readonly { count: number }[]) => xs.reduce((n, x) => n + x.count, 0);
  const span = (xs: readonly { year: number }[]) => [xs[0]?.year ?? 0, xs[xs.length - 1]?.year ?? 0] as const;
  const citingBefore = full && paperYear != null ? sum(full.citing.filter((c) => c.year < paperYear)) : 0;
  const refsAfter = full && paperYear != null ? sum(full.references.filter((c) => c.year > paperYear)) : 0;
  const rtl = /^ar(?:-|$)/i.test(i18n.language);
  const word = (key: 'before' | 'after') =>
    key === 'before' ? t('rr-wk-time-before', { defaultValue: 'dated before it' }) : t('rr-wk-time-after', { defaultValue: 'dated after it' });
  return (
    <section id={sectionId('5')} className="wk-time" aria-labelledby="wk-time-h">
      <div className="rr-addressed">
        <Address n="5" title={title} />
        <h2 id="wk-time-h" className="wk-h">
          {title}
        </h2>
      </div>
      <div ref={time.ref} className="wk-time__body">
        {time.q.isPending && !time.held ? (
          <p className="wk-lede" aria-busy="true">
            <span className="rr-skel" style={{ inlineSize: 'min(100%, 360px)', blockSize: 16 }} />
          </p>
        ) : !full ? (
          <div className="wk-time__none">
            <Measure value={null} base={1} label={title} uncounted={t('rr-wk-time-uncounted', { defaultValue: 'not counted today' })} />
            {time.held ? (
              <button type="button" className="rr-btn" onClick={time.ask}>
                {t('rr-wk-show-time', { defaultValue: 'Count its time' })}
              </button>
            ) : (
              <p className="wk-note" suppressHydrationWarning>
                {data?.mode === 'uncounted' && data.until
                  ? t('rr-wk-time-refused', { defaultValue: 'OpenAlex is resting. It can be counted after {{time}}.', time: local(data.until ?? nextUtcMidnight()) })
                  : time.q.isError
                    ? t('rr-wk-time-failed', { defaultValue: 'OpenAlex did not answer. Nothing is cached for this question.' })
                    : t('rr-wk-time-none', { defaultValue: 'No index counts the time of this record.' })}
              </p>
            )}
          </div>
        ) : (
          <figure className="wk-time__fig">
            <figcaption className="wk-time__cap">
              <span className="wk-formula" aria-hidden="true" dir="ltr">
                c(ξ)
              </span>{' '}
              {hasB
                ? t('rr-wk-time-cap-b', { defaultValue: 'Citing works from the citations index,', })
                : t('rr-wk-time-cap', { defaultValue: 'Citing works from the citations index.' })}
              {hasB ? <> <Siglum s="B" />.</> : null}{' '}
              {t('rr-wk-time-scale-2', { defaultValue: 'Each side is on its own linear scale.' })}
            </figcaption>
            <p className="wk-time__summary">
              {full.references.length
                ? t('rr-wk-time-sum-refs', {
                    defaultValue: 'References, {{n}}, from {{from}} to {{to}}.',
                    n: fig(sum(full.references)),
                    from: span(full.references)[0],
                    to: span(full.references)[1],
                  })
                : t('rr-wk-time-sum-no-refs', { defaultValue: 'No references are dated.' })}{' '}
              {full.citing.length
                ? t('rr-wk-time-sum-cites', {
                    defaultValue: 'Citing works, {{n}}, from {{from}} to {{to}}.',
                    n: fig(sum(full.citing)),
                    from: span(full.citing)[0],
                    to: span(full.citing)[1],
                  })
                : t('rr-wk-time-sum-no-cites', { defaultValue: 'No citing works are dated.' })}
              {citingBefore > 0 ? (
                <>
                  {' '}
                  {t('rr-wk-time-sum-before', { defaultValue: 'Citing works {{word}}, {{n}}.', word: word('before'), n: fig(citingBefore) })}
                </>
              ) : null}
              {refsAfter > 0 ? (
                <>
                  {' '}
                  {t('rr-wk-time-sum-after', { defaultValue: 'References {{word}}, {{n}}.', word: word('after'), n: fig(refsAfter) })}
                </>
              ) : null}
            </p>
            <div className="wk-time__head" aria-hidden="true">
              <span>{t('rr-wk-time-refs', { defaultValue: 'It cites' })}</span>
              <span />
              <span>{t('rr-wk-time-cites', { defaultValue: 'Cites it' })}</span>
            </div>
            <ol className={`wk-time__rows ${arrive}`} aria-hidden="true">
              {rows.map((r, i) => {
                const own = r.year === paperYear;
                return (
                  <li key={r.year} className="wk-time__row" data-paper={own ? '' : undefined}>
                    <div className="wk-time__side wk-time__side--refs" dir={rtl ? 'ltr' : 'rtl'}>
                      {r.references > 0 ? (
                        <Measure
                          value={r.references}
                          base={baseRefs}
                          state={paperYear != null && r.year > paperYear ? 'outside' : 'counted'}
                          label={String(r.year)}
                          showValue={false}
                          order={i}
                        />
                      ) : null}
                      <span className="wk-time__n rr-num" dir="ltr">
                        {r.references > 0 ? fig(r.references) : ''}
                      </span>
                    </div>
                    <span className="wk-time__year rr-num">
                      {r.year}
                      {own ? <small>{t('rr-wk-time-published', { defaultValue: 'published' })}</small> : null}
                    </span>
                    <div className="wk-time__side wk-time__side--cites" dir={rtl ? 'rtl' : 'ltr'}>
                      {r.citing > 0 ? (
                        <Measure
                          value={r.citing}
                          base={baseCites}
                          state={paperYear != null && r.year < paperYear ? 'outside' : r.year === thisYear ? 'open' : 'counted'}
                          label={String(r.year)}
                          showValue={false}
                          order={i}
                        />
                      ) : null}
                      <span className="wk-time__n rr-num" dir="ltr">
                        {r.citing > 0 ? fig(r.citing) : ''}
                      </span>
                    </div>
                  </li>
                );
              })}
            </ol>
            <Legend marks={['counted', 'open', 'outside']} className="wk-time__legend" />
            <details className="wk-time__table">
              <summary>{t('rr-wk-time-table', { defaultValue: 'Years as a table' })}</summary>
              <div className="wk-table-wrap" role="region" tabIndex={0} aria-label={t('rr-wk-time-table', { defaultValue: 'Years as a table' })}>
                <table>
                  <thead>
                    <tr>
                      <th scope="col">{t('rr-wk-time-year', { defaultValue: 'Year' })}</th>
                      <th scope="col">{t('rr-wk-time-col-refs', { defaultValue: 'References' })}</th>
                      <th scope="col">{t('rr-wk-time-col-cites', { defaultValue: 'Citing works' })}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {rows.map((r) => (
                      <tr key={r.year}>
                        <th scope="row">{r.year}</th>
                        <td>{fig(r.references)}</td>
                        <td>{fig(r.citing)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </details>
          </figure>
        )}
      </div>
    </section>
  );
}
