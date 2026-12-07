import { createFileRoute, notFound, redirect } from '@tanstack/react-router';
import { DeeplinkPageView } from '@/components/deeplink/pages/PageView';
import { LEGACY_REDIRECTS, PAGE_HEADS, deeplinkTitle, isDeeplinkPage } from '@/lib/deeplink/site';
import { legacyLinks } from '@/components/deeplink/legacy-head';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

/**
 * Every single page of RMH Deeplink (`co-scientist`, `methods`, `glossary`, …) is one route record: the list lives in
 * `lib/deeplink/site.ts` and each page's body in `components/deeplink/pages/`. The nine addresses of the retired
 * raw-HTML site answer 301 with their closest new page.
 */
export const Route = createFileRoute('/deeplink/$page')({
  beforeLoad: ({ params }) => {
    const moved = LEGACY_REDIRECTS[params.page];
    if (moved) throw redirect({ href: moved, statusCode: 301 });
    if (!isDeeplinkPage(params.page)) throw notFound();
  },
  // The worked example on the co-scientist page is a simulation: run it where the page is rendered (the server, or
  // the browser on an in-site visit) and hand the browser the numbers, so hydration does not run it again.
  loader: async ({ params }) => {
    if (params.page !== 'co-scientist') return null;
    const { defaultDriftResult } = await import('@/components/deeplink/math/kalman');
    return defaultDriftResult();
  },
  head: ({ params }) => {
    if (!isDeeplinkPage(params.page)) return {};
    const path = `/deeplink/${params.page}`;
    const head = PAGE_HEADS[params.page];
    return {
      meta: buildMeta({
        title: deeplinkTitle(head.title),
        description: head.description,
        path,
        image: ogCardPath('section', 'deeplink'),
      }),
      links: [buildCanonical(path), ...legacyLinks()],
    };
  },
  component: Page,
});

function Page() {
  const { page } = Route.useParams();
  const drift = Route.useLoaderData();
  return isDeeplinkPage(page) ? <DeeplinkPageView key={page} page={page} drift={drift} /> : null;
}
