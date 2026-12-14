import { createFileRoute } from '@tanstack/react-router';
import CreditsPage from '@/components/rmh-research/CreditsPage';
import creditsCss from '@/components/rmh-research/pages/credits.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/credits';

// Plain data (components/rmh-research/credits-data.ts): nothing to fetch, so the server renders it whole.
export const Route = createFileRoute('/rmh-research/credits')({
  head: () => ({
    meta: buildMeta({
      title: 'Credits | RMH Research',
      description: 'The public-domain plates, faces and code on RMH Research: who made each, where it was taken from, its licence and what we changed.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: creditsCss }],
  }),
  component: CreditsPage,
});
