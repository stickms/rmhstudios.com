import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/deeplink/pages/HomePage';
import indexCss from '@/components/deeplink/styles/index.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/overview';

// The site's former front page, kept whole: the claim, the decoder plot, the capabilities ledger and what the co-scientist will not do.
export const Route = createFileRoute('/deeplink/overview')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.overview.title),
      description: PAGE_HEADS.overview.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: indexCss }],
  }),
  component: HomePage,
});
