import { createFileRoute } from '@tanstack/react-router';
import { NewsroomPage } from '@/components/rmh-pmc/NewsroomPage';
import { fetchPmcPosts } from '@/lib/rmh-pmc/newsroom';
import { safePmcPosts } from '@/lib/rmh-pmc/safe-posts';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-pmc/operations';
const TITLE = 'Operations: Los Sueños — RMH PMC';
const DESC = 'Los Sueños, order restored: three nights, three operations, three records. Plus every statement RMH PMC has cleared for release. No questions.';

export const Route = createFileRoute('/rmh-pmc/operations')({
  loader: () => safePmcPosts(() => fetchPmcPosts({ data: {} })),
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: Operations,
});

function Operations() {
  return <NewsroomPage posts={Route.useLoaderData()} />;
}
