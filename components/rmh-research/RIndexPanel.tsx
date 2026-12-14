/**
 * A researcher's r-index, measured from live OpenAlex data: the button that starts a measurement, its progress while
 * the job runs (the page polls every two seconds; the floor of r rises as papers are measured), and the answer. The
 * answer shows the sieve: each core paper's citations, then the live ones, then the carried ones, and where the
 * work travelled by citing field. A run that waits for the next OpenAlex allowance says when it starts, and the page
 * stops polling until then.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { HttpError } from '@/lib/http';
import { startRIndex } from '@/lib/rmh-research/scholar-actions';
import { rIndexQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { RIndexState } from '@/lib/rmh-research/scholar/types';
import { Link } from '@tanstack/react-router';
import { AlertIcon } from './icons';
import { FieldChip, PaperA } from './rows';
import { useCompact, useLocalTime, useNumber } from './shared';
import { useFieldNames } from './labels';

function Sieve({ state }: { state: RIndexState }) {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  const rows = state.core.slice(0, 12);
  const max = Math.max(1, ...rows.map((p) => Math.max(p.raw, p.score)));
  // On a phone each row stacks, and these name its four counts (the column heads are hidden there).
  const labels = {
    raw: t('rr-ri-raw', { defaultValue: 'Citations' }),
    live: t('rr-ri-live', { defaultValue: 'Resonant' }),
    carried: t('rr-ri-carried', { defaultValue: 'Carried' }),
    score: t('rr-ri-score', { defaultValue: 'Score' }),
  };
  return (
    <figure className="rr-fig ri-sieve">
      <figcaption>
        <b>{t('rr-ri-sieve-label', { defaultValue: 'Fig. A · The sieve' })}</b>
        <span>{t('rr-ri-sieve-caption', { defaultValue: 'Each core paper’s citations, its resonant ones, and its score with carried citations counted twice.' })}</span>
      </figcaption>
      <ul className="ri-legend" aria-hidden="true">
        <li>
          <i className="ri-key ri-key--raw" />
          {t('rr-ri-raw', { defaultValue: 'Citations' })}
        </li>
        <li>
          <i className="ri-key ri-key--live" />
          {t('rr-ri-live', { defaultValue: 'Resonant' })}
        </li>
        <li>
          <i className="ri-key ri-key--score" />
          {t('rr-ri-score', { defaultValue: 'Score' })}
        </li>
      </ul>
      <div className="rr-table-wrap" role="region" tabIndex={0} aria-label={t('rr-ri-sieve-label', { defaultValue: 'Fig. A · The sieve' })}>
      <table className="ri-table">
        <thead>
          <tr>
            <th scope="col">{t('rr-ri-paper', { defaultValue: 'Paper' })}</th>
            <th scope="col" className="ri-n">{t('rr-ri-raw', { defaultValue: 'Citations' })}</th>
            <th scope="col" className="ri-n">{t('rr-ri-live', { defaultValue: 'Resonant' })}</th>
            <th scope="col" className="ri-n">{t('rr-ri-carried', { defaultValue: 'Carried' })}</th>
            <th scope="col" className="ri-n">{t('rr-ri-score', { defaultValue: 'Score' })}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((p, i) => (
            <tr key={p.id} data-rr-in style={{ ['--i' as string]: i }}>
              <th scope="row">
                <PaperA id={p.id} className="ri-title rr-src">
                  {p.title}
                </PaperA>
                <span className="ri-bars" aria-hidden="true">
                  <span className="ri-bar ri-bar--raw" style={{ ['--w' as string]: p.raw / max }} />
                  <span className="ri-bar ri-bar--live" style={{ ['--w' as string]: p.live / max }} />
                  <span className="ri-bar ri-bar--score" style={{ ['--w' as string]: p.score / max }} />
                </span>
              </th>
              <td className="ri-n" data-label={labels.raw}>
                {num(p.raw)}
              </td>
              <td className="ri-n" data-label={labels.live}>
                {num(p.live)}
              </td>
              <td className="ri-n" data-label={labels.carried}>
                {num(p.carried)}
              </td>
              <td className="ri-n ri-score" data-label={labels.score}>
                {num(p.score)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      </div>
    </figure>
  );
}

function Reach({ state }: { state: RIndexState }) {
  const { t } = useTranslation('c-rmh-research');
  const compact = useCompact();
  const names = useFieldNames();
  const rows = state.reach.slice(0, 8);
  const total = state.reach.reduce((n, r) => n + r.count, 0);
  // Reach costs credit, so a run skips it when the day's allowance is low; the figure is left out and says so.
  if (state.reachFrom === 0) return <p className="rr-meta ri-reach-none">{t('rr-ri-reach-none', { defaultValue: 'Reach was not measured this time.' })}</p>;
  if (!rows.length || total === 0) return null;
  return (
    <figure className="rr-fig ri-reach">
      <figcaption>
        <b>{t('rr-ri-reach-label', { defaultValue: 'Fig. B · Reach' })}</b>
        <span>{t('rr-ri-reach-caption-2', { defaultValue: 'Fields of the cited papers that cite the twelve strongest papers.' })}</span>
      </figcaption>
      <ul className="ri-reach-list">
        {rows.map((r) => (
          <li key={r.field.id}>
            <FieldChip field={r.field} />
            <span className="rr-meter-track" aria-hidden="true">
              <span className="rr-meter-fill" style={{ ['--v' as string]: r.count / (rows[0]?.count || 1) }} />
            </span>
            <span className="rr-num ri-reach-n">
              {compact(r.count)}
              <span className="rr-vh"> {names.field(r.field)}</span>
            </span>
          </li>
        ))}
      </ul>
    </figure>
  );
}

export function RIndexPanel({ authorId, name }: { authorId: string; name: string }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const num = useNumber();
  const qc = useQueryClient();
  const opts = rIndexQueryOptions(authorId);
  const q = useQuery({
    ...opts,
    refetchInterval: (query) => {
      const st = query.state.data?.state;
      // A run waiting for the next allowance will not move before then: no polling.
      if (st?.waitingUntil) return false;
      return st?.status === 'queued' || st?.status === 'running' ? 2000 : false;
    },
  });
  const start = useMutation({
    mutationFn: () => startRIndex(authorId),
    onSuccess: (res) => qc.setQueryData(opts.queryKey, { state: res.state }),
  });
  const state = q.data?.state ?? null;
  const local = useLocalTime();
  const waiting = !!state?.waitingUntil && (state.status === 'queued' || state.status === 'running');
  const moving = !waiting && (state?.status === 'queued' || state?.status === 'running');
  const failedText = () => {
    switch (state?.errorCode) {
      case 'source':
        return t('rr-ri-err-source', { defaultValue: 'OpenAlex stopped answering. Start it again in a few minutes.' });
      case 'timeout':
        return t('rr-ri-err-timeout', { defaultValue: 'The measurement took too long and stopped. Start it again.' });
      case 'allowance':
        return t('rr-ri-err-allowance', { defaultValue: 'The day’s allowance ran out twice. Start it again tomorrow.' });
      default:
        // A stopped run, or a row stored before the codes.
        return t('rr-ri-failed', { defaultValue: 'The last measurement did not finish. Start it again.' });
    }
  };
  const pct = state && state.progress.total > 0 ? Math.round((100 * state.progress.done) / state.progress.total) : 0;
  const busy = start.error instanceof HttpError && start.error.status === 429;

  return (
    <section className="ri-panel" aria-labelledby="ri-title" aria-busy={moving}>
      <header className="ri-head">
        <div>
          <p className="rr-label">{t('rr-ri-label', { defaultValue: 'The r‑index' })}</p>
          <h2 id="ri-title" className="rr-h2">
            {state?.status === 'done'
              ? t('rr-ri-done-title', { defaultValue: 'How far {{name}}’s work travelled', name })
              : t('rr-ri-title', { defaultValue: 'Measure {{name}}’s resonance', name })}
          </h2>
        </div>
        <div className="ri-figure" aria-live="polite">
          <span className="rr-label">r</span>
          <span className="rr-big-num ri-r" data-moving={moving || undefined}>
            {state && (state.status === 'done' || state.r > 0) ? num(state.r) : '–'}
          </span>
          {state?.h != null ? (
            <span className="rr-meta">{t('rr-ri-h', { defaultValue: 'h-index {{h}}', h: state.h })}</span>
          ) : null}
        </div>
      </header>

      {q.isPending ? (
        <span className="rr-skel" style={{ width: '60%', height: 18 }} />
      ) : !state || state.status === 'failed' ? (
        <div className="ri-start">
          {state?.status === 'failed' ? (
            <div className="rr-notice rr-notice--danger" role="alert">
              <AlertIcon />
              <p>{failedText()}</p>
            </div>
          ) : (
            <p className="rr-prose">
              {t('rr-ri-start-body-2', {
                defaultValue:
                  'Counts each paper’s citing papers in OpenAlex, sets aside authors citing themselves and citations nobody built on, and counts the rest. Most researchers take a few minutes. The most cited can take half an hour.',
              })}
            </p>
          )}
          <button type="button" className="rr-btn rr-btn--primary rr-btn--lg" disabled={start.isPending} onClick={() => start.mutate()}>
            {start.isPending ? t('rr-ri-starting', { defaultValue: 'Starting' }) : t('rr-ri-start', { defaultValue: 'Measure the r‑index' })}
          </button>
          {start.isError ? (
            <p className="rr-status" role="alert">
              {busy
                ? t('rr-ri-busy', { defaultValue: 'Many measurements are running. Try again in a few minutes.' })
                : t('rr-ri-start-error', { defaultValue: 'The measurement could not start. Try again.' })}
            </p>
          ) : null}
        </div>
      ) : waiting ? (
        <div className="rr-notice ri-waiting" role="status">
          <p suppressHydrationWarning>
            {t('rr-ri-waiting', {
              defaultValue: 'Waiting for the next OpenAlex allowance. It starts after {{time}}.',
              time: local(state.waitingUntil),
            })}
          </p>
        </div>
      ) : moving ? (
        <div className="ri-progress">
          <div
            className="ri-progress-track"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={pct}
            aria-label={t('rr-ri-progress', { defaultValue: 'Measuring' })}
          >
            <span className="ri-progress-fill" style={{ ['--v' as string]: pct / 100 }} />
          </div>
          <p className="rr-meta">
            {state.status === 'queued'
              ? t('rr-ri-queued', { defaultValue: 'Queued. It starts in a moment.' })
              : t('rr-ri-running', {
                  defaultValue: '{{done}} papers measured. r is at least {{r}} so far.',
                  done: num(state.progress.done),
                  r: num(state.r),
                })}
          </p>
        </div>
      ) : null}

      {state && state.status === 'done' ? (
        <>
          <dl className="rr-stats ri-totals" style={{ ['--cols' as string]: 4 }}>
            <div className="rr-stat">
              <dt className="rr-label">{t('rr-ri-raw', { defaultValue: 'Citations' })}</dt>
              <dd className="rr-stat-n">{num(state.totals.raw)}</dd>
            </div>
            <div className="rr-stat">
              <dt className="rr-label">{t('rr-ri-live', { defaultValue: 'Resonant' })}</dt>
              <dd className="rr-stat-n">{num(state.totals.live)}</dd>
            </div>
            <div className="rr-stat">
              <dt className="rr-label">{t('rr-ri-carried', { defaultValue: 'Carried' })}</dt>
              <dd className="rr-stat-n">{num(state.totals.carried)}</dd>
            </div>
            <div className="rr-stat">
              <dt className="rr-label">{t('rr-ri-papers', { defaultValue: 'Papers measured' })}</dt>
              <dd className="rr-stat-n">{num(state.progress.done)}</dd>
            </div>
          </dl>
          <div className="ri-figs">
            <Sieve state={state} />
            <Reach state={state} />
          </div>
          {state.computedAt ? (
            <p className="rr-meta">
              {t('rr-ri-when', {
                defaultValue: 'Measured {{date}} from OpenAlex.',
                date: new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium' }).format(new Date(state.computedAt)),
              })}{' '}
              <Link to="/rmh-research/r-index" className="rr-link">
                {t('rr-ri-how', { defaultValue: 'How it is counted' })}
              </Link>
            </p>
          ) : null}
        </>
      ) : state && (moving || waiting) && state.core.length ? (
        <div className="ri-figs">
          <Sieve state={state} />
        </div>
      ) : null}
    </section>
  );
}
