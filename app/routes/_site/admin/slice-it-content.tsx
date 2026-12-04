/**
 * O8 — `/admin/slice-it-content`.
 *
 * The page body is `features/slice-it/ui/admin/ContentDashboard.tsx` and is
 * loaded lazily: `routeTree.gen.ts` imports every route module statically, so
 * anything this file touches at top level ships in the entry chunk that every
 * page on the site downloads (`scripts/check-bundle-budget.ts`, OPT-01). An
 * admin dashboard read by a handful of people does not belong in that budget.
 */

import { createFileRoute } from '@tanstack/react-router';
import { lazy } from 'react';
import { useTranslation } from 'react-i18next';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { PageLayout } from '@/components/feed/PageLayout';
import { AdminBody } from '@/components/admin/AdminBody';
import { SkeletonText } from '@/components/ui/skeleton';

export const Route = createFileRoute('/_site/admin/slice-it-content')({
  // Title only, and no canonical: `lib/sitemap.ts` classifies this `admin`, so
  // it is deliberately unindexed. A page still needs a title — without one the
  // browser tab shows the raw URL, which is the admin area's whole navigation.
  head: () => ({ meta: [{ title: 'Slice It content & storage | RMH Studios' }] }),
  component: ContentDashboardRoute,
});

const ContentDashboard = lazy(() =>
  import('@features/slice-it/ui/admin/ContentDashboard').then((m) => ({
    default: m.ContentDashboard,
  })),
);

function ContentDashboardRoute() {
  return (
    <ArrivalSuspense fallback={<ContentDashboardPending />}>
      <ContentDashboard />
    </ArrivalSuspense>
  );
}

/**
 * While the dashboard's chunk loads: its own page header (the same title, lede and back link it renders, so the page
 * is never untitled and nothing moves when it lands) over the first section's shape. It used to be `null`: a blank
 * column, then the header, then the content.
 */
function ContentDashboardPending() {
  const { t } = useTranslation('r-slice-it');
  return (
    <PageLayout
      title={t('admin-content-title', { defaultValue: 'Slice It — content & storage' })}
      description={t('admin-content-lede', {
        defaultValue:
          'Quota headroom, upload rate, charts that look broken, and storage objects nothing points at.',
      })}
      backTo="/admin"
      backLabel={t('back', { defaultValue: 'Back' })}
      wide
    >
      <AdminBody>
        <section
          className="min-w-0 space-y-3"
          role="status"
          aria-label={t('admin-content-loading', { defaultValue: 'Measuring…' })}
        >
          <SkeletonText variant="t-heading" widths={['6rem']} />
          <SkeletonText variant="t-body" widths={['18rem']} />
          <SkeletonText variant="t-body" widths={['70%']} />
        </section>
      </AdminBody>
    </PageLayout>
  );
}
