import { createFileRoute } from '@tanstack/react-router';
import LookbookPage from '@/components/rmhfashion/site/LookbookPage';
import lookbookCss from '@/components/rmhfashion/site/fashion-lookbook.css?url';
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
      { rel: 'stylesheet', href: lookbookCss },
    ],
  }),
  component: LookbookPage,
});
