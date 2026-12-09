import { createFileRoute } from '@tanstack/react-router';
import CareersPage from '@/components/rmh-capital/CareersPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/careers';
const TITLE = 'Careers — RMH Capital';
const DESC =
  'Start in one of six businesses and move to another when you are ready.';

export const Route = createFileRoute('/rmh-capital/careers')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: CareersPage,
});
