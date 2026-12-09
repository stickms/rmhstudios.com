import { createFileRoute } from '@tanstack/react-router';
import TeamPage from '@/components/rmh-capital/TeamPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/team';
const TITLE = 'Team — RMH Capital';
const DESC =
  'The Operating Committee and the leaders of RMH Capital’s six businesses.';

export const Route = createFileRoute('/rmh-capital/team')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: TeamPage,
});
