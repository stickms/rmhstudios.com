import { createFileRoute } from '@tanstack/react-router';
import { AtlasPage } from '@/components/deeplink/pages/AtlasPage';
import atlasCss from '@/components/deeplink/styles/atlas.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/atlas';

// A celestial planisphere of the brain on the deepest lapis; the face is the thread's.
export const Route = createFileRoute('/deeplink/atlas/')({
  // Chart or List, kept in the URL; no value means the default for the screen.
  validateSearch: (search: Record<string, unknown>): { view?: 'chart' | 'list' } => (search.view === 'list' || search.view === 'chart' ? { view: search.view } : {}),
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.atlas.title),
      description: PAGE_HEADS.atlas.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: atlasCss },
    ],
  }),
  component: AtlasPage,
});
