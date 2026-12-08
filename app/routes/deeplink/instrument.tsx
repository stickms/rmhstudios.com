import { createFileRoute } from '@tanstack/react-router';
import mathFont from '@/app/fonts/vendor/upstream/stix-two-math/files/stix-two-math-dl-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { InstrumentPage } from '@/components/deeplink/pages/InstrumentPage';
import figuresCss from '@/components/deeplink/styles/figures.css?url';
import instrumentCss from '@/components/deeplink/styles/instrument.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/instrument';

// An astrolabe bench: an enamel screen in a gilt bezel with the calculators beside it; the face is the thread's.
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
      preloadFont(mathFont),
      { rel: 'stylesheet', href: refsCss },
      { rel: 'stylesheet', href: figuresCss },
      { rel: 'stylesheet', href: instrumentCss },
    ],
  }),
  component: InstrumentPage,
});
