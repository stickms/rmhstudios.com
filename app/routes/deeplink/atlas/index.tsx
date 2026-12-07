import { createFileRoute } from '@tanstack/react-router';
import { AtlasPage } from '@/components/deeplink/pages/AtlasPage';
import atlasCss from '@/components/deeplink/styles/atlas.css?url';
import fontsCss from '@/app/fonts/deeplink-atlas.css?url';
import cardoRoman from '@/app/fonts/vendor/@fontsource/cardo/files/cardo-latin-400-normal.woff2?url';
import cardoItalic from '@/app/fonts/vendor/@fontsource/cardo/files/cardo-latin-400-italic.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/atlas';

// An Admiralty chart of the brain: Cardo for the lettering, linked here so no other page loads it.
export const Route = createFileRoute('/deeplink/atlas/')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.atlas.title),
      description: PAGE_HEADS.atlas.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(cardoRoman),
      preloadFont(cardoItalic),
      { rel: 'stylesheet', href: atlasCss },
    ],
  }),
  component: AtlasPage,
});
