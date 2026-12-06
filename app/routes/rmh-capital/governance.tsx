import { createFileRoute } from '@tanstack/react-router';
import GovernancePage from '@/components/rmh-capital/GovernancePage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/governance';
const TITLE = 'Governance — RMH Capital';
const DESC =
  'Who decides at RMH Capital and who can say no: the Executive Committee, the six business heads, and the control functions that answer to the Board.';

export const Route = createFileRoute('/rmh-capital/governance')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: GovernancePage,
});
