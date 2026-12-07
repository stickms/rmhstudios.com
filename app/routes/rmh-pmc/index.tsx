import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/rmh-pmc/HomePage';
import { fetchPmcPosts } from '@/lib/rmh-pmc/newsroom';
import { safePmcPosts } from '@/lib/rmh-pmc/safe-posts';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-pmc';
const TITLE = 'RMH PMC: Peace through lethality';
const DESC =
  'RMH PMC is a private military company. Special operations, intelligence, influence, protective services and sovereign solutions, delivered by warfighters. Apologies are not issued.';

export const Route = createFileRoute('/rmh-pmc/')({
  loader: () => safePmcPosts(() => fetchPmcPosts({ data: { limit: 3 } })),
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: Home,
});

function Home() {
  return <HomePage posts={Route.useLoaderData()} />;
}
