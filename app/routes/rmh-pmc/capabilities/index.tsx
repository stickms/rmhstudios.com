import { createFileRoute } from '@tanstack/react-router';
import { CapabilitiesPage } from '@/components/rmh-pmc/CapabilitiesPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-pmc/capabilities';
const TITLE = 'Capabilities — RMH PMC';
const DESC =
  'Every RMH PMC unit, under five umbrellas: Special Operations, Intelligence, Influence, Protective Services and Sovereign Solutions. Lethality included.';

export const Route = createFileRoute('/rmh-pmc/capabilities/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: CapabilitiesPage,
});
