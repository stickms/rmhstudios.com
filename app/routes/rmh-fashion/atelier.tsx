import { createFileRoute } from '@tanstack/react-router';
import AtelierPage from '@/components/rmhfashion/site/AtelierPage';
import atelierCss from '@/components/rmhfashion/site/fashion-atelier.css?url';
// Rufina (the cutting mat's step titles) loads on this route only; its Latin file is preloaded.
import fontsCss from '@/app/fonts/rmh-fashion-atelier.css?url';
import rufinaLatin from '@/app/fonts/vendor/@fontsource/rufina/files/rufina-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-fashion/atelier';

export const Route = createFileRoute('/rmh-fashion/atelier')({
  head: () => ({
    meta: buildMeta({
      title: 'Atelier — RMH Fashion',
      description: 'How a garment is made from a body in six steps: measure, cover, thicken, loft, dress and dye.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(rufinaLatin),
      { rel: 'stylesheet', href: atelierCss },
    ],
  }),
  component: AtelierPage,
});
