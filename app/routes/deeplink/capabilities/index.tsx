import { createFileRoute } from '@tanstack/react-router';
import { CapabilitiesPage } from '@/components/deeplink/pages/CapabilitiesPage';
import capabilitiesCss from '@/components/deeplink/styles/capabilities.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/capabilities';

// A brass cabinet of six faceplates; the face is the thread's. The readouts on the faceplates are computed (a drift
// simulation among them): run once where the page is rendered and handed to the browser, so hydration does not run it again.
export const Route = createFileRoute('/deeplink/capabilities/')({
  // Cabinet or List, kept in the URL; no value means the default for the screen.
  validateSearch: (search: Record<string, unknown>): { view?: 'cabinet' | 'list' } =>
    search.view === 'list' || search.view === 'cabinet' ? { view: search.view } : {},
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
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: capabilitiesCss }],
  }),
  component: Capabilities,
});

function Capabilities() {
  return <CapabilitiesPage readouts={Route.useLoaderData()} />;
}
