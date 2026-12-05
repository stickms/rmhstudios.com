import { createFileRoute } from '@tanstack/react-router';
import CareersPage from '@/components/rmh-pmc/CareersPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-pmc/careers';
const TITLE = 'Careers — RMH PMC';
const DESC =
  'Four selection stages, six roles and one standard. Pass selection first. Nobody has. Applying is, for now, pretend.';

export const Route = createFileRoute('/rmh-pmc/careers')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: CareersPage,
});
