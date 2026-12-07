import { createFileRoute } from '@tanstack/react-router';
import fontsCss from '@/app/fonts/deeplink-instrument.css?url';
import michromaLatin from '@/app/fonts/vendor/@fontsource/michroma/files/michroma-latin-400-normal.woff2?url';
import shareTechLatin from '@/app/fonts/vendor/@fontsource/share-tech-mono/files/share-tech-mono-latin-400-normal.woff2?url';
import { InstrumentPage } from '@/components/deeplink/pages/InstrumentPage';
import figuresCss from '@/components/deeplink/styles/figures.css?url';
import instrumentCss from '@/components/deeplink/styles/instrument.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/instrument';

// A spectrum analyser's front panel: Michroma titles and Share Tech Mono readouts, linked here so no other page loads them.
export const Route = createFileRoute('/deeplink/instrument')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.instrument.title),
      description: PAGE_HEADS.instrument.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(michromaLatin),
      preloadFont(shareTechLatin),
      { rel: 'stylesheet', href: refsCss },
      { rel: 'stylesheet', href: figuresCss },
      { rel: 'stylesheet', href: instrumentCss },
    ],
  }),
  component: InstrumentPage,
});
