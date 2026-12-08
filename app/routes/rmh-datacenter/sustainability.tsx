import { createFileRoute } from '@tanstack/react-router';
import SustainabilityPage from '@/components/rmh-datacenter/SustainabilityPage';
import pageCss from '@/components/rmh-datacenter/pages/sustainability.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/sustainability';
const TITLE = 'Sustainability — RMH Datacenter';
const DESC =
  'Where each RMH campus buys its power, the 91% bought on renewable PPAs, heat exported into district heating, water counted per campus, and what we do not claim.';

export const Route = createFileRoute('/rmh-datacenter/sustainability')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: SustainabilityPage,
});
