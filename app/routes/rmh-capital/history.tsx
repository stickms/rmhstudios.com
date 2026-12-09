import { createFileRoute } from '@tanstack/react-router';
import HistoryPage from '@/components/rmh-capital/HistoryPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/history';
const TITLE = 'History — RMH Capital';
const DESC =
  'Six centuries of debate over whether one bank should serve a client in everything, and the firm’s own four years.';

export const Route = createFileRoute('/rmh-capital/history')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: HistoryPage,
});
