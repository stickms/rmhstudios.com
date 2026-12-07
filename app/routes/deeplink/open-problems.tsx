import { createFileRoute } from '@tanstack/react-router';
import { OpenProblemsPage } from '@/components/deeplink/pages/OpenProblemsPage';
import openCss from '@/components/deeplink/styles/open.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/open-problems';

// Lapis scheme: the shared faces, no page-only font.
export const Route = createFileRoute('/deeplink/open-problems')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS['open-problems'].title),
      description: PAGE_HEADS['open-problems'].description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: refsCss }, { rel: 'stylesheet', href: openCss }],
  }),
  component: OpenProblemsPage,
});
