import { createFileRoute } from '@tanstack/react-router';
import CommandPage from '@/components/rmh-pmc/CommandPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-pmc/command';
const TITLE = 'Command — RMH PMC';
const DESC =
  'One command, one standard and six binding principles. How RMH PMC is run, and why lawyers are not invited to the operations centre.';

export const Route = createFileRoute('/rmh-pmc/command')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: CommandPage,
});
