import { createFileRoute } from '@tanstack/react-router';
import mathFont from '@/app/fonts/vendor/upstream/stix-two-math/files/stix-two-math-dl-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { CoScientistPage } from '@/components/deeplink/pages/CoScientistPage';
import cosciCss from '@/components/deeplink/styles/cosci.css?url';
import figuresCss from '@/components/deeplink/styles/figures.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/co-scientist';

// A commonplace book on the lapis; the face is the thread's. The worked example is a
// simulation: run it where the page is rendered (the server, or the browser on an in-site visit) and hand the browser
// the numbers, so hydration does not run it again.
export const Route = createFileRoute('/deeplink/co-scientist')({
  loader: async () => {
    const { defaultDriftResult } = await import('@/components/deeplink/math/kalman');
    return defaultDriftResult();
  },
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS['co-scientist'].title),
      description: PAGE_HEADS['co-scientist'].description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [
      buildCanonical(PATH),
      preloadFont(mathFont),
      { rel: 'stylesheet', href: refsCss },
      { rel: 'stylesheet', href: figuresCss },
      { rel: 'stylesheet', href: cosciCss },
    ],
  }),
  component: CoScientist,
});

function CoScientist() {
  const drift = Route.useLoaderData();
  return <CoScientistPage drift={drift} />;
}
