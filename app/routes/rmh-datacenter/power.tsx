import { createFileRoute } from '@tanstack/react-router';
import PowerPage from '@/components/rmh-datacenter/PowerPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/power';
const TITLE = 'Power — RMH Datacenter';
const DESC =
  'The 2N power train from substation to PDU, the trailing PUE of every campus with the worst included, and where the heat goes afterwards.';

export const Route = createFileRoute('/rmh-datacenter/power')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: PowerPage,
});
