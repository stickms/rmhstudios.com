import { createFileRoute } from '@tanstack/react-router';
import CollectionsPage from '@/components/rmhfashion/site/CollectionsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-fashion/collections';

export const Route = createFileRoute('/rmh-fashion/collections/')({
  head: () => ({
    meta: buildMeta({
      title: 'Collections — RMH Fashion',
      description: 'Galerie des Glaces, Petit Trianon, Fêtes de nuit and Orangerie: four collections, sixteen looks.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
  }),
  component: CollectionsPage,
});
