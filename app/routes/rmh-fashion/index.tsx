import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/rmhfashion/site/HomePage';
import indexCss from '@/components/rmhfashion/site/fashion-index.css?url';
// Instrument Serif (the poster headline) loads on this route only; both cuts are preloaded, the first screen is set in them.
import fontsCss from '@/app/fonts/rmh-fashion-index.css?url';
import instrumentLatin from '@/app/fonts/vendor/@fontsource/instrument-serif/files/instrument-serif-latin-400-normal.woff2?url';
import instrumentItalicLatin from '@/app/fonts/vendor/@fontsource/instrument-serif/files/instrument-serif-latin-400-italic.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-fashion';

export const Route = createFileRoute('/rmh-fashion/')({
  head: () => ({
    meta: buildMeta({
      title: 'RMH Fashion: a wardrobe cut to the one who wears it',
      description:
        'The couture house of RMH Studios. Four collections and sixteen looks, every garment cut from the body outward and dressable on a 3D figure you design.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(instrumentLatin),
      preloadFont(instrumentItalicLatin),
      { rel: 'stylesheet', href: indexCss },
    ],
  }),
  component: HomePage,
});
