import { createFileRoute } from '@tanstack/react-router';
import fontsCss from '@/app/fonts/deeplink-methods.css?url';
import oxaniumLatin from '@/app/fonts/vendor/@fontsource-variable/oxanium/files/oxanium-latin-wght-normal.woff2?url';
import { MethodsPage } from '@/components/deeplink/pages/MethodsPage';
import figuresCss from '@/components/deeplink/styles/figures.css?url';
import methodsCss from '@/components/deeplink/styles/methods.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/methods';

// A printed circuit board in Oxanium silkscreen capitals, linked here so no other page loads it.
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
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(oxaniumLatin),
      { rel: 'stylesheet', href: refsCss },
      { rel: 'stylesheet', href: figuresCss },
      { rel: 'stylesheet', href: methodsCss },
    ],
  }),
  component: MethodsPage,
});
