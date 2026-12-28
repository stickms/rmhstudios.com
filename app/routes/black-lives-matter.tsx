import { createFileRoute } from '@tanstack/react-router';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { BlackLivesMatterPage } from '@/components/blm/BlackLivesMatterPage';

export const Route = createFileRoute('/black-lives-matter')({
  head: () => ({
    meta: buildMeta({
      title: 'Black Lives Matter | RMH Studios',
      description:
        'RMH Studios stands with the Black community against racism and injustice. What we commit to in the product we build and in how we work.',
      path: '/black-lives-matter',
    }),
    links: [buildCanonical('/black-lives-matter')],
  }),
  component: BlackLivesMatterPage,
});
