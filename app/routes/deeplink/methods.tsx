import { createFileRoute } from '@tanstack/react-router';
import mathFont from '@/app/fonts/vendor/upstream/stix-two-math/files/stix-two-math-dl-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { MethodsPage } from '@/components/deeplink/pages/MethodsPage';
import figuresCss from '@/components/deeplink/styles/figures.css?url';
import methodsCss from '@/components/deeplink/styles/methods.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/methods';

// An engraved plate on the lapis; the face is the thread's.
export const Route = createFileRoute('/deeplink/methods')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.methods.title),
      description: PAGE_HEADS.methods.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [
      buildCanonical(PATH),
      preloadFont(mathFont),
      { rel: 'stylesheet', href: refsCss },
      { rel: 'stylesheet', href: figuresCss },
      { rel: 'stylesheet', href: methodsCss },
    ],
  }),
  component: MethodsPage,
});
