import { createFileRoute } from '@tanstack/react-router';
import StrategyPage from '@/components/rmh-capital/StrategyPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/strategy';
const TITLE = 'Strategy — RMH Capital';
const DESC =
  'Five theses RMH Capital is built on, what each commits the firm to, what would prove it wrong, and where the firm’s own capital sits.';

export const Route = createFileRoute('/rmh-capital/strategy')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: StrategyPage,
});
