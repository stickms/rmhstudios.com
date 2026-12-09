import { createFileRoute } from '@tanstack/react-router';
import AtelierPage from '@/components/rmhfashion/site/AtelierPage';
import atelierCss from '@/components/rmhfashion/site/fashion-atelier.css?url';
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
      { rel: 'stylesheet', href: atelierCss },
    ],
  }),
  component: AtelierPage,
});
