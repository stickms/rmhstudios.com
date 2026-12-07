import { createFileRoute } from '@tanstack/react-router';
import CoolingPage from '@/components/rmh-datacenter/CoolingPage';
import { legacyLinks } from '@/components/rmh-datacenter/legacy-links';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/cooling';
const TITLE = 'Cooling — RMH Datacenter';
const DESC =
  'Free cooling, rear-door exchangers and direct-to-chip liquid, chosen by climate; a thermal model of one hall under each, and the PUE and WUE of every campus.';

export const Route = createFileRoute('/rmh-datacenter/cooling')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [...legacyLinks(), buildCanonical(PATH)],
  }),
  component: CoolingPage,
});
