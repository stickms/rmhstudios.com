import { createFileRoute } from '@tanstack/react-router';
import { NewsroomPage } from '@/components/rmh-pmc/NewsroomPage';
import { fetchPmcPosts } from '@/lib/rmh-pmc/newsroom';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-pmc/newsroom';
const TITLE = 'Newsroom — RMH PMC';
const DESC = 'Statements cleared for release by RMH PMC. We get the last word.';

export const Route = createFileRoute('/rmh-pmc/newsroom/')({
  loader: () => fetchPmcPosts({ data: {} }),
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: Newsroom,
});

function Newsroom() {
  return <NewsroomPage posts={Route.useLoaderData()} />;
}
