import { createFileRoute } from '@tanstack/react-router';
import MaisonPage from '@/components/rmhfashion/site/MaisonPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-fashion/maison';

export const Route = createFileRoute('/rmh-fashion/maison')({
  head: () => ({
    meta: buildMeta({
      title: 'The Maison — RMH Fashion',
      description: 'A house with three rules: the body first, thickness as the order of dressing, one place for one thing.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
  }),
  component: MaisonPage,
});
