import { lazy } from 'react';
import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { buildMeta, buildCanonical } from '@/lib/seo';
import { ArrivalSuspense } from '@/components/ui/arrive';

/**
 * /services/fashion — RMH Fashion, on a page of its own.
 *
 * It used to be the `?tab=fashion` panel of the /services hub. It is content in
 * its own right rather than a signpost to an app, so it gets its own URL, title
 * and `head()`, and the hub lists it beside the other services instead of
 * hiding it behind a tab (UI minimalism audit, 2026-10-09). `/services?tab=fashion`
 * redirects here.
 *
 * The showcase is `lazy()`: `routeTree.gen.ts` imports every route module
 * statically, so a top-level import of anything that reaches three.js would ship
 * that vendor chunk on every page of the site.
 */
const FashionStudio = lazy(() =>
  import('@/components/rmhfashion/FashionStudio').then((m) => ({ default: m.FashionStudio })),
);

export const Route = createFileRoute('/_site/services/fashion')({
  head: () => ({
    meta: buildMeta({
      title: 'RMH Fashion | RMH Studios',
      description: 'RMH Fashion — a 3D wardrobe built around a figure you design.',
      path: '/services/fashion',
    }),
    links: [buildCanonical('/services/fashion')],
  }),
  component: Showcase,
});

function Showcase() {
  const { t } = useTranslation(['site', 'feed']);
  return (
    <PageLayout
      title={t('services-fashion-tab', { defaultValue: 'RMH Fashion' })}
      description={t('services-fashion-desc', { defaultValue: 'A 3D wardrobe built around a figure you design.' })}
      backTo="/services"
      backLabel={t('nav-services', { ns: 'feed', defaultValue: 'Services' })}
    >
      <div className="px-4 pt-4 pb-12">
        {/* While the chunk loads: the studio's own lede and stage frame (its 3:4, 4:5 from sm, portrait), with the
            line the stage itself shows while it prepares, so the page holds its height and says what it is doing.
            The stage's sheet comes with the chunk, so the frame is drawn with tokens here. */}
        <ArrivalSuspense fallback={<FashionPending />}>
          <FashionStudio />
        </ArrivalSuspense>
      </div>
    </PageLayout>
  );
}

function FashionPending() {
  const { t } = useTranslation('c-rmhfashion');
  return (
    <div className="flex min-h-[70dvh] flex-col gap-6">
      <p className="max-w-prose text-site-text-muted">
        {t('lede', {
          defaultValue:
            'A wardrobe built around the person wearing it. Nothing here has a shape of its own — every garment is the part of the body it covers, plus its own thickness, so change the figure and the clothes change with it. Dress it, dye it, turn it, and poke it to send a wave across the whole outfit.',
        })}
      </p>
      <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.05fr)]">
        <div
          role="status"
          className="flex aspect-[3/4] w-full items-center justify-center rounded-site bg-site-bg-subtle sm:aspect-[4/5]"
        >
          <p className="px-6 text-center text-xs text-site-text-muted">
            {t('loading', {
              defaultValue: 'Preparing the fitting room…',
            })}
          </p>
        </div>
      </div>
    </div>
  );
}
