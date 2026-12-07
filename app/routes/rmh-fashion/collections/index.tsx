import { createFileRoute } from '@tanstack/react-router';
import CollectionsPage from '@/components/rmhfashion/site/CollectionsPage';
import planCss from '@/components/rmhfashion/site/fashion-plan.css?url';
// Tenor Sans (the plan's engraved lettering) loads on this route only; its Latin file is preloaded.
import fontsCss from '@/app/fonts/rmh-fashion-plan.css?url';
import tenorLatin from '@/app/fonts/vendor/@fontsource/tenor-sans/files/tenor-sans-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-fashion/collections';

export const Route = createFileRoute('/rmh-fashion/collections/')({
  head: () => ({
    meta: buildMeta({
      title: 'Collections — RMH Fashion',
      description: 'Galerie des Glaces, Petit Trianon, Fêtes de nuit and Orangerie: four collections, sixteen looks.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(tenorLatin), { rel: 'stylesheet', href: planCss }],
  }),
  component: CollectionsPage,
});
