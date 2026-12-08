import { createFileRoute } from '@tanstack/react-router';
import MaisonPage from '@/components/rmhfashion/site/MaisonPage';
import maisonCss from '@/components/rmhfashion/site/fashion-maison.css?url';
// Yeseva One (the fat-face headline) and Great Vibes (the one signature) load on this route only.
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-fashion/maison';

export const Route = createFileRoute('/rmh-fashion/maison')({
  head: () => ({
    meta: buildMeta({
      title: 'The Maison — RMH Fashion',
      description:
        'A house with three rules: the body first, thickness as the order of dressing, one place for one thing.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: maisonCss },
    ],
  }),
  component: MaisonPage,
});
