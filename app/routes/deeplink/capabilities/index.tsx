import { createFileRoute } from '@tanstack/react-router';
import { CapabilitiesPage } from '@/components/deeplink/pages/CapabilitiesPage';
import capabilitiesCss from '@/components/deeplink/styles/capabilities.css?url';
import fontsCss from '@/app/fonts/deeplink-capabilities.css?url';
import antonioLatin from '@/app/fonts/vendor/@fontsource-variable/antonio/files/antonio-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/capabilities';

// A rack of six faceplates: Antonio silkscreen and Chivo Mono labels, linked here so no other page loads them. The
// readouts on the faceplates are computed (a drift simulation among them): run once where the page is rendered and
// handed to the browser, so hydration does not run it again.
export const Route = createFileRoute('/deeplink/capabilities/')({
  loader: async () => {
    const { rackReadouts } = await import('@/components/deeplink/math/readouts');
    return rackReadouts();
  },
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.capabilities.title),
      description: PAGE_HEADS.capabilities.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(antonioLatin),
      { rel: 'stylesheet', href: capabilitiesCss },
    ],
  }),
  component: Capabilities,
});

function Capabilities() {
  return <CapabilitiesPage readouts={Route.useLoaderData()} />;
}
