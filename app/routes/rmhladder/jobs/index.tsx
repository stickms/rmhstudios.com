/**
 * RMH Ladder — Jobs: the ledger (the list). `jobs.tsx` is only the layout over this and the job's own page.
 *
 * URL-driven filters (validateSearch + loaderDeps) → server-fn loader calls
 * listJobs. Actions (Save/Apply/Ignore) call setJobAction via a POST server fn.
 * "Load more" appends rows client-side with an incrementing cursor.
 */

import { useState, useEffect, useRef } from 'react';
import { createFileRoute, redirect, useNavigate, useRouter } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getRequest } from '@tanstack/react-start/server';
import {
  fetchJobsSchema,
  setJobActionSchema,
} from '@/lib/rmhladder/server-fn-schemas.server';
import { auth } from '@/lib/auth';
import { prisma } from '@/lib/prisma.server';
import {
  listJobs,
  type QueriesPrisma,
  type ListJobsFilters,
  type JobRow,
} from '@/lib/rmhladder/server/queries';
import {
  setJobAction,
  type ActionsPrisma,
  type JobActionValue,
} from '@/lib/rmhladder/server/actions';
import { ArrivalStrip } from '@/components/rmhladder/jobs/ArrivalStrip';
import { FilterRail } from '@/components/rmhladder/jobs/FilterRail';
import { LedgerTable } from '@/components/rmhladder/jobs/LedgerTable';
import { Button } from '@/components/rmhladder/ui/button';
import { EmptyState } from '@/components/rmhladder/ui/empty-state';
import { SaveSearchDialog } from '@/components/rmhladder/SaveSearchDialog';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { arrivalWeeks, inWeek } from '@/lib/rmhladder/job-ledger';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import ledgerCss from '@/components/rmhladder/jobs/ledger.css?url';
import ledgerFonts from '@/app/fonts/rmhladder-jobs.css?url';
import frankLatin from '@/app/fonts/vendor/@fontsource-variable/frank-ruhl-libre/files/frank-ruhl-libre-latin-wght-normal.woff2?url';
import { useTranslation } from 'react-i18next';

// ── Server functions ─────────────────────────────────────────────────────────

// Cast the Prisma client to the structural interfaces used by the query layer.
// The real client satisfies the interface at runtime; TypeScript's strict
// function-parameter variance makes a direct assignment fail.
const queriesPrisma = prisma as unknown as QueriesPrisma;
const actionsPrisma = prisma as unknown as ActionsPrisma;

const fetchJobs = createServerFn({ method: 'GET' })
  .validator((input: unknown) => fetchJobsSchema.parse(input))
  .handler(async ({ data: filters }) => {
    const request = getRequest();
    const session = await auth.api.getSession({ headers: request.headers });
    const result = await listJobs(queriesPrisma, session?.user?.id ?? null, filters);
    return { ...result, isAuthenticated: Boolean(session?.user) };
  });

const doSetJobAction = createServerFn({ method: 'POST' })
  .validator((input: unknown) => setJobActionSchema.parse(input))
  .handler(async ({ data }) => {
    const request = getRequest();
    const session = await auth.api.getSession({ headers: request.headers });
    if (!session?.user) throw redirect({ to: '/login', search: { callbackURL: '/rmhladder/jobs' } });
    return setJobAction(actionsPrisma, session.user.id, data.jobId, data.action);
  });

// ── Route definition ─────────────────────────────────────────────────────────

const VALID_PRESETS: ReadonlyArray<string> = [
  'new', 'finance', 'consulting', 'tech', 'expiring', 'remote', 'saved', 'ignored',
];
const VALID_SORTS: ReadonlyArray<string> = ['relevance', 'posted', 'deadline', 'pay'];

function asPreset(v: unknown): ListJobsFilters['preset'] {
  return typeof v === 'string' && VALID_PRESETS.includes(v)
    ? (v as NonNullable<ListJobsFilters['preset']>)
    : undefined;
}

function asSort(v: unknown): ListJobsFilters['sort'] {
  return typeof v === 'string' && VALID_SORTS.includes(v)
    ? (v as NonNullable<ListJobsFilters['sort']>)
    : undefined;
}

function asMinPay(v: unknown): number | undefined {
  const n = typeof v === 'string' ? Number(v) : v;
  return typeof n === 'number' && Number.isInteger(n) && n > 0 && n <= 1_000_000 ? n : undefined;
}

function asStrings(v: unknown): string[] | undefined {
  if (Array.isArray(v) && v.every((x) => typeof x === 'string')) return v as string[];
  return undefined;
}

export const Route = createFileRoute('/rmhladder/jobs/')({
  head: () => ({
    meta: buildMeta({
      title: 'Browse Jobs | RMH Ladder',
      description: 'Search verified internships, new-grad programs, and early-career roles from official sources.',
      path: '/rmhladder/jobs',
    }),
    links: [
      buildCanonical('/rmhladder/jobs'),
      { rel: 'stylesheet', href: ledgerFonts },
      preloadFont(frankLatin),
      { rel: 'stylesheet', href: ledgerCss },
    ],
  }),
  validateSearch: (search: Record<string, unknown>): ListJobsFilters => ({
    preset:       asPreset(search.preset),
    q:            typeof search.q === 'string' && search.q ? search.q : undefined,
    cities:       asStrings(search.cities),
    programTypes: asStrings(search.programTypes),
    sort:         asSort(search.sort),
    minPay:       asMinPay(search.minPay),
  }),
  // Make the validated search params available to the loader as deps
  loaderDeps: ({ search }) => search,
  loader: ({ deps }) => fetchJobs({ data: deps }),
  component: JobsPage,
});

// ── Page component ───────────────────────────────────────────────────────────

function JobsPage() {
  const { t } = useTranslation(['c-rmhladder', 'site']);
  const fmt = useLocaleFormat();
  const loaderData  = Route.useLoaderData();
  const search      = Route.useSearch();
  const navigate    = useNavigate({ from: '/rmhladder/jobs/' });
  const router      = useRouter();

  // Accumulated rows — resets when loaderData changes (filter → loader reruns)
  const [rows, setRows]               = useState<JobRow[]>(() => loaderData.rows);
  const [nextCursor, setNextCursor]   = useState<string | null>(() => loaderData.nextCursor);
  const [loadingMore, setLoadingMore] = useState(false);
  // The week picked on the arrival strip (a quick filter over the loaded rows), by its Monday; null is every week.
  const [week, setWeek] = useState<number | null>(null);

  // Sync state when loaderData changes (filters changed)
  const prevLoaderRef = useRef(loaderData);
  useEffect(() => {
    if (prevLoaderRef.current !== loaderData) {
      prevLoaderRef.current = loaderData;
      setRows(loaderData.rows);
      setNextCursor(loaderData.nextCursor);
      setWeek(null);
    }
  }, [loaderData]);

  function updateFilter(patch: Partial<ListJobsFilters>) {
    void navigate({
      search: (prev) => ({ ...prev, ...patch }),
      replace: true,
    });
  }

  async function handleLoadMore() {
    if (!nextCursor || loadingMore) return;
    setLoadingMore(true);
    try {
      const more = await fetchJobs({ data: { ...search, cursor: nextCursor } });
      setRows((prev) => [...prev, ...more.rows]);
      setNextCursor(more.nextCursor);
    } finally {
      setLoadingMore(false);
    }
  }

  async function handleAction(jobId: string, action: JobActionValue) {
    await doSetJobAction({ data: { jobId, action } });
    // Applying is a pipeline state; saved/ignored remain independent list actions.
    setRows((prev) => {
      if ((action === 'ignored' && search.preset !== 'ignored') || (action === null && search.preset === 'ignored')) {
        return prev.filter((row) => (row.id as string) !== jobId);
      }
      return prev.map((r) => (r.id as string) === jobId
        ? action === 'applied'
          ? { ...r, applicationStatus: 'applied' }
          : { ...r, userAction: action }
        : r);
    });
    // Revalidate so fresh loader data is ready on next filter change
    await router.invalidate();
  }

  const stamp = (r: JobRow) => (r.postingDate ?? r.discoveredAt) as Date | string | null;
  const weeks = arrivalWeeks(rows.map(stamp), new Date());
  const shown = week === null ? rows : rows.filter((r) => inWeek(stamp(r), week));
  const today = fmt.date(new Date(), { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' });

  return (
    <div className="lxp-ledger lx-neutral">
      <header className="lxl-mast">
        <div className="lxl-mast__line">
          <p className="lxl-mast__kicker">{t('jobs.kicker', { defaultValue: 'RMH Ladder · early-career roles' })}</p>
          <p className="lxl-mast__date">{today}</p>
        </div>
        <h1 className="lxl-mast__title">
          <span className="lxl-mast__n">
            {shown.length}
            {nextCursor && week === null ? '+' : ''}
          </span>{' '}
          {t('jobs.title', {
            defaultValue_one: 'verified job',
            defaultValue: 'verified jobs',
            count: shown.length,
          })}
        </h1>
        <p className="lxl-mast__lede">
          {t('jobs.lede', {
            defaultValue:
              'Each row was read from the company’s own board and checked again. The bar is how much of the evidence was found, out of 100.',
          })}
        </p>
        <ArrivalStrip weeks={weeks} selected={week} onSelect={setWeek} />
      </header>

      <div className="lxl-body">
        <FilterRail search={search} onUpdate={updateFilter} showPersonalPresets={loaderData.isAuthenticated}>
          {loaderData.isAuthenticated ? <SaveSearchDialog filters={search} /> : null}
        </FilterRail>

        <section className="lxl-main" aria-label={t('ladder.jobPostings', { ns: 'site', defaultValue: 'Job postings' })}>
          {shown.length === 0 ? (
            <EmptyState
              title={t('jobs.empty', { defaultValue: 'No verified jobs match' })}
              description={t('jobs.emptyHint', { defaultValue: 'Try removing a filter or choosing a broader program type.' })}
            />
          ) : (
            <>
              <LedgerTable rows={shown} onAction={loaderData.isAuthenticated ? handleAction : undefined} />
              {nextCursor && (
                <Button
                  type="button"
                  variant="default"
                  className="lxl-more"
                  loading={loadingMore}
                  loadingText={t('jobs.loading', { defaultValue: 'Loading…' })}
                  onClick={() => void handleLoadMore()}
                >
                  {t('jobs.more', { defaultValue: 'Load more' })}
                </Button>
              )}
            </>
          )}
        </section>
      </div>
    </div>
  );
}
