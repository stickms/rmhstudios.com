/**
 * A researcher's r-index, on paper: the part of their sheet with `id="r-index"`. The value at figure size with the
 * date it was measured, the act that measures it, and three figures once it is measured (papers by score, which
 * citations count, where they come from), each with its table.
 *
 * - not measured: "Not measured yet." and the primary act Measure;
 * - measuring: a determinate progress line ("Measuring. 120 of 340 papers read.") and the floor of r so far;
 * - measured: the value, "Measured 3 Mar 2026 from OpenAlex." and Measure again;
 * - waiting for budget: the run waits for the next OpenAlex allowance; the part says when and stops polling;
 * - failed: a stamp, why, and Try again.
 *
 * The start mutation, the two-second polling while a run moves and the stored state are the flow as it was.
 */
import { useId, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { HttpError } from '@/lib/http';
import { CARRIED_WEIGHT } from '@/lib/rmh-research/r-index';
import { startRIndex } from '@/lib/rmh-research/scholar-actions';
import { rIndexQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { fieldById } from '@/lib/rmh-research/scholar/fields';
import type { RIndexState } from '@/lib/rmh-research/scholar/types';
import { Act, Notice } from './paper/controls';
import { figureLocale, formatFigure } from './paper/figures';
import { Bars, Loading, Table } from './paper/lists';
import { useFieldNames } from './labels';
import { useLocalTime } from './shared';

type Phase = 'loading' | 'none' | 'waiting' | 'moving' | 'done' | 'failed';

function phaseOf(pending: boolean, state: RIndexState | null): Phase {
  if (pending) return 'loading';
  if (!state) return 'none';
  if (state.status === 'failed') return 'failed';
  if (state.status === 'done') return 'done';
  return state.waitingUntil ? 'waiting' : 'moving';
}

/** The longest course of values drawn: the stored core keeps up to 60, the sheet shows the first 25. */
const COURSE_ROWS = 25;

/** Papers ranked by score, each a bar on one scale, with a 2px line where the score meets the rank. */
function ScoreBars({ state }: { state: RIndexState }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const fig = (n: number) => formatFigure(n, i18n.language);
  const [asTable, setAsTable] = useState(false);
  const tableId = useId();
  const rows = state.core.slice(0, COURSE_ROWS);
  const r = state.r;
  const max = Math.max(1, ...rows.map((x) => x.score));
  return (
    <figure className="pp-ri-fig">
      <ol className="pp-ri-score" aria-label={t('pp-ri-score-title', { defaultValue: 'Papers by score' })}>
        {rows.map((x, i) => {
          const rank = i + 1;
          return (
            <li key={x.id} data-cut={rank === r ? '' : undefined}>
              <span className="pp-ri-rank">{fig(rank)}</span>
              <Link className="pp-ri-title" to="/rmh-research/paper/$paperId" params={{ paperId: x.id }} dir="auto" title={x.title}>
                {x.title || t('rr-untitled', { defaultValue: 'Untitled' })}
              </Link>
              <span className="pp-ri-bar" aria-hidden="true">
                <span className="pp-bar" style={{ ['--v' as string]: x.score / max }} />
              </span>
              <span className="pp-ri-n">
                <span aria-hidden="true">{fig(x.score)}</span>
                <span className="pp-vh">
                  {t('rr-rx-cv-row', {
                    defaultValue: 'score {{score}}, live {{live}}, carried {{carried}}',
                    score: fig(x.score),
                    live: fig(Math.max(0, x.score - x.carried)),
                    carried: fig(x.carried),
                  })}
                </span>
              </span>
            </li>
          );
        })}
      </ol>
      <figcaption className="pp-bars-caption">
        {rows.length > r
          ? t('rr-rx-cv-lede', {
              defaultValue: 'Papers ranked by score. The rank line crosses the scores at {{r}}. Paper {{r}} scores at least {{r}}, paper {{next}} does not.',
              r: fig(r),
              next: fig(r + 1),
            })
          : t('rr-rx-cv-lede-all', { defaultValue: 'Papers ranked by score. Paper {{r}} scores at least {{r}}.', r: fig(r) })}{' '}
        {t('pp-ri-score-src', {
          defaultValue: '{{n}} papers measured. OpenAlex.',
          n: fig(state.progress.done),
        })}
      </figcaption>
      <div>
        <Act onClick={() => setAsTable((o) => !o)} aria-expanded={asTable} aria-controls={tableId}>
          {asTable ? t('pp-as-figure', { defaultValue: 'As a figure' }) : t('pp-as-table', { defaultValue: 'As a table' })}
        </Act>
      </div>
      <div id={tableId} className={asTable ? undefined : 'pp-vh'}>
        <Table
          caption={t('pp-ri-score-title', { defaultValue: 'Papers by score' })}
          columns={[
            { key: 'rank', label: t('pp-ri-col-rank', { defaultValue: 'Rank' }), numeric: true },
            { key: 'title', label: t('pp-ri-col-paper', { defaultValue: 'Paper' }) },
            { key: 'live', label: t('rr-rx-key-live', { defaultValue: 'live citations' }), numeric: true },
            { key: 'carried', label: t('rr-rx-key-carried', { defaultValue: 'carried into other fields' }), numeric: true },
            { key: 'score', label: t('pp-ri-col-score', { defaultValue: 'Score' }), numeric: true },
          ]}
          rows={rows.map((x, i) => ({
            rank: fig(i + 1),
            title: <bdi dir="auto">{x.title || t('rr-untitled', { defaultValue: 'Untitled' })}</bdi>,
            live: fig(Math.max(0, x.score - x.carried)),
            carried: fig(x.carried),
            score: fig(x.score),
          }))}
        />
      </div>
    </figure>
  );
}

/** The three figures of a measured r-index. */
function RIndexFigures({ state }: { state: RIndexState }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const fig = (n: number) => formatFigure(n, i18n.language);
  const names = useFieldNames();
  const { raw, live, carried } = state.totals;
  const aside = Math.max(0, raw - live);
  const reach = state.reach.slice(0, 12);
  const reachTotal = state.reach.reduce((n, x) => n + x.count, 0);
  return (
    <div className="pp-ri-figs">
      {state.core.length ? (
        <div>
          <h3 className="pp-ri-h">{t('pp-ri-score-title', { defaultValue: 'Papers by score' })}</h3>
          <ScoreBars state={state} />
        </div>
      ) : null}
      <div>
        <h3 className="pp-ri-h">{t('rr-rx-sieve-title', { defaultValue: 'Which citations count' })}</h3>
        <Bars
          layout="across"
          unit={t('rr-unit-citations', { defaultValue: 'citations' })}
          labelHeading={t('pp-ri-col-kind', { defaultValue: 'Kind' })}
          format={fig}
          series={[
            {
              name: t('rr-unit-citations', { defaultValue: 'citations' }),
              values: [
                { label: t('rr-rx-sieve-aside-sr', { defaultValue: 'set aside' }), value: aside },
                { label: t('rr-rx-sieve-live', { defaultValue: 'live, counted once' }), value: live },
                { label: t('rr-rx-key-carried', { defaultValue: 'carried into other fields' }), value: carried },
              ],
            },
          ]}
          caption={t('pp-ri-sieve-caption', {
            defaultValue:
              'All {{raw}} citations of the {{n}} papers measured. Set aside are citations by the paper’s own authors and by work nobody built on. A carried citation counts {{w}} times. OpenAlex.',
            raw: fig(raw),
            n: fig(state.progress.done),
            w: fig(CARRIED_WEIGHT),
          })}
        />
      </div>
      {reach.length && reachTotal > 0 ? (
        <div>
          <h3 className="pp-ri-h">{t('rr-rx-reach-title', { defaultValue: 'Where its citations come from' })}</h3>
          <Bars
            layout="across"
            unit={t('rr-rx-reach-all', { defaultValue: 'All live citations' })}
            labelHeading={t('pp-ri-col-field', { defaultValue: 'Citing field' })}
            format={fig}
            series={[
              {
                name: t('rr-rx-reach-all', { defaultValue: 'All live citations' }),
                values: reach.map((x) => {
                  const f = fieldById(x.field.id);
                  return {
                    label: names.field(x.field),
                    value: x.count,
                    link: f ? { to: '/rmh-research/fields/$fieldId', params: { fieldId: f.slug } } : undefined,
                  };
                }),
              },
            ]}
            caption={t('rr-rx-reach-lede', { defaultValue: 'Live citations by the citing work’s field.' })}
          />
        </div>
      ) : null}
    </div>
  );
}

export function RIndexPanel({ authorId, name }: { authorId: string; name: string }) {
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
  const readText = t('pp-ri-measuring', { defaultValue: 'Measuring. {{done}} of {{total}} papers read.', done: fig(done), total: fig(total) });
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
  const again = (primary: boolean, label: string) => (
    <Act primary={primary} onClick={() => start.mutate()} disabled={start.isPending}>
      {start.isPending ? t('rr-ri-starting', { defaultValue: 'Starting' }) : label}
    </Act>
  );

  return (
    <div className="pp-ri" aria-busy={phase === 'moving'} data-phase={phase}>
      <p className="pp-vh" role="status">
        {said}
      </p>
      {phase === 'loading' ? <Loading lines={3} /> : null}

      {phase === 'done' && state ? (
        <>
          <p className="pp-ri-value" aria-hidden="true">
            <span className="pp-figure-n">{fig(state.r)}</span>
            {state.h != null ? <span className="pp-data pp-ri-h-index">{`h ${fig(state.h)}`}</span> : null}
          </p>
          <p className="pp-note">
            {state.computedAt
              ? t('rr-ri-when', {
                  defaultValue: 'Measured {{date}} from OpenAlex.',
                  date: new Intl.DateTimeFormat(figureLocale(i18n.language), { dateStyle: 'medium', timeZone: 'UTC' }).format(new Date(state.computedAt)),
                })
              : null}
          </p>
          <p>{again(false, t('pp-ri-again', { defaultValue: 'Measure again' }))}</p>
        </>
      ) : null}

      {phase === 'none' || phase === 'failed' ? (
        <>
          {phase === 'failed' ? (
            <div role="alert">
              <Notice stamp={t('rr-rp-failed-word', { defaultValue: 'not measured' })} tone="stamp">
                <p>{failedText()}</p>
              </Notice>
            </div>
          ) : (
            <>
              <p className="pp-ri-none">{t('pp-ri-none', { defaultValue: 'Not measured yet.' })}</p>
              <p className="pp-note">
                {t('rr-ri-start-body-2', {
                  defaultValue:
                    'Counts each paper’s citing papers in OpenAlex, sets aside authors citing themselves and citations nobody built on, and counts the rest. Most researchers take a few minutes. The most cited can take half an hour.',
                })}
              </p>
            </>
          )}
          <p>{again(true, phase === 'failed' ? t('rr-retry', { defaultValue: 'Try again' }) : t('rr-rp-measure', { defaultValue: 'Measure' }))}</p>
          {start.isError ? (
            <p className="pp-note" role="alert">
              {busy
                ? t('rr-ri-busy', { defaultValue: 'Many measurements are running. Try again in a few minutes.' })
                : t('rr-ri-start-error', { defaultValue: 'The measurement could not start. Try again.' })}
            </p>
          ) : null}
        </>
      ) : null}

      {phase === 'waiting' && state?.waitingUntil ? (
        <p className="pp-ri-waiting" role="status" suppressHydrationWarning>
          {t('rr-ri-waiting', {
            defaultValue: 'Waiting for the next OpenAlex allowance. It starts after {{time}}.',
            time: local(state.waitingUntil),
          })}
        </p>
      ) : null}

      {phase === 'moving' && state ? (
        <div className="pp-ri-progress">
          <p className="pp-ri-value" aria-hidden="true">
            <span className="pp-data">{t('rr-rp-at-least', { defaultValue: 'at least' })}</span> <span className="pp-figure-n">{fig(state.r)}</span>
          </p>
          <div
            className="pp-ri-track"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={Math.max(total, done)}
            aria-valuenow={done}
            aria-valuetext={readText}
            aria-label={t('rr-ri-progress', { defaultValue: 'Measuring' })}
          >
            <span className="pp-ri-fill" style={{ ['--v' as string]: total > 0 ? Math.min(1, done / total) : 0 }} />
          </div>
          <p className="pp-note">{state.status === 'queued' ? t('rr-ri-queued', { defaultValue: 'Queued. It starts in a moment.' }) : readText}</p>
        </div>
      ) : null}

      {phase === 'done' && state ? <RIndexFigures state={state} /> : null}
    </div>
  );
}
