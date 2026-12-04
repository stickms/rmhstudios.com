import { useState } from 'react';
import { useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { api, apiQuery } from '@/lib/contract/client';
import { getMedPersonProfileApi, listMedPersonProfilesApi } from '@features/medschools/medschools.contract';

/**
 * Captured Admit profiles, admin only (owner 2026-12-01). The list is hash prefixes and counts; opening one reads the
 * stored profile (identifiers were stripped before it was stored) and writes an audit entry. Pseudonymous, not anonymous:
 * the page says so. Rows on rules, no boxes; no ink primary (R4): opening a row is a quiet text button.
 */
export function PersonProfilesPanel() {
  const { t } = useTranslation('medschools');
  const [open, setOpen] = useState<string | null>(null);
  const list = useInfiniteQuery({
    queryKey: [listMedPersonProfilesApi.path],
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam, signal }) =>
      api(listMedPersonProfilesApi, { ...(pageParam ? { query: { cursor: pageParam } } : {}), signal }),
    getNextPageParam: (last) => last.next ?? undefined,
  });
  const detail = useQuery({
    ...apiQuery(getMedPersonProfileApi, { params: { hash: open ?? '' } }),
    enabled: open !== null,
    // A detail read is audit-logged: never re-read it in the background.
    staleTime: Infinity,
    gcTime: 0,
  });

  const arrival = useArrival(!list.isPending);
  const detailArrival = useArrival(!detail.isPending);
  const rows = list.data?.pages.flatMap((p) => p.rows) ?? [];

  return (
    <div className="flex flex-col gap-6">
      <p className="t-body m-0 text-site-text-muted">
        {t('profiles-note', {
          defaultValue:
            'Captured Admit.org profiles, kept under a pseudonym, never a name or an id. Opening one is logged against your account.',
        })}
      </p>
      <section aria-labelledby="profiles-list" className="flex flex-col gap-2">
        <h2 id="profiles-list" className="t-heading m-0">
          {t('profiles-heading', { defaultValue: 'Captured profiles' })}
        </h2>
        {/* The note and the heading are chrome; only the rows wait. */}
        {list.isPending ? (
          <AdminRowsSkeleton
            label={t('profiles-loading', { defaultValue: 'Loading profiles' })}
            rows={4}
            lines={['t-heading', 't-meta']}
            widths={['8ch', '70%']}
            lineClassName="mt-1"
            trailing
          />
        ) : list.isError ? (
          <EmptyState
            className={arrival}
            title={t('profiles-load-failed', { defaultValue: 'Could not load the profiles' })}
            action={<Button onClick={() => void list.refetch()}>{t('retry', { defaultValue: 'Try again' })}</Button>}
          />
        ) : rows.length === 0 ? (
          <p className={`t-body m-0 text-site-text-muted ${arrival ?? ''}`}>
            {t('profiles-none', { defaultValue: 'No profiles captured yet.' })}
          </p>
        ) : (
          <ul className={`m-0 list-none border-t border-site-border p-0 ${arrival ?? ''}`}>
            {rows.map((r) => (
              <li
                key={r.hashPrefix}
                className="flex flex-wrap items-center justify-between gap-3 border-b border-site-border py-3"
              >
                <div className="min-w-0">
                  <p className="t-heading m-0 font-mono">{r.hashPrefix}</p>
                  <p className="t-meta m-0 mt-1">
                    {t('profiles-row-meta', {
                      defaultValue: '{{program}} · {{year}} · {{interviews}} interviews · {{decisions}} decisions',
                      program: r.program ?? t('profiles-program-unknown', { defaultValue: 'Program unknown' }),
                      year: String(r.cycleYear),
                      interviews: String(r.interviews),
                      decisions: String(r.decisions),
                    })}
                  </p>
                </div>
                <Button size="sm" onClick={() => setOpen(open === r.hashPrefix ? null : r.hashPrefix)}>
                  {open === r.hashPrefix
                    ? t('profiles-close', { defaultValue: 'Close' })
                    : t('profiles-open', { defaultValue: 'Open' })}
                </Button>
              </li>
            ))}
          </ul>
        )}
        {list.hasNextPage ? (
          <Button disabled={list.isFetchingNextPage} onClick={() => void list.fetchNextPage()}>
            {t('profiles-more', { defaultValue: 'Load more' })}
          </Button>
        ) : null}
      </section>
      {open !== null ? (
        <section aria-labelledby="profiles-detail" className="flex flex-col gap-3">
          <h2 id="profiles-detail" className="t-heading m-0 font-mono">
            {open}
          </h2>
          {detail.isPending ? (
            // The facts' labels are chrome: they draw while the profile is read.
            <div role="status" aria-label={t('profiles-detail-loading', { defaultValue: 'Opening the profile' })}>
              <dl className="m-0 grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1">
                <dt className="t-meta">{t('profiles-gpa', { defaultValue: 'GPA' })}</dt>
                <dd className="m-0">
                  <SkeletonText variant="t-body" widths={['4ch']} />
                </dd>
                <dt className="t-meta">{t('profiles-mcat', { defaultValue: 'MCAT' })}</dt>
                <dd className="m-0">
                  <SkeletonText variant="t-body" widths={['4ch']} />
                </dd>
                <dt className="t-meta">{t('profiles-fetched', { defaultValue: 'Fetched' })}</dt>
                <dd className="m-0">
                  <SkeletonText variant="t-body" widths={['10ch']} />
                </dd>
              </dl>
            </div>
          ) : detail.isError ? (
            <p className="t-body m-0 text-site-text-muted">
              {t('profiles-detail-failed', { defaultValue: 'Could not open this profile.' })}
            </p>
          ) : (
            <div className={`flex flex-col gap-3 ${detailArrival ?? ''}`}>
              <dl className="m-0 grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1">
                <dt className="t-meta">{t('profiles-gpa', { defaultValue: 'GPA' })}</dt>
                <dd className="t-body m-0">{detail.data.gpa ?? '-'}</dd>
                <dt className="t-meta">{t('profiles-mcat', { defaultValue: 'MCAT' })}</dt>
                <dd className="t-body m-0">{detail.data.mcat ?? '-'}</dd>
                <dt className="t-meta">{t('profiles-fetched', { defaultValue: 'Fetched' })}</dt>
                <dd className="t-body m-0">{detail.data.fetchedAt.slice(0, 10)}</dd>
              </dl>
              <h3 className="t-heading m-0">{t('profiles-events', { defaultValue: 'Events' })}</h3>
              <ul className="m-0 list-none border-t border-site-border p-0">
                {detail.data.events.map((e, i) => (
                  <li
                    key={`${e.schoolSlug}-${e.eventType}-${i}`}
                    className="flex justify-between gap-3 border-b border-site-border py-2"
                  >
                    <span className="t-body">{e.schoolSlug}</span>
                    <span className="t-meta">
                      {e.eventType} · {e.occurredAt.slice(0, 10)}
                    </span>
                  </li>
                ))}
              </ul>
              <h3 className="t-heading m-0">{t('profiles-stored', { defaultValue: 'Stored profile' })}</h3>
              <pre className="t-meta m-0 overflow-x-auto whitespace-pre-wrap break-words">
                {JSON.stringify(detail.data.profile, null, 2)}
              </pre>
            </div>
          )}
        </section>
      ) : null}
    </div>
  );
}
