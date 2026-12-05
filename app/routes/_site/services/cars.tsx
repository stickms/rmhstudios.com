import { lazy } from 'react';
import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { buildMeta, buildCanonical } from '@/lib/seo';
import { ArrivalSuspense } from '@/components/ui/arrive';

/**
 * /services/cars — RMH Cars, on a page of its own.
 *
 * It used to be the `?tab=cars` panel of the /services hub. It is content in
 * its own right rather than a signpost to an app, so it gets its own URL, title
 * and `head()`, and the hub lists it beside the other services instead of
 * hiding it behind a tab (UI minimalism audit, 2026-10-09). `/services?tab=cars`
 * redirects here.
 *
 * The showcase is `lazy()`: `routeTree.gen.ts` imports every route module
 * statically, so a top-level import of anything that reaches three.js would ship
 * that vendor chunk on every page of the site.
 */
const CarFamily = lazy(() =>
  import('@/components/rideshare/cars/CarFamily').then((m) => ({ default: m.CarFamily })),
);

export const Route = createFileRoute('/_site/services/cars')({
  head: () => ({
    meta: buildMeta({
      title: 'RMH Cars | RMH Studios',
      description: 'The RMH family of cars — the fleet behind RMH Rideshare, every model in turnable 3D.',
      path: '/services/cars',
    }),
    links: [buildCanonical('/services/cars')],
  }),
  component: Showcase,
});

function Showcase() {
  const { t } = useTranslation(['site', 'feed']);
  return (
    <PageLayout
      title={t('services-cars-tab', { defaultValue: 'RMH Cars' })}
      description={t('services-cars-desc', { defaultValue: 'The fleet behind RMH Rideshare — every model, in 3D, turnable.' })}
      backTo="/services"
      backLabel={t('nav-services', { ns: 'feed', defaultValue: 'Services' })}
    >
      <div className="px-4 pt-4 pb-12">
        {/* While the chunk loads: the showcase's own lede and stage frame (16:10, 2:1 from sm) with the line the stage
            shows while it prepares, so the page holds its height and says what it is doing. The stage's sheet comes
            with the chunk, so the frame is drawn with tokens here. */}
        <ArrivalSuspense fallback={<CarsPending />}>
          <CarFamily />
        </ArrivalSuspense>
      </div>
    </PageLayout>
  );
}

function CarsPending() {
  const { t } = useTranslation('c-rideshare');
  return (
    <div className="flex min-h-[70dvh] flex-col gap-6">
      <p className="max-w-prose text-site-text-muted">
        {t('cars-lede', {
          defaultValue:
            'Every vehicle RMH Rideshare dispatches, built from one shape. Each body is a glass shell with a wireframe stretched over it — the same material the site’s navigation globe is made of, told what to be. Turn one, poke it, and watch the wave cross it.',
        })}
      </p>
      <div role="status" className="flex flex-col gap-3">
        <div aria-hidden className="aspect-[16/10] w-full rounded-site bg-site-bg-subtle sm:aspect-[2/1]" />
        <p className="px-1 text-xs text-site-text-muted">
          {t('cars-loading', {
            defaultValue: 'Preparing the turntable…',
          })}
        </p>
      </div>
    </div>
  );
}
