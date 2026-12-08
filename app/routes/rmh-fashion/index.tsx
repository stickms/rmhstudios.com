import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/rmhfashion/site/HomePage';
import indexCss from '@/components/rmhfashion/site/fashion-index.css?url';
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
      { rel: 'stylesheet', href: indexCss },
    ],
  }),
  component: HomePage,
});
