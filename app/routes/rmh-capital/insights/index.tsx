import { createFileRoute } from '@tanstack/react-router';
import InsightsPage from '@/components/rmh-capital/InsightsPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/insights';
const TITLE = 'Insights — RMH Capital';
const DESC =
  'Letters from the Chair and views from our bankers.';

export const Route = createFileRoute('/rmh-capital/insights/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: InsightsPage,
});
