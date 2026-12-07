import { createFileRoute } from '@tanstack/react-router';
import SustainabilityPage from '@/components/rmh-datacenter/SustainabilityPage';
import { legacyLinks } from '@/components/rmh-datacenter/legacy-links';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/sustainability';
const TITLE = 'Sustainability — RMH Datacenter';
const DESC =
  'Where each RMH campus buys its power, the 91% bought on renewable PPAs, heat exported into district heating, water counted per campus, and what we do not claim.';

export const Route = createFileRoute('/rmh-datacenter/sustainability')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [...legacyLinks(), buildCanonical(PATH)],
  }),
  component: SustainabilityPage,
});
