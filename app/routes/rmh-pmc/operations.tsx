import { createFileRoute } from '@tanstack/react-router';
import { OperationsPage } from '@/components/rmh-pmc/OperationsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-pmc/operations';
const TITLE = 'Operations: Los Sueños — RMH PMC';
const DESC = 'Three nights. Three operations. Three wins. The RMH PMC account of Los Sueños, order restored.';

export const Route = createFileRoute('/rmh-pmc/operations')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: OperationsPage,
});
