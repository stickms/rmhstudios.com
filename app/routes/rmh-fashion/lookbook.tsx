import { createFileRoute } from '@tanstack/react-router';
import LookbookPage from '@/components/rmhfashion/site/LookbookPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-fashion/lookbook';

export const Route = createFileRoute('/rmh-fashion/lookbook')({
  head: () => ({
    meta: buildMeta({
      title: 'Lookbook — RMH Fashion',
      description: 'All sixteen looks from four collections, hung salon-style on one wall.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
  }),
  component: LookbookPage,
});
