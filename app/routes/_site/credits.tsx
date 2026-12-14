import { createFileRoute } from '@tanstack/react-router';
import { CreditsPage } from '@/components/credits/CreditsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

export const Route = createFileRoute('/_site/credits')({
  head: () => ({
    meta: buildMeta({
      title: 'Credits | RMH Studios',
      description:
        'The pictures, fonts, sounds and code by other people that RMH Studios uses, each with its author, licence and source.',
      path: '/credits',
    }),
    links: [buildCanonical('/credits')],
  }),
  component: CreditsPage,
});
