import { createFileRoute, lazyRouteComponent } from '@tanstack/react-router';
import { buildMeta } from '@/lib/seo';

// A researcher's papers as a place, until its sprint lands: a place in its loading state (places/StubPlace.tsx).
// Loaded on demand, so it adds nothing to the router's client entry. It is the same page as the researcher's record
// for search engines, so it asks not to be indexed.
export const Route = createFileRoute('/rmh-research/authors/$authorId_/works')({
  head: () => ({
    meta: [...buildMeta({ title: "A researcher's papers | RMH Research", description: 'The papers of one researcher, most cited first.', path: '/rmh-research/authors' }), { name: 'robots', content: 'noindex' }],
  }),
  component: lazyRouteComponent(() => import('@/components/rmh-research/places/StubPlace'), 'WorksStub'),
});
