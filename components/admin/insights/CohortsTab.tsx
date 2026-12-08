import { RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { AdminScroll } from '@/components/admin/AdminRows';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import {
  send,
  useInsight,
} from './api';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

interface Cohorts {
  cohorts: {
    cohortWeek: string;
    size: number;
    weeks: Record<
      string,
      number
    >;
  }[];
  computedAt:
    | string
    | null;
}

const WEEKS =
  Array.from(
    {
      length: 13,
    },
    (
      _,
      i,
    ) =>
      i,
  );

export function CohortsTab() { const fmt = useLocaleFormat(); 
  const {
    t,
  } =
    useTranslation(
      'f-ops',
    );
  const {
    data,
    loading,
    reload,
  } =
    useInsight<Cohorts>(
      '/api/admin/insights/cohorts',
    );
  const [
    busy,
    setBusy,
  ] =
    useState(
      false,
    );
  const arrival =
    useArrival(
      !loading,
    );

  const recompute =
    async () => {
      setBusy(
        true,
      );
      const r =
        await send(
          '/api/admin/insights/cohorts',
          'POST',
        );
      setBusy(
        false,
      );
      if (
        !r.ok
      )
        return void toast.error(
          t(
            'cohorts-recompute-failed',
            {
              defaultValue:
                'Could not recompute.',
            },
          ),
        );
      await reload();
    };

  return (
    <section className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="t-body text-site-text-muted">
          {t(
            'cohorts-intro',
            {
              defaultValue:
                'Share of each weekly signup cohort that signed in or acted in each week after joining. Recomputed daily.',
            },
          )}
          {data?.computedAt && (
            <span className="ms-1 text-site-text-muted">
              {t(
                'cohorts-computed',
                {
                  defaultValue:
                    'Last computed {{date}}.',
                  date: fmt.dateTime(new Date(
                    data.computedAt,
                  )),
                },
              )}
            </span>
          )}
        </p>
        <Button
          size="sm"
          variant="default"
          onClick={
            recompute
          }
          disabled={
            busy
          }
        >
          <RefreshCw
            className="h-4 w-4"
            aria-hidden
          />
          {t(
            'cohorts-recompute',
            {
              defaultValue:
                'Recompute now',
            },
          )}
        </Button>
      </div>
      {!loading && (!data || data.cohorts.length === 0) ? (
        <EmptyState
          description={t(
            'cohorts-empty',
            {
              defaultValue:
                'No cohort data yet. Press "Recompute now" to build it from sessions and activity.',
            },
          )}
        />
      ) : (
        <AdminScroll
          className="py-4"
          role={loading ? 'status' : 'region'}
          tabIndex={loading ? undefined : 0}
          label={
            loading
              ? t('cohorts-loading', { defaultValue: 'Loading cohorts' })
              : t('cohorts-table-label', { defaultValue: 'Weekly retention by cohort' })
          }
        >
          <table className="w-full min-w-[40rem] border-separate border-spacing-1 text-center t-meta">
            <thead>
              <tr className="text-site-text-muted">
                <th
                  scope="col"
                  className="px-2 text-start font-mono"
                >
                  {t(
                    'cohorts-col-cohort',
                    {
                      defaultValue:
                        'Cohort',
                    },
                  )}
                </th>
                <th
                  scope="col"
                  className="font-mono"
                >
                  {t(
                    'cohorts-col-size',
                    {
                      defaultValue:
                        'Size',
                    },
                  )}
                </th>
                {WEEKS.map(
                  (
                    w,
                  ) => (
                    <th
                      key={
                        w
                      }
                      scope="col"
                      className="font-mono"
                    >
                      {t(
                        'cohorts-col-week',
                        {
                          defaultValue:
                            'W{{n}}',
                          n: w,
                        },
                      )}
                    </th>
                  ),
                )}
              </tr>
            </thead>
            <tbody className={arrival}>
              {loading
                ? Array.from({ length: 8 }, (_, i) => (
                    <tr key={i} aria-hidden>
                      <th scope="row" className="px-2 text-start font-normal">
                        <SkeletonText variant="t-meta" widths={['9ch']} />
                      </th>
                      <td>
                        <SkeletonText variant="t-meta" widths={['3ch']} lineClassName="justify-center" />
                      </td>
                      {WEEKS.map((w) =>
                        w < 13 - i ? (
                          <td key={w} className="px-1 py-1.5">
                            <SkeletonText variant="t-meta" widths={['3ch']} lineClassName="justify-center" />
                          </td>
                        ) : (
                          <td key={w} />
                        ),
                      )}
                    </tr>
                  ))
                : null}
              {(data?.cohorts ?? []).map(
                (
                  c,
                ) => (
                  <tr
                    key={
                      c.cohortWeek
                    }
                  >
                    <th
                      scope="row"
                      className="px-2 text-start font-mono font-normal text-site-text"
                    >
                      {
                        c.cohortWeek
                      }
                    </th>
                    <td className="text-site-text-muted">
                      {
                        c.size
                      }
                    </td>
                    {WEEKS.map(
                      (
                        w,
                      ) => {
                        const v =
                          c
                            .weeks[
                            w
                          ];
                        return v ===
                          undefined ? (
                          <td
                            key={
                              w
                            }
                          />
                        ) : (
                          <td
                            key={
                              w
                            }
                            className="rounded-site-sm px-1 py-1.5 text-site-text"
                            style={{
                              background: `color-mix(in oklab, var(--site-accent) ${Math.round(v * 100)}%, transparent)`,
                            }}
                          >
                            {Math.round(
                              v *
                                100,
                            )}
                            %
                          </td>
                        );
                      },
                    )}
                  </tr>
                ),
              )}
            </tbody>
          </table>
        </AdminScroll>
      )}
    </section>
  );
}
