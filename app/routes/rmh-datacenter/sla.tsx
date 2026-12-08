import { createFileRoute } from '@tanstack/react-router';
import SlaPage from '@/components/rmh-datacenter/SlaPage';
import pageCss from '@/components/rmh-datacenter/pages/sla.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/sla';
const TITLE = 'Service levels — RMH Datacenter';
const DESC =
  '99.999% power and cooling availability, the credit schedule from the first missed minute, response times, maintenance policy and exclusions, with a credit calculator.';

export const Route = createFileRoute('/rmh-datacenter/sla')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: SlaPage,
});
