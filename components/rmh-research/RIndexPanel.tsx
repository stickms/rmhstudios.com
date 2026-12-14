/**
 * A researcher's r-index as a function line (FINAL.md section 8.4): r( name ) = value, in one of five states.
 *
 * - not measured: the line ends in the uncounted stub and "not yet measured", with Measure;
 * - measuring: a determinate progress stroke ("120 of 340 papers read") and the floor of r so far;
 * - measured: r( name ) = 14 with h beside it, and the way to the function page;
 * - waiting for budget: the run waits for the next OpenAlex allowance; the page says when and stops polling;
 * - failed: the tick, why, and Try again.
 *
 * The start mutation, the two-second polling while a run moves and the stored state are the researcher page's flow
 * as it was. `bare` leaves the line out, for the r-index page, which already draws the equation at display size and
 * only needs the controls under it.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { HttpError } from '@/lib/http';
import { startRIndex } from '@/lib/rmh-research/scholar-actions';
import { rIndexQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { RIndexState } from '@/lib/rmh-research/scholar/types';
import { useArrival } from './arrive';
import { figureLocale, formatFigure, Tick } from './notation';
import { useLocalTime } from './shared';

type Phase = 'loading' | 'none' | 'waiting' | 'moving' | 'done' | 'failed';

function phaseOf(pending: boolean, state: RIndexState | null): Phase {
  if (pending) return 'loading';
  if (!state) return 'none';
  if (state.status === 'failed') return 'failed';
  if (state.status === 'done') return 'done';
  return state.waitingUntil ? 'waiting' : 'moving';
}

export function RIndexPanel({ authorId, name, bare = false }: { authorId: string; name: string; bare?: boolean }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const fig = (n: number) => formatFigure(n, i18n.language);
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
  const phase = phaseOf(q.isPending, state);
  const arrive = useArrival(!q.isPending);
  const busy = start.error instanceof HttpError && start.error.status === 429;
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
  const total = state?.progress.total ?? 0;
  const done = Math.min(state?.progress.done ?? 0, total || state?.progress.done || 0);
  const readText = t('rr-rp-read', { defaultValue: '{{done}} of {{total}} papers read', done: fig(done), total: fig(total) });
  const said = (() => {
    switch (phase) {
      case 'done':
        return t('rr-rp-says-done', { defaultValue: 'The r-index of {{name}} is {{r}}.', name, r: fig(state?.r ?? 0) });
      case 'moving':
        return t('rr-rp-says-moving', { defaultValue: 'The r-index of {{name}} is at least {{r}} so far.', name, r: fig(state?.r ?? 0) });
      case 'waiting':
        return t('rr-rp-says-waiting', { defaultValue: 'The r-index of {{name}} is waiting to be measured.', name });
      case 'failed':
        return t('rr-rp-says-failed', { defaultValue: 'The r-index of {{name}} could not be measured.', name });
      default:
        return t('rr-rp-says-none', { defaultValue: 'The r-index of {{name}} is not yet measured.', name });
    }
  })();
  const words =
    phase === 'moving'
      ? t('rr-rp-at-least', { defaultValue: 'at least' })
      : phase === 'waiting'
        ? t('rr-rp-waiting-word', { defaultValue: 'waiting' })
        : phase === 'failed'
          ? t('rr-rp-failed-word', { defaultValue: 'not measured' })
          : t('rr-rp-not-yet', { defaultValue: 'not yet measured' });
  const eqLocale = figureLocale(i18n.language);

  return (
    <section className={`rp-fn ${arrive}`} aria-labelledby="rp-fn-h" aria-busy={phase === 'moving'} data-phase={phase}>
      <h2 id="rp-fn-h" className={bare ? 'rr-vh' : 'rp-fn__h'}>
        {t('rr-rp-title', { defaultValue: 'The r-index' })}
      </h2>
      {bare ? null : (
        <>
          <p className="rp-eq" dir="ltr" aria-hidden="true">
            <span className="rr-formula">r</span>
            <span className="rr-formula rp-eq__paren">(</span>
            <bdi className="rp-eq__arg" dir="auto">
              {name}
            </bdi>
            <span className="rr-formula rp-eq__paren">)</span>
            <span className="rr-formula rp-eq__is">=</span>
            {phase === 'done' && state ? (
              <>
                <span className="rp-eq__val rr-num">{fig(state.r)}</span>
                {state.h != null ? (
                  <span className="rp-eq__h">
                    <span className="rr-formula">h</span> <span className="rr-formula">=</span> <span className="rr-num">{fig(state.h)}</span>
                  </span>
                ) : null}
              </>
            ) : phase === 'loading' ? (
              <span className="rr-skel rp-eq__skel" />
            ) : (
              <span className="rp-eq__open">
                {phase === 'moving' && state ? (
                  <>
                    <span className="rp-eq__words">{words}</span> <span className="rp-eq__val rr-num">{fig(state.r)}</span>
                  </>
                ) : (
                  <>
                    <span className="rr-stub" />
                    <span className="rp-eq__words">{words}</span>
                  </>
                )}
              </span>
            )}
          </p>
          <p className="rr-vh">{said}</p>
        </>
      )}

      {phase === 'none' || phase === 'failed' ? (
        <div className="rp-start">
          {phase === 'failed' ? (
            <p className="rp-fail" role="alert">
              <Tick />
              <span>{failedText()}</span>
            </p>
          ) : (
            <p className="rp-prose">
              {t('rr-ri-start-body-2', {
                defaultValue:
                  'Counts each paper’s citing papers in OpenAlex, sets aside authors citing themselves and citations nobody built on, and counts the rest. Most researchers take a few minutes. The most cited can take half an hour.',
              })}
            </p>
          )}
          <button type="button" className="rr-btn rr-btn--primary" disabled={start.isPending} onClick={() => start.mutate()}>
            {start.isPending
              ? t('rr-ri-starting', { defaultValue: 'Starting' })
              : phase === 'failed'
                ? t('rr-retry', { defaultValue: 'Try again' })
                : t('rr-rp-measure', { defaultValue: 'Measure' })}
          </button>
          {start.isError ? (
            <p className="rp-note" role="alert">
              {busy
                ? t('rr-ri-busy', { defaultValue: 'Many measurements are running. Try again in a few minutes.' })
                : t('rr-ri-start-error', { defaultValue: 'The measurement could not start. Try again.' })}
            </p>
          ) : null}
        </div>
      ) : phase === 'waiting' && state?.waitingUntil ? (
        <p className="rp-waiting" role="status" suppressHydrationWarning>
          {t('rr-ri-waiting', {
            defaultValue: 'Waiting for the next OpenAlex allowance. It starts after {{time}}.',
            time: local(state.waitingUntil),
          })}
        </p>
      ) : phase === 'moving' && state ? (
        <div className="rp-progress">
          <div
            className="rp-progress__track"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={Math.max(total, done)}
            aria-valuenow={done}
            aria-valuetext={readText}
            aria-label={t('rr-ri-progress', { defaultValue: 'Measuring' })}
          >
            <span className="rp-progress__v" style={{ ['--v' as string]: total > 0 ? Math.min(1, done / total) : 0 }} />
          </div>
          <p className="rp-note">
            {state.status === 'queued' ? t('rr-ri-queued', { defaultValue: 'Queued. It starts in a moment.' }) : readText}
          </p>
        </div>
      ) : phase === 'done' && state ? (
        <p className="rp-note">
          {state.computedAt
            ? t('rr-ri-when', {
                defaultValue: 'Measured {{date}} from OpenAlex.',
                date: new Intl.DateTimeFormat(eqLocale, { dateStyle: 'medium', timeZone: 'UTC' }).format(new Date(state.computedAt)),
              })
            : null}{' '}
          {bare ? null : (
            <Link to="/rmh-research/r-index" search={{ id: authorId }} className="rp-link">
              {t('rr-rp-function-page', { defaultValue: 'Its function page' })}
            </Link>
          )}
        </p>
      ) : null}
    </section>
  );
}
