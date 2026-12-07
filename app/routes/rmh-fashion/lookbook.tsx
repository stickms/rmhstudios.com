import { createFileRoute } from '@tanstack/react-router';
import LookbookPage from '@/components/rmhfashion/site/LookbookPage';
import lookbookCss from '@/components/rmhfashion/site/fashion-lookbook.css?url';
// Archivo (the contact sheet's narrow, heavy title and frame numerals) loads on this route only; its Latin file is preloaded.
import fontsCss from '@/app/fonts/rmh-fashion-lookbook.css?url';
import archivoLatin from '@/app/fonts/vendor/@fontsource-variable/archivo/files/archivo-latin-wdth-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-fashion/lookbook';

export const Route = createFileRoute('/rmh-fashion/lookbook')({
  head: () => ({
    meta: buildMeta({
      title: 'Lookbook — RMH Fashion',
      description:
        'All sixteen looks from four collections on a light table: a contact sheet with a loupe that reads the layers.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(archivoLatin),
      { rel: 'stylesheet', href: lookbookCss },
    ],
  }),
  component: LookbookPage,
});
