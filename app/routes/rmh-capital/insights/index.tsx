import { createFileRoute } from '@tanstack/react-router';
import InsightsPage from '@/components/rmh-capital/InsightsPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/insights';
const TITLE = 'Letters and Insights — RMH Capital';
const DESC =
  'The Chair’s letters to partners and notes from RMH Capital’s teams on how the firm works: markets, banking, venture, private equity, technology and risk.';

export const Route = createFileRoute('/rmh-capital/insights/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: InsightsPage,
});
